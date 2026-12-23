from __future__ import annotations

from fastapi import FastAPI, WebSocket, WebSocketDisconnect
from pydantic import ValidationError

from .protocol import RpcRequest, RpcResponse, validate_protocol_schema
from .providers import ProviderRouter
from .state import SessionStore
from .tools import ToolInstallManager

validate_protocol_schema()
app = FastAPI(title="FerrisPilot", version="0.1.0")
store = SessionStore()
router = ProviderRouter()
tools = ToolInstallManager()

@app.get("/health")
def health() -> dict:
    return {"status": "ok", "service": "ferris-pilot", "providers": len(router.providers), "sessions": len(store.sessions)}

@app.get("/models")
def models() -> dict:
    return {"models": router.models()}

async def dispatch(request: RpcRequest, session_id: str) -> RpcResponse:
    p = request.params
    try:
        if request.method == "pair.request":
            return RpcResponse(id=request.id, result={"code": store.create_pairing_code(session_id), "expires_in": 300})
        if request.method == "pair.confirm":
            return RpcResponse(id=request.id, result={"paired": store.confirm_pairing(session_id, str(p["code"]))})
        if request.method == "target.acquire":
            ok = store.acquire_target(session_id, str(p["target_id"]))
            return RpcResponse(id=request.id, result={"acquired": ok})
        if request.method == "target.release":
            return RpcResponse(id=request.id, result={"released": store.release_target(session_id, str(p["target_id"]))})
        if request.method in {"screen.diff", "annotation.upsert", "interrupt"}:
            target = str(p["target_id"])
            store.assert_target(session_id, target)
            return RpcResponse(id=request.id, result={"accepted": True, "method": request.method})
        if request.method == "provider.route":
            return RpcResponse(id=request.id, result=router.route(str(p.get("prompt", "")), p.get("model")))
        if request.method == "models.list":
            return RpcResponse(id=request.id, result={"models": router.models()})
        if request.method == "health.get":
            return RpcResponse(id=request.id, result=health())
        if request.method == "tool.install.request":
            item = tools.request(session_id, str(p["tool"]))
            return RpcResponse(id=request.id, result=item.__dict__)
        if request.method == "tool.install.confirm":
            item = tools.confirm(session_id, str(p["request_id"]), bool(p.get("approved", False)))
            return RpcResponse(id=request.id, result=item.__dict__)
        return RpcResponse(id=request.id, error={"code": -32601, "message": "method not found"})
    except (KeyError, PermissionError, RuntimeError, ValueError) as exc:
        return RpcResponse(id=request.id, error={"code": -32000, "message": str(exc)})

@app.websocket("/ws/{session_id}")
async def websocket_endpoint(websocket: WebSocket, session_id: str) -> None:
    await websocket.accept()
    store.session(session_id)
    try:
        while True:
            raw = await websocket.receive_json()
            try:
                request = RpcRequest.model_validate(raw)
                response = await dispatch(request, session_id)
            except ValidationError as exc:
                response = RpcResponse(id=raw.get("id") if isinstance(raw, dict) else None, error={"code": -32600, "message": "invalid request", "data": exc.errors()})
            await websocket.send_json(response.model_dump(exclude_none=True))
    except WebSocketDisconnect:
        return
