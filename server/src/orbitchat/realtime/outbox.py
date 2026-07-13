from __future__ import annotations

from datetime import datetime
from typing import Any
from uuid import UUID

from sqlalchemy import select
from sqlalchemy.dialects.postgresql import insert
from sqlalchemy.ext.asyncio import AsyncSession

from orbitchat.db.models import EventSequence, OutboxEvent


async def enqueue_event(
    session: AsyncSession,
    *,
    recipient_user_id: UUID,
    event_type: str,
    occurred_at: datetime,
    data: dict[str, Any],
) -> OutboxEvent:
    """Allocate a recipient-local sequence and persist an event in the caller's transaction."""
    await session.execute(
        insert(EventSequence)
        .values(user_id=recipient_user_id, last_sequence=0)
        .on_conflict_do_nothing(index_elements=[EventSequence.user_id])
    )
    sequence_row = await session.scalar(
        select(EventSequence).where(EventSequence.user_id == recipient_user_id).with_for_update()
    )
    if sequence_row is None:  # pragma: no cover - database invariant after upsert
        raise RuntimeError("event sequence allocation failed")
    sequence_row.last_sequence += 1
    event = OutboxEvent(
        recipient_user_id=recipient_user_id,
        sequence=sequence_row.last_sequence,
        event_type=event_type,
        occurred_at=occurred_at,
        data=data,
        published_at=None,
        publish_attempts=0,
    )
    session.add(event)
    return event


async def enqueue_events(
    session: AsyncSession,
    *,
    recipient_user_ids: set[UUID],
    event_type: str,
    occurred_at: datetime,
    data: dict[str, Any],
) -> None:
    for recipient_user_id in sorted(recipient_user_ids, key=str):
        await enqueue_event(
            session,
            recipient_user_id=recipient_user_id,
            event_type=event_type,
            occurred_at=occurred_at,
            data=data,
        )
