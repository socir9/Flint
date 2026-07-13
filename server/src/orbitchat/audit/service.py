from __future__ import annotations

from datetime import datetime
from typing import Any
from uuid import UUID

from sqlalchemy.ext.asyncio import AsyncSession

from orbitchat.core.ids import uuid7
from orbitchat.db.models import AuditLog


def add_audit_event(
    session: AsyncSession,
    *,
    action: str,
    request_id: str,
    occurred_at: datetime,
    actor_id: UUID | None = None,
    session_id: UUID | None = None,
    target_type: str | None = None,
    target_id: UUID | None = None,
    metadata_safe: dict[str, Any] | None = None,
) -> None:
    session.add(
        AuditLog(
            id=uuid7(),
            actor_id=actor_id,
            session_id=session_id,
            action=action,
            target_type=target_type,
            target_id=target_id,
            occurred_at=occurred_at,
            request_id=request_id,
            metadata_safe=metadata_safe or {},
        )
    )
