from __future__ import annotations

import asyncio
import json
from fastapi import FastAPI, WebSocket, WebSocketDisconnect
from fastapi.responses import HTMLResponse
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

PORTAL_HTML = r'''<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>FerrisPilot Pairing Portal</title><style>
:root{color-scheme:dark;--bg:#080b12;--panel:#111827;--line:#263247;--text:#eef2ff;--muted:#94a3b8;--amber:#fbbf24;--green:#34d399;--red:#fb7185;}
*{box-sizing:border-box}body{margin:0;min-height:100vh;display:grid;place-items:center;background:radial-gradient(circle at 20% 10%,#172554 0,transparent 40%),var(--bg);font-family:Inter,ui-sans-serif,system-ui,sans-serif;color:var(--text)}main{width:min(680px,calc(100% - 32px));background:rgba(17,24,39,.88);border:1px solid var(--line);border-radius:24px;padding:38px;box-shadow:0 24px 80px #0008;backdrop-filter:blur(16px)}.brand{letter-spacing:.16em;text-transform:uppercase;color:#93c5fd;font-size:12px;font-weight:700}.title{font-size:32px;margin:10px 0 8px}.sub{color:var(--muted);margin:0 0 28px}.code{font:700 clamp(36px,10vw,68px)/1.1 "JetBrains Mono",ui-monospace,monospace;letter-spacing:.16em;text-align:center;padding:24px 8px;background:#0b1220;border:1px solid #334155;border-radius:16px;color:#f8fafc}.meta{text-align:center;color:var(--muted);font:14px "JetBrains Mono",monospace;margin:12px 0 24px}.row{display:flex;gap:12px;flex-wrap:wrap}button{border:0;border-radius:10px;padding:12px 16px;font-weight:700;color:#08111f;background:#93c5fd;cursor:pointer}button.secondary{background:#263247;color:var(--text)}button.danger{background:var(--red)}.status{display:flex;align-items:center;gap:10px;margin:28px 0 16px;padding:14px 16px;border:1px solid var(--line);border-radius:12px;color:var(--amber)}.status.connected{color:var(--green)}.dot{width:10px;height:10px;border-radius:50%;background:currentColor;box-shadow:0 0 0 5px color-mix(in srgb,currentColor 15%,transparent)}.info{color:var(--muted);font:13px "JetBrains Mono",monospace;min-height:18px}.foot{margin-top:28px;color:#64748b;font-size:12px}button:focus-visible{outline:2px solid #fff;outline-offset:2px}
</style></head><body><main><div class="brand">FerrisPilot · GitHub Mode</div><h1 class="title">Pair your desktop agent</h1><p class="sub">Paste this one-time code into the FerrisPilot Windows client with this forwarded URL.</p><div id="code" class="code">--------</div><div id="countdown" class="meta">Generating secure code…</div><div class="row"><button id="copy">Copy Code</button><button id="regen" class="secondary">Regenerate Pairing Code</button></div><div id="status" class="status"><span class="dot"></span><span>Waiting for FerrisPilot Windows Client…</span></div><div id="info" class="info"></div><div class="row" id="revokeRow" style="display:none;margin-top:16px"><button id="revoke" class="danger">Disconnect / Revoke Session</button></div><div class="foot">The code expires after 5 minutes. Only explicitly paired sessions may control a locked target.</div></main><script>
let state={}; const $=id=>document.getElementById(id);
function render(){ $('code').textContent=state.code||'--------'; $('countdown').textContent=state.code?`Expires in ${Math.max(0,state.expires_in||0)} seconds`:'Code consumed — regenerate to pair again'; const connected=!!state.paired; $('status').className='status'+(connected?' connected':''); $('status').lastElementChild.textContent=connected?'Connected to FerrisPilot Desktop':'Waiting for FerrisPilot Windows Client…'; $('info').textContent=connected?`Session: ${state.session_id} · Last seen: ${state.last_seen||'now'}`:''; $('revokeRow').style.display=connected?'flex':'none'; }
async function refresh(){state=await (await fetch('/pairing/status')).json();render()} $('copy').onclick=async()=>{if(state.code){await navigator.clipboard.writeText(`${location.origin}/ws/client ${state.code}`);$('copy').textContent='Copied connection string';setTimeout(()=>$('copy').textContent='Copy Code',1500)}}; $('regen').onclick=async()=>{state=await (await fetch('/pairing/regenerate',{method:'POST'})).json();render()}; $('revoke').onclick=async()=>{state=await (await fetch('/pairing/revoke',{method:'POST'})).json();render()};
let ws; function live(){ws=new WebSocket((location.protocol==='https:'?'wss://':'ws://')+location.host+'/ws/status');ws.onmessage=e=>{state=JSON.parse(e.data);render()};ws.onclose=()=>setTimeout(live,1500)} refresh();live();setInterval(()=>{if(state.expires_in>0){state.expires_in--;render()}},1000);
</script></body></html>'''

@app.get("/", response_class=HTMLResponse)
def portal() -> str:
    if not store.current_pairing()[0] and not store.active_session_id:
        store.create_pairing_code()
    return PORTAL_HTML

@app.get("/health")
def health() -> dict:
    return {"status": "ok", "service": "ferris-pilot", "providers": len(router.providers), "sessions": len(store.sessions)}

@app.get("/models")
def models() -> dict:
    return {"models": router.models()}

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

@app.websocket("/ws/status")
async def status_websocket(websocket: WebSocket) -> None:
    await websocket.accept()
    try:
        while True:
            await websocket.send_text(json.dumps(store.status()))
            await asyncio.sleep(1)
    except WebSocketDisconnect:
        return
