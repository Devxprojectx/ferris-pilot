from fastapi.testclient import TestClient

from ferrispilot.app import app, store
from ferrispilot.protocol import load_schema

client = TestClient(app)

def test_schema_has_methods():
    schema = load_schema()
    assert "health.get" in schema["properties"]["method"]["enum"]

def test_health_and_models():
    assert client.get("/health").json()["status"] == "ok"
    assert client.get("/models").json()["models"][0]["provider"] == "local"

def test_pair_and_target_lock():
    session = "test-session"
    with client.websocket_connect(f"/ws/{session}") as code:
        code.send_json({"jsonrpc": "2.0", "id": 1, "method": "pair.request", "params": {}})
        pairing = code.receive_json()["result"]["code"]
        code.send_json({"jsonrpc": "2.0", "id": 2, "method": "pair.confirm", "params": {"code": pairing}})
        assert code.receive_json()["result"]["paired"]
        code.send_json({"jsonrpc": "2.0", "id": 3, "method": "target.acquire", "params": {"target_id": "desktop"}})
        assert code.receive_json()["result"]["acquired"]
        code.send_json({"jsonrpc": "2.0", "id": 4, "method": "screen.diff", "params": {"target_id": "desktop", "sequence": 1, "rects": []}})
        assert code.receive_json()["result"]["accepted"]

def test_lock_is_exclusive():
    assert store.acquire_target("a", "exclusive")
    assert not store.acquire_target("b", "exclusive")
    assert store.release_target("a", "exclusive")
