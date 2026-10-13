from __future__ import annotations

import asyncio
import contextlib
import logging
import time
from datetime import UTC, datetime
from typing import Final
from uuid import UUID

from sqlalchemy import func, select, text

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
        self._last_recipient: UUID | None = None
        self._retry_after: dict[UUID, float] = {}
        self._publish_failed = False
        self.metrics = getattr(database, "metrics", None)
        self._metrics_due = 0.0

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
        failures = 0
        while not self._stop.is_set():
            self._publish_failed = False
            try:
                published = await self.publish_once()
            except Exception:
                logger.exception("outbox_publish_iteration_failed")
                self._publish_failed = True
                published = 0
            failures = min(failures + 1, 8) if self._publish_failed else 0
            if published == 0 or failures:
                delay = (
                    min(30.0, max(0.25, self.poll_seconds) * 2**failures)
                    if failures
                    else self.poll_seconds
                )
                with contextlib.suppress(TimeoutError):
                    await asyncio.wait_for(self._stop.wait(), timeout=delay)

    async def publish_once(
        self, *, recipient_limit: int = 50, event_limit_per_recipient: int = 100
    ) -> int:
        now = time.monotonic()
        self._retry_after = {user: due for user, due in self._retry_after.items() if due > now}
        async with self.database.sessions() as discovery:
            if self.metrics is not None and now >= self._metrics_due:
                pending = await discovery.scalar(
                    select(func.count())
                    .select_from(OutboxEvent)
                    .where(OutboxEvent.published_at.is_(None))
                )
                self.metrics.gauge("outbox_pending_events", float(pending or 0))
                self._metrics_due = now + 5.0
            statement = (
                select(OutboxEvent.recipient_user_id)
                .where(OutboxEvent.published_at.is_(None))
                .distinct()
                .order_by(OutboxEvent.recipient_user_id)
                .limit(recipient_limit)
            )
            if self._retry_after:
                statement = statement.where(OutboxEvent.recipient_user_id.not_in(self._retry_after))
            after = (
                statement.where(OutboxEvent.recipient_user_id > self._last_recipient)
                if self._last_recipient
                else statement
            )
            recipient_ids = list((await discovery.scalars(after)).all())
            if not recipient_ids and self._last_recipient is not None:
                recipient_ids = list((await discovery.scalars(statement)).all())
            self._last_recipient = recipient_ids[-1] if recipient_ids else None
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
                    if self.metrics is not None:
                        self.metrics.increment("outbox_publish_attempts_total")
                        if event.publish_attempts:
                            self.metrics.increment("outbox_publish_retries_total")
                    event.publish_attempts += 1
                if not events:
                    continue
                try:
                    await self.redis.publish_batch(
                        user_event_channel(recipient_id),
                        [outbox_event_envelope(event).model_dump_json() for event in events],
                    )
                except Exception:
                    self._publish_failed = True
                    self._retry_after[recipient_id] = time.monotonic() + min(
                        30.0, max(0.25, self.poll_seconds) * 2 ** min(events[0].publish_attempts, 8)
                    )
                    logger.exception("outbox_event_publish_failed recipient_id=%s", recipient_id)
                    continue
                for event in events:
                    published_at = datetime.now(UTC)
                    event.published_at = published_at
                    if self.metrics is not None:
                        self.metrics.increment("outbox_published_total")
                        self.metrics.increment(
                            "outbox_publish_lag_seconds_sum",
                            max(0.0, (published_at - event.occurred_at).total_seconds()),
                        )
                    published_count += 1
        return published_count
