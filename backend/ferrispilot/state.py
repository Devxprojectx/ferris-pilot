from __future__ import annotations

import secrets
import string
from dataclasses import dataclass, field
from datetime import datetime, timezone

@dataclass
class Session:
    session_id: str
    paired: bool = False
    target_id: str | None = None
    memory: list[dict] = field(default_factory=list)
    last_seen: datetime = field(default_factory=lambda: datetime.now(timezone.utc))

class SessionStore:
    def __init__(self) -> None:
        self.sessions: dict[str, Session] = {}
        self.pairing_codes: dict[str, str] = {}
        self.locks: dict[str, str] = {}

    def session(self, session_id: str) -> Session:
        return self.sessions.setdefault(session_id, Session(session_id))

    def create_pairing_code(self, session_id: str) -> str:
        alphabet = string.ascii_uppercase + string.digits
        code = "".join(secrets.choice(alphabet) for _ in range(8))
        self.pairing_codes[code] = session_id
        return code

    def confirm_pairing(self, session_id: str, code: str) -> bool:
        owner = self.pairing_codes.get(code.upper())
        if owner != session_id:
            return False
        self.session(session_id).paired = True
        self.pairing_codes.pop(code.upper(), None)
        return True

    def acquire_target(self, session_id: str, target_id: str) -> bool:
        current = self.locks.get(target_id)
        if current and current != session_id:
            return False
        self.locks[target_id] = session_id
        self.session(session_id).target_id = target_id
        return True

    def release_target(self, session_id: str, target_id: str) -> bool:
        if self.locks.get(target_id) != session_id:
            return False
        self.locks.pop(target_id, None)
        if self.session(session_id).target_id == target_id:
            self.session(session_id).target_id = None
        return True

    def assert_target(self, session_id: str, target_id: str) -> None:
        if self.locks.get(target_id) != session_id:
            raise PermissionError("target is not locked by this session")

    def remember(self, session_id: str, item: dict) -> None:
        self.session(session_id).memory.append(item)
