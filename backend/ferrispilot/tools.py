from __future__ import annotations

from dataclasses import dataclass
from uuid import uuid4

@dataclass
class InstallRequest:
    request_id: str
    session_id: str
    tool: str
    status: str = "pending"

class ToolInstallManager:
    def __init__(self) -> None:
        self.requests: dict[str, InstallRequest] = {}

    def request(self, session_id: str, tool: str) -> InstallRequest:
        item = InstallRequest(str(uuid4()), session_id, tool)
        self.requests[item.request_id] = item
        return item

    def confirm(self, session_id: str, request_id: str, approved: bool) -> InstallRequest:
        item = self.requests.get(request_id)
        if not item or item.session_id != session_id:
            raise KeyError("unknown install request")
        item.status = "approved" if approved else "rejected"
        return item
