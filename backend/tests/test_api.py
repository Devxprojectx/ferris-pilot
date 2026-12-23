from datetime import datetime, timedelta, timezone

from fastapi.testclient import TestClient

from ferrispilot.app import app, store

client = TestClient(app)


def setup_function() -> None:
    store.revoke_active()
    store.pairing_codes.clear()
    store.create_api_pairing_code()


def test_api_pair_success_and_status_connected() -> None:
    code = store.current_pairing()[0]
    response = client.post("/api/pair", json={"code": f"  {code.lower()}  "})
    assert response.status_code == 200
    body = response.json()
    assert body["ok"] is True
    assert len(body["session_token"]) >= 32
    status = client.get("/api/status")
    assert status.status_code == 200
    assert status.json()["connected"] is True
    assert status.json()["session"]["session_id"]


def test_api_pair_failure_is_unauthorized() -> None:
    response = client.post("/api/pair", json={"code": "wrong!"})
    assert response.status_code == 401
    assert response.json()["ok"] is False
    assert "invalid" in response.json()["detail"].lower()
    assert "6-character" in response.json()["detail"]


def test_api_pair_accepts_query_code_and_status_does_not_rotate() -> None:
    code = store.current_pairing()[0]
    assert client.get("/api/status").json()["active_code"] == code
    response = client.post("/api/pair", params={"code": f" {code.lower()} "})
    assert response.status_code == 200
    assert response.json()["ok"] is True


def test_pairing_codes_expire_after_thirty_minutes() -> None:
    code = store.current_pairing()[0]
    owner, _ = store.pairing_codes[code]
    store.pairing_codes[code] = (owner, datetime.now(timezone.utc) + timedelta(minutes=30))
    assert store.current_pairing()[0] == code
    store.pairing_codes[code] = (owner, datetime.now(timezone.utc) - timedelta(seconds=1))
    assert store.current_pairing() == (None, 0)
    assert client.get("/api/status").json()["active_code"] is None


def test_cors_allows_browser_clients() -> None:
    response = client.options(
        "/api/status",
        headers={"Origin": "https://example.test", "Access-Control-Request-Method": "GET"},
    )
    assert response.status_code == 200
    assert response.headers["access-control-allow-origin"] == "*"


def test_api_chat_requires_pairing_and_returns_actions() -> None:
    code = store.current_pairing()[0]
    token = client.post("/api/pair", json={"code": code}).json()["session_token"]
    response = client.post("/api/chat", json={"session_token": token, "message": "hello"})
    assert response.status_code == 200
    assert response.json()["reply"] == "Local-only response: hello"
    assert response.json()["actions"] == []
    assert client.get("/api/status").json()["chat_history"]["messages"] == 1


def test_api_chat_rejects_unknown_token() -> None:
    response = client.post("/api/chat", json={"session_token": "not-valid", "message": "hello"})
    assert response.status_code == 401
