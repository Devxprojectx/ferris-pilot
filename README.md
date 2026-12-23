# FerrisPilot

FerrisPilot is a local-first desktop control plane for explicit, auditable automation. The repository is an original baseline: a Python protocol gateway and a Rust/egui client share one JSON-RPC/WebSocket contract.

## Architecture

- `shared/protocol.json` is the source of truth for JSON-RPC methods, pairing, target locks, interrupts, screen diffs, annotations, tool installs, provider routing, and health.
- `backend/` contains a FastAPI WebSocket gateway with Pydantic validation, in-memory sessions/memory, one-time pairing codes, exclusive target locks, deterministic local provider routing, failover-ready provider registration, and confirmation-gated tool installs.
- `client/` contains the cross-platform eframe client. Windows-only integration is isolated behind `cfg(windows)`.
- `codespace/` provides a development container and local startup script.

## Scope lock and modes

This baseline intentionally does not execute arbitrary remote commands, call external model providers, persist secrets, capture screens, or claim Windows API compatibility on Linux. The default mode is **local-safe**: providers are deterministic stubs, installs are proposals until explicitly confirmed, and target-bound messages are rejected unless the session owns the target lock. A future Windows mode may add UI Automation and overlay integration behind reviewable feature boundaries.

## Threat model

Assume the local gateway may receive malformed or replayed messages and that another local client may compete for a target. The protocol uses strict JSON-RPC shape validation, short pairing codes, session-scoped authorization, exclusive target locks, explicit install confirmation, and no network provider calls by default. This is not a remote security boundary: bind to loopback, protect the host, and replace in-memory state with authenticated durable storage before multi-user deployment.

## Setup

```bash
cd backend
python3 -m venv .venv && . .venv/bin/activate
python -m pip install -e '.[test]'
pytest
python -m ferrispilot
```

The gateway listens on `127.0.0.1:8787`; health is available at `/health`, models at `/models`, and WebSocket JSON-RPC at `/ws/{session_id}`. In a devcontainer, run `bash codespace/start.sh`; it installs dependencies and logs an eight-character pairing code.

For the Rust client:

```bash
cd client
cargo fmt
cargo check
cargo test
```

## Windows limitations

Linux can validate the portable Rust client and backend only. Windows UI Automation, overlays, administrator manifests, and native input behavior are guarded for Windows and require a Windows build/run. No claim is made that those APIs work or are tested in this sandbox.

## License and provenance

FerrisPilot code and architecture in this repository are original. No proprietary implementation or third-party project code is copied.
