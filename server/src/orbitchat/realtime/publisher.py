from __future__ import annotations

import asyncio
import contextlib
import logging
import time
from datetime import UTC, datetime
from typing import Final
from uuid import UUID

from sqlalchemy import func, select, text, update
from sqlalchemy.ext.asyncio import AsyncSession

from orbitchat.adapters.redis import RedisAdapter
from orbitchat.core.async_io import finish_owned_task
from orbitchat.db.models import OutboxEvent
from orbitchat.db.session import Database
from orbitchat.realtime.push import FirebasePush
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
    def __init__(
        self,
        database: Database,
        redis: RedisAdapter,
        *,
        poll_seconds: float,
        push: FirebasePush | None = None,
    ) -> None:
        self.database = database
        self.redis = redis
        self.poll_seconds = poll_seconds
        self.push = push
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
                pending, oldest = (
                    await discovery.execute(
                        select(func.count(), func.min(OutboxEvent.occurred_at)).where(
                            OutboxEvent.published_at.is_(None)
                        )
                    )
                ).one()
                self.metrics.gauge("outbox_pending_events", float(pending))
                oldest_age = (datetime.now(UTC) - oldest).total_seconds() if oldest else 0.0
                self.metrics.gauge("outbox_oldest_pending_seconds", oldest_age)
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
            publishing = asyncio.create_task(
                self._publish_recipient(recipient_id, event_limit_per_recipient)
            )
            try:
                published_count += await asyncio.shield(publishing)
            except asyncio.CancelledError:
                with contextlib.suppress(Exception):
                    await finish_owned_task(publishing)
                raise
        return published_count

    async def _unlock(self, session: AsyncSession, recipient: UUID) -> None:
        try:
            await session.rollback()
            await session.execute(
                text("SELECT pg_advisory_unlock(hashtext(:recipient))"),
                {"recipient": str(recipient)},
            )
            await session.commit()
        except BaseException:
            # Never return a physical connection with an unreleased session lock.
            await session.invalidate()
            raise

    async def _publish_recipient(self, recipient: UUID, limit: int) -> int:
        # Keep a session-level ordering lock on one physical connection, compatible
        # with old publishers' transaction locks. Redis holds no SQL transaction or
        # outbox row locks. Its two-second deadline bounds pool occupancy.
        async with (
            self.database.engine.connect() as connection,
            self.database.sessions(bind=connection) as session,
        ):
            try:
                acquired = await session.scalar(
                    text("SELECT pg_try_advisory_lock(hashtext(:recipient))"),
                    {"recipient": str(recipient)},
                )
                await session.commit()
                if not acquired:
                    return 0
                async with session.begin():
                    events = list(
                        (
                            await session.scalars(
                                select(OutboxEvent)
                                .where(
                                    OutboxEvent.recipient_user_id == recipient,
                                    OutboxEvent.published_at.is_(None),
                                )
                                .order_by(OutboxEvent.sequence)
                                .limit(limit)
                                .with_for_update()
                            )
                        ).all()
                    )
                    for event in events:
                        if self.metrics:
                            self.metrics.increment("outbox_publish_attempts_total")
                            if event.publish_attempts:
                                self.metrics.increment("outbox_publish_retries_total")
                        event.publish_attempts = min(event.publish_attempts + 1, 32_767)
                if not events:
                    return 0
                try:
                    await asyncio.wait_for(
                        self.redis.publish_batch(
                            user_event_channel(recipient),
                            [outbox_event_envelope(event).model_dump_json() for event in events],
                        ),
                        timeout=2,
                    )
                except Exception:
                    self._publish_failed = True
                    self._retry_after[recipient] = time.monotonic() + min(
                        30.0,
                        max(0.25, self.poll_seconds) * 2 ** min(events[0].publish_attempts, 8),
                    )
                    logger.exception("outbox_event_publish_failed")
                    return 0
                if self.push is not None:
                    envelope_by_event = {event.id: outbox_event_envelope(event) for event in events}
                    for event in events:
                        try:
                            await self.push.deliver(session, recipient, envelope_by_event[event.id])
                        except Exception:
                            # Push is an enhancement over the durable realtime stream. A
                            # provider outage must never hold outbox rows hostage.
                            logger.exception(
                                "fcm_delivery_failed", extra={"recipient": str(recipient)}
                            )
                    # deliver() may have removed expired tokens. Finish that
                    # transaction before opening the outbox publication update.
                    await session.commit()
                published_at = datetime.now(UTC)
                async with session.begin():
                    await session.execute(
                        update(OutboxEvent)
                        .where(
                            OutboxEvent.id.in_([e.id for e in events]),
                            OutboxEvent.published_at.is_(None),
                        )
                        .values(published_at=published_at)
                    )
                if self.metrics:
                    self.metrics.increment("outbox_published_total", len(events))
                    self.metrics.increment(
                        "outbox_publish_lag_seconds_sum",
                        sum(
                            max(0.0, (published_at - e.occurred_at).total_seconds()) for e in events
                        ),
                    )
                return len(events)
            finally:
                unlocking = asyncio.create_task(self._unlock(session, recipient))
                try:
                    await asyncio.shield(unlocking)
                except asyncio.CancelledError:
                    with contextlib.suppress(Exception):
                        await finish_owned_task(unlocking)
                    raise
