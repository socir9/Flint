from __future__ import annotations

from datetime import datetime
from typing import Any
from uuid import UUID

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
    sequence = await session.scalar(
        insert(EventSequence)
        .values(user_id=recipient_user_id, last_sequence=1)
        .on_conflict_do_update(
            index_elements=[EventSequence.user_id],
            set_={"last_sequence": EventSequence.last_sequence + 1},
        )
        .returning(EventSequence.last_sequence)
    )
    if sequence is None:  # pragma: no cover - database upsert invariant
        raise RuntimeError("event sequence allocation failed")
    event = OutboxEvent(
        recipient_user_id=recipient_user_id,
        sequence=sequence,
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
    recipient_overrides: dict[UUID, tuple[str, dict[str, Any]]] | None = None,
) -> None:
    recipients = sorted(recipient_user_ids, key=str)
    # Sorted chunks keep overlapping fanouts in the same lock order. An atomic
    # upsert increments existing streams and starts new streams at sequence 1.
    for offset in range(0, len(recipients), 500):
        rows = (
            await session.execute(
                insert(EventSequence)
                .values(
                    [
                        {"user_id": recipient, "last_sequence": 1}
                        for recipient in recipients[offset : offset + 500]
                    ]
                )
                .on_conflict_do_update(
                    index_elements=[EventSequence.user_id],
                    set_={"last_sequence": EventSequence.last_sequence + 1},
                )
                .returning(EventSequence.user_id, EventSequence.last_sequence)
            )
        ).all()
        session.add_all(
            [
                OutboxEvent(
                    recipient_user_id=recipient,
                    sequence=sequence,
                    event_type=(recipient_overrides or {}).get(recipient, (event_type, data))[0],
                    occurred_at=occurred_at,
                    data=(recipient_overrides or {}).get(recipient, (event_type, data))[1],
                    published_at=None,
                    publish_attempts=0,
                )
                for recipient, sequence in rows
            ]
        )
