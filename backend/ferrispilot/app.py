from __future__ import annotations

import asyncio
import json
from fastapi import Body, FastAPI, HTTPException, Request, WebSocket, WebSocketDisconnect
from fastapi.middleware.cors import CORSMiddleware
from fastapi.responses import HTMLResponse, JSONResponse
from pydantic import BaseModel, Field, ValidationError

from .protocol import RpcRequest, RpcResponse, validate_protocol_schema
from .providers import ProviderRouter
from .state import SessionStore
from .tools import ToolInstallManager

validate_protocol_schema()
app = FastAPI(title="FerrisPilot", version="0.1.0")
app.add_middleware(
    CORSMiddleware,
    allow_origins=["*"],
    allow_methods=["*"],
    allow_headers=["*"],
)
store = SessionStore()
router = ProviderRouter()
tools = ToolInstallManager()


class ApiPairRequest(BaseModel):
    code: str = Field(min_length=1)


class ApiChatRequest(BaseModel):
    session_token: str = Field(min_length=1)
    message: str = Field(min_length=1)
    screenshot_b64: str | None = None
    api_keys: dict[str, str] | None = None
    tools: list[str] | None = None


PORTAL_HTML = r'''<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>FerrisPilot Pairing Portal</title><style>:root{color-scheme:dark;--bg:#080b12;--panel:#111827;--line:#263247;--text:#eef2ff;--muted:#94a3b8;--amber:#fbbf24;--green:#34d399}*{box-sizing:border-box}body{margin:0;min-height:100vh;display:grid;place-items:center;background:radial-gradient(circle at 20% 10%,#172554 0,transparent 40%),var(--bg);font-family:system-ui;color:var(--text)}main{width:min(680px,calc(100% - 32px));background:rgba(17,24,39,.9);border:1px solid var(--line);border-radius:24px;padding:38px;box-shadow:0 24px 80px #0008}.brand{letter-spacing:.16em;text-transform:uppercase;color:#93c5fd;font-size:12px;font-weight:700}.title{font-size:32px}.sub,.info{color:var(--muted)}.code{font:700 clamp(36px,10vw,68px)/1.1 monospace;letter-spacing:.16em;text-align:center;padding:24px 8px;background:#0b1220;border:1px solid #334155;border-radius:16px}.meta{text-align:center;color:var(--muted);font:14px monospace;margin:12px 0 24px}.row{display:flex;gap:12px;flex-wrap:wrap}button{border:0;border-radius:10px;padding:12px 16px;font-weight:700;cursor:pointer;background:#93c5fd}button.secondary{background:#263247;color:var(--text)}.status{display:flex;gap:10px;margin:28px 0 16px;padding:14px;border:1px solid var(--line);border-radius:12px;color:var(--amber)}.status.connected{color:var(--green)}</style></head><body><main><div class="brand">FerrisPilot · GitHub Mode</div><h1 class="title">Pair your desktop agent</h1><p class="sub">Paste this one-time code into the FerrisPilot client with this forwarded URL.</p><div id="code" class="code">------</div><div id="countdown" class="meta">Generating secure code…</div><div class="row"><button id="copy">Copy Code</button><button id="regen" class="secondary">Regenerate Pairing Code</button></div><div id="status" class="status">● <span>Waiting for FerrisPilot Windows Client…</span></div><div id="info" class="info"></div></main><script>let state={};const $=id=>document.getElementById(id);function render(){ $('code').textContent=state.active_code||'------';$('countdown').textContent=state.active_code?`Expires in ${state.expires_in||0} seconds`:'Code expired or consumed — regenerate to pair again';const c=!!state.connected;$('status').className='status'+(c?' connected':'');$('status').lastElementChild.textContent=c?'Connected to FerrisPilot Desktop':'Waiting for FerrisPilot Windows Client…';$('info').textContent=c?`Session: ${state.session.session_id} · Messages: ${state.chat_history.messages}`:''}async function refresh(){state=await(await fetch('/api/status')).json();render()}$('copy').onclick=async()=>{if(state.active_code){await navigator.clipboard.writeText(`${location.origin}|${state.active_code}`)}};$('regen').onclick=async()=>{state=await(await fetch('/api/regenerate',{method:'POST'})).json();render()};refresh();setInterval(refresh,1500)</script></body></html>'''


@app.get("/", response_class=HTMLResponse)
def portal() -> str:
    if not store.current_pairing()[0] and not store.active_session_id:
        store.create_api_pairing_code()
    return PORTAL_HTML


@app.get("/health")
def health() -> dict:
    return {"status": "ok", "service": "ferris-pilot", "providers": len(router.providers), "sessions": len(store.sessions)}


@app.get("/models")
def models() -> dict:
    return {"models": router.models()}


@app.get("/api/status")
def api_status() -> dict:
    return store.api_status()


@app.post("/api/pair")
def api_pair(http_request: Request, request: ApiPairRequest | None = Body(default=None)) -> dict:
    raw_code = request.code if request is not None else http_request.query_params.get("code", "")
    code = raw_code.strip().upper()
    token = store.pair_api(code) if code else None
    if token is None:
        return JSONResponse(
            status_code=401,
            content={"ok": False, "detail": "Invalid or expired pairing code; expected a 6-character letters-and-digits code"},
        )
    return {"ok": True, "session_token": token}


@app.post("/api/regenerate")
def api_regenerate() -> dict:
    store.revoke_active()
    store.create_api_pairing_code()
    return store.api_status()


@app.post("/api/chat")
def api_chat(request: ApiChatRequest) -> dict:
    session = store.session_for_token(request.session_token)
    if session is None or not session.paired:
        raise HTTPException(status_code=401, detail="Invalid or inactive session token")
    routed = router.route(request.message)
    reply = routed.get("output", "Local provider returned no output")
    store.remember(session.session_id, {"message": request.message, "reply": reply})
    return {"reply": reply, "actions": []}


@app.get("/pairing/status")
def pairing_status() -> dict:
    return store.status()


@app.post("/pairing/regenerate")
def pairing_regenerate() -> dict:
    store.revoke_active()
    store.create_pairing_code()
    return store.status()


@app.post("/pairing/revoke")
def pairing_revoke() -> dict:
    store.revoke_active()
    store.create_pairing_code()
    return store.status()


async def dispatch(request: RpcRequest, session_id: str) -> RpcResponse:
    p = request.params
    try:
        if request.method == "pair.request":
            return RpcResponse(id=request.id, result={"code": store.create_pairing_code(session_id), "expires_in": 1800})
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


@app.websocket("/ws/status")
async def status_websocket(websocket: WebSocket) -> None:
    await websocket.accept()
    try:
        while True:
            await websocket.send_text(json.dumps(store.status()))
            await asyncio.sleep(1)
    except WebSocketDisconnect:
        return
