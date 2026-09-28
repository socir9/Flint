from __future__ import annotations

from datetime import datetime
from typing import Any
from uuid import UUID

from pydantic import BaseModel


class ServerAuditEntry(BaseModel):
    id: UUID
    server_id: UUID
    actor_id: UUID | None
    actor_username: str | None
    action: str
    target_type: str | None
    target_id: UUID | None
    occurred_at: datetime
    metadata_safe: dict[str, Any]


class ServerAuditPage(BaseModel):
    items: list[ServerAuditEntry]
    next_cursor: str | None
