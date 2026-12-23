from __future__ import annotations

import secrets
import string
from dataclasses import dataclass, field
from datetime import datetime, timedelta, timezone

PAIRING_TTL = timedelta(minutes=5)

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
        self.pairing_codes: dict[str, tuple[str, datetime]] = {}
        self.locks: dict[str, str] = {}
        self.active_session_id: str | None = None

    def session(self, session_id: str) -> Session:
        current = self.sessions.setdefault(session_id, Session(session_id))
        current.last_seen = datetime.now(timezone.utc)
        return current

    def create_pairing_code(self, session_id: str = "portal") -> str:
        alphabet = string.ascii_uppercase + string.digits
        while True:
            code = "".join(secrets.choice(alphabet) for _ in range(8))
            if code not in self.pairing_codes:
                break
        self.pairing_codes[code] = (session_id, datetime.now(timezone.utc) + PAIRING_TTL)
        return code

    def regenerate_pairing_code(self) -> str:
        self.pairing_codes.clear()
        return self.create_pairing_code("portal")

    def current_pairing(self) -> tuple[str | None, int]:
        now = datetime.now(timezone.utc)
        valid = [(code, expires) for code, (_, expires) in self.pairing_codes.items() if expires > now]
        if not valid:
            self.pairing_codes.clear()
            return None, 0
        code, expires = max(valid, key=lambda item: item[1])
        return code, max(0, int((expires - now).total_seconds()))

    def confirm_pairing(self, session_id: str, code: str) -> bool:
        entry = self.pairing_codes.get(code.upper())
        if not entry or entry[1] <= datetime.now(timezone.utc):
            self.pairing_codes.pop(code.upper(), None)
            return False
        owner, _ = entry
        if owner not in {session_id, "portal"}:
            return False
        if self.active_session_id and self.active_session_id != session_id:
            self.session(self.active_session_id).paired = False
        self.session(session_id).paired = True
        self.active_session_id = session_id
        self.pairing_codes.pop(code.upper(), None)
        return True

    def revoke_active(self) -> bool:
        if not self.active_session_id:
            return False
        session = self.session(self.active_session_id)
        session.paired = False
        if session.target_id:
            self.locks.pop(session.target_id, None)
            session.target_id = None
        self.active_session_id = None
        self.pairing_codes.clear()
        return True

    def status(self) -> dict:
        code, expires_in = self.current_pairing()
        active = self.sessions.get(self.active_session_id or "") if self.active_session_id else None
        return {
            "paired": bool(active and active.paired),
            "session_id": active.session_id if active and active.paired else None,
            "last_seen": active.last_seen.isoformat() if active and active.paired else None,
            "code": code,
            "expires_in": expires_in,
        }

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
