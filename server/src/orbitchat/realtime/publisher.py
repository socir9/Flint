from __future__ import annotations

import asyncio
import contextlib
import logging
from datetime import UTC, datetime
from typing import Final
from uuid import UUID

from sqlalchemy import select, text

from orbitchat.adapters.redis import RedisAdapter
from orbitchat.db.models import OutboxEvent
from orbitchat.db.session import Database
from orbitchat.realtime.schemas import RealtimeEvent

logger = logging.getLogger(__name__)
USER_CHANNEL_PREFIX: Final = "orbitchat:events:user:"


def user_event_channel(user_id: UUID) -> str:
    return f"{USER_CHANNEL_PREFIX}{user_id}"


def outbox_event_envelope(event: OutboxEvent) -> RealtimeEvent:
    return RealtimeEvent(
        event_id=event.id,
        type=event.event_type,
        sequence=event.sequence,
        occurred_at=event.occurred_at,
        data=event.data,
    )


class OutboxPublisher:
    def __init__(self, database: Database, redis: RedisAdapter, *, poll_seconds: float) -> None:
        self.database = database
        self.redis = redis
        self.poll_seconds = poll_seconds
        self._stop = asyncio.Event()
        self._task: asyncio.Task[None] | None = None

    async def start(self) -> None:
        if self._task is None:
            self._stop.clear()
            self._task = asyncio.create_task(self._run(), name="orbitchat-outbox-publisher")

    async def close(self) -> None:
        self._stop.set()
        task = self._task
        if task is not None:
            await task
            self._task = None

    async def _run(self) -> None:
        while not self._stop.is_set():
            try:
                published = await self.publish_once()
            except Exception:
                logger.exception("outbox_publish_iteration_failed")
                published = 0
            if published == 0:
                with contextlib.suppress(TimeoutError):
                    await asyncio.wait_for(self._stop.wait(), timeout=self.poll_seconds)

    async def publish_once(
        self, *, recipient_limit: int = 50, event_limit_per_recipient: int = 100
    ) -> int:
        async with self.database.sessions() as discovery:
            recipient_ids = list(
                (
                    await discovery.scalars(
                        select(OutboxEvent.recipient_user_id)
                        .where(OutboxEvent.published_at.is_(None))
                        .distinct()
                        .order_by(OutboxEvent.recipient_user_id)
                        .limit(recipient_limit)
                    )
                ).all()
            )
        published_count = 0
        for recipient_id in recipient_ids:
            async with self.database.sessions() as session, session.begin():
                acquired = await session.scalar(
                    text("SELECT pg_try_advisory_xact_lock(hashtext(:recipient))"),
                    {"recipient": str(recipient_id)},
                )
                if not acquired:
                    continue
                events = list(
                    (
                        await session.scalars(
                            select(OutboxEvent)
                            .where(
                                OutboxEvent.recipient_user_id == recipient_id,
                                OutboxEvent.published_at.is_(None),
                            )
                            .order_by(OutboxEvent.sequence)
                            .limit(event_limit_per_recipient)
                            .with_for_update()
                        )
                    ).all()
                )
                for event in events:
                    event.publish_attempts += 1
                    try:
                        await self.redis.publish(
                            user_event_channel(recipient_id),
                            outbox_event_envelope(event).model_dump_json(),
                        )
                    except Exception:
                        logger.exception(
                            "outbox_event_publish_failed event_id=%s recipient_id=%s",
                            event.id,
                            recipient_id,
                        )
                        break
                    event.published_at = datetime.now(UTC)
                    published_count += 1
        return published_count
