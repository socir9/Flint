from __future__ import annotations

from datetime import UTC, datetime
from typing import Any
from uuid import UUID

from orbitchat.adapters.redis import RedisAdapter
from orbitchat.core.ids import uuid7
from orbitchat.realtime.publisher import user_event_channel
from orbitchat.realtime.schemas import RealtimeEvent


async def publish_ephemeral_event(
    redis: RedisAdapter,
    *,
    recipient_user_ids: set[UUID],
    event_type: str,
    data: dict[str, Any],
    occurred_at: datetime | None = None,
) -> None:
    timestamp = occurred_at or datetime.now(UTC)
    for recipient_user_id in sorted(recipient_user_ids, key=str):
        event = RealtimeEvent(
            event_id=uuid7(),
            type=event_type,
            sequence=0,
            occurred_at=timestamp,
            data=data,
        )
        await redis.publish(user_event_channel(recipient_user_id), event.model_dump_json())
