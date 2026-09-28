from __future__ import annotations

import json
from dataclasses import dataclass
from datetime import UTC, datetime
from hashlib import sha256
from typing import Any
from uuid import UUID

from sqlalchemy import and_, or_, select
from sqlalchemy.ext.asyncio import AsyncSession

from orbitchat.audit.schemas import ServerAuditEntry, ServerAuditPage
from orbitchat.config import Settings
from orbitchat.core.errors import ApiError
from orbitchat.core.ids import uuid7
from orbitchat.core.pagination import decode_cursor, encode_cursor
from orbitchat.db.models import AuditLog, Permission, User
from orbitchat.permissions.service import require_permission

_SERVER_METADATA_KEYS = frozenset(
    {
        "reason",
        "target_user_id",
        "channel_id",
        "author_id",
        "attachment_count",
        "fields",
        "role_id",
        "ban_id",
        "duration_seconds",
        "timeout_until",
        "slowmode_seconds",
        "previous_slowmode_seconds",
    }
)


@dataclass(frozen=True, slots=True)
class AuditFilters:
    action: str | None = None
    actor_id: UUID | None = None
    target_type: str | None = None
    target_id: UUID | None = None
    after: datetime | None = None
    before: datetime | None = None

    def fingerprint(self) -> str:
        values = {
            "action": self.action,
            "actor_id": str(self.actor_id) if self.actor_id else None,
            "target_type": self.target_type,
            "target_id": str(self.target_id) if self.target_id else None,
            "after": self.after.astimezone(UTC).isoformat() if self.after else None,
            "before": self.before.astimezone(UTC).isoformat() if self.before else None,
        }
        return sha256(json.dumps(values, sort_keys=True).encode("utf-8")).hexdigest()[:24]


def add_audit_event(
    session: AsyncSession,
    *,
    action: str,
    request_id: str,
    occurred_at: datetime,
    server_id: UUID | None = None,
    actor_id: UUID | None = None,
    session_id: UUID | None = None,
    target_type: str | None = None,
    target_id: UUID | None = None,
    metadata_safe: dict[str, Any] | None = None,
) -> None:
    session.add(
        AuditLog(
            id=uuid7(),
            server_id=server_id,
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


class ServerAuditService:
    def __init__(self, session: AsyncSession, settings: Settings) -> None:
        self.session = session
        self.settings = settings

    async def list(
        self,
        user_id: UUID,
        server_id: UUID,
        *,
        limit: int,
        cursor: str | None,
        filters: AuditFilters,
    ) -> ServerAuditPage:
        await require_permission(
            self.session,
            server_id=server_id,
            user_id=user_id,
            permission=Permission.VIEW_AUDIT_LOG,
        )
        for value in (filters.after, filters.before):
            if value is not None and value.utcoffset() is None:
                raise ApiError(422, "audit_time_zone_required", "Date filters require a time zone")
        if filters.after and filters.before and filters.after >= filters.before:
            raise ApiError(422, "invalid_audit_dates", "The start must precede the end")

        statement = (
            select(AuditLog, User.username)
            .outerjoin(User, User.id == AuditLog.actor_id)
            .where(AuditLog.server_id == server_id)
        )
        if filters.action:
            statement = statement.where(AuditLog.action == filters.action)
        if filters.actor_id:
            statement = statement.where(AuditLog.actor_id == filters.actor_id)
        if filters.target_type:
            statement = statement.where(AuditLog.target_type == filters.target_type)
        if filters.target_id:
            statement = statement.where(AuditLog.target_id == filters.target_id)
        if filters.after:
            statement = statement.where(AuditLog.occurred_at >= filters.after)
        if filters.before:
            statement = statement.where(AuditLog.occurred_at < filters.before)

        fingerprint = filters.fingerprint()
        if cursor is not None:
            payload = decode_cursor(cursor, self.settings)
            try:
                if (
                    set(payload) != {"server_id", "filters", "occurred_at", "id"}
                    or payload["server_id"] != str(server_id)
                    or payload["filters"] != fingerprint
                ):
                    raise ValueError("cursor scope mismatch")
                last_time = datetime.fromisoformat(payload["occurred_at"])
                last_id = UUID(payload["id"])
                if last_time.utcoffset() is None:
                    raise ValueError("cursor requires a timezone")
            except (KeyError, ValueError) as exc:
                raise ApiError(400, "invalid_cursor", "Pagination cursor is invalid") from exc
            statement = statement.where(
                or_(
                    AuditLog.occurred_at < last_time,
                    and_(AuditLog.occurred_at == last_time, AuditLog.id < last_id),
                )
            )

        rows = (
            await self.session.execute(
                statement.order_by(AuditLog.occurred_at.desc(), AuditLog.id.desc()).limit(limit + 1)
            )
        ).all()
        selected = rows[:limit]
        next_cursor = None
        if len(rows) > limit:
            last = selected[-1][0]
            next_cursor = encode_cursor(
                {
                    "server_id": str(server_id),
                    "filters": fingerprint,
                    "occurred_at": last.occurred_at.isoformat(),
                    "id": str(last.id),
                },
                self.settings,
            )
        return ServerAuditPage(
            items=[
                ServerAuditEntry(
                    id=audit.id,
                    server_id=server_id,
                    actor_id=audit.actor_id,
                    actor_username=actor_username,
                    action=audit.action,
                    target_type=audit.target_type,
                    target_id=audit.target_id,
                    occurred_at=audit.occurred_at,
                    metadata_safe={
                        key: value
                        for key, value in audit.metadata_safe.items()
                        if key in _SERVER_METADATA_KEYS
                    },
                )
                for audit, actor_username in selected
            ],
            next_cursor=next_cursor,
        )
