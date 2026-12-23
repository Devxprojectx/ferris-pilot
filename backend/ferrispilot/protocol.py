from __future__ import annotations

import json
from pathlib import Path
from typing import Any, Literal
from pydantic import BaseModel, Field, ConfigDict

ROOT = Path(__file__).resolve().parents[2]
PROTOCOL_PATH = ROOT / "shared" / "protocol.json"

class RpcRequest(BaseModel):
    model_config = ConfigDict(extra="allow")
    jsonrpc: Literal["2.0"] = "2.0"
    id: str | int | None = None
    method: str
    params: dict[str, Any] = Field(default_factory=dict)

class RpcResponse(BaseModel):
    jsonrpc: Literal["2.0"] = "2.0"
    id: str | int | None = None
    result: Any | None = None
    error: dict[str, Any] | None = None

class PairRequest(BaseModel):
    code: str = Field(min_length=8, max_length=8, pattern=r"^[A-Z0-9]{8}$")

class TargetParams(BaseModel):
    session_id: str = Field(min_length=1)
    target_id: str = Field(min_length=1)

def load_schema() -> dict[str, Any]:
    return json.loads(PROTOCOL_PATH.read_text(encoding="utf-8"))

def validate_protocol_schema() -> None:
    schema = load_schema()
    required = {"$schema", "title", "type", "required", "properties"}
    missing = required - schema.keys()
    if missing:
        raise ValueError(f"protocol schema missing keys: {sorted(missing)}")
    if schema["properties"]["jsonrpc"].get("const") != "2.0":
        raise ValueError("protocol must define JSON-RPC 2.0")
