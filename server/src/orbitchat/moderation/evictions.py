from __future__ import annotations

import asyncio
import contextlib
import logging
from collections.abc import Sequence
from datetime import UTC, datetime, timedelta
from uuid import UUID

from sqlalchemy import select, text, union
from sqlalchemy.dialects.postgresql import insert
from sqlalchemy.ext.asyncio import AsyncSession

from orbitchat.adapters.livekit import LiveKitAdapter
from orbitchat.core.ids import uuid7
from orbitchat.db.models import (
    MediaEviction,
    MediaParticipant,
    MediaParticipantState,
    MediaResourceType,
    MediaRoomGrant,
)
from orbitchat.db.session import Database

logger = logging.getLogger(__name__)
# Voice participants may stay connected after their short-lived join grant expires.
VOICE_EVICTION_LOOKBACK = timedelta(hours=12)
EVICTION_WARNING_ATTEMPTS = 20
MAX_EVICTION_BACKOFF_SECONDS = 300
MAX_RECORDED_ATTEMPTS = 32_767


async def schedule_participant_eviction(
    session: AsyncSession,
    *,
    user_id: UUID,
    room_name: str,
    participant_identity: str,
    now: datetime,
) -> UUID | None:
    """Record, in the caller's transaction, that a participant must leave a room."""
    return await session.scalar(
        insert(MediaEviction)
        .values(
            id=uuid7(),
            user_id=user_id,
            room_name=room_name,
            participant_identity=participant_identity,
            created_at=now,
            next_attempt_at=now,
            attempts=0,
        )
        .on_conflict_do_nothing(
            index_elements=[MediaEviction.room_name, MediaEviction.participant_identity],
            index_where=text("completed_at IS NULL"),
        )
        .returning(MediaEviction.id)
    )


async def schedule_server_voice_evictions(
    session: AsyncSession, *, server_id: UUID, user_id: UUID, now: datetime
) -> list[UUID]:
    """Queue every recent voice connection of a user in one server for removal."""
    prefix = f"oc_v1_vc_{server_id.hex}_"
    since = now - VOICE_EVICTION_LOOKBACK
    targets = (
        await session.execute(
            union(
                select(MediaParticipant.room_name, MediaParticipant.participant_identity).where(
                    MediaParticipant.user_id == user_id,
                    MediaParticipant.state == MediaParticipantState.JOINED,
                    MediaParticipant.resource_type == MediaResourceType.VOICE_CHANNEL,
                    MediaParticipant.room_name.startswith(prefix, autoescape=True),
                ),
                select(MediaRoomGrant.room_name, MediaRoomGrant.participant_identity).where(
                    MediaRoomGrant.user_id == user_id,
                    MediaRoomGrant.resource_type == MediaResourceType.VOICE_CHANNEL,
                    MediaRoomGrant.room_name.startswith(prefix, autoescape=True),
                    MediaRoomGrant.issued_at >= since,
                ),
            )
        )
    ).all()
    scheduled: list[UUID] = []
    for room_name, identity in targets:
        eviction_id = await schedule_participant_eviction(
            session, user_id=user_id, room_name=room_name, participant_identity=identity, now=now
        )
        if eviction_id is not None:
            scheduled.append(eviction_id)
    return scheduled


def _backoff(attempts: int) -> timedelta:
    return timedelta(seconds=min(5 * 2 ** (min(attempts, 16) - 1), MAX_EVICTION_BACKOFF_SECONDS))


async def attempt_evictions(
    session: AsyncSession,
    livekit: LiveKitAdapter,
    *,
    ids: Sequence[UUID] | None = None,
    limit: int = 50,
) -> int:
    """Try due evictions once; failures stay pending with capped backoff until LiveKit confirms."""
    now = datetime.now(UTC)
    statement = select(MediaEviction).where(
        MediaEviction.completed_at.is_(None), MediaEviction.next_attempt_at <= now
    )
    if ids is not None:
        statement = statement.where(MediaEviction.id.in_(ids))
    evictions = list(
        (
            await session.scalars(
                statement.order_by(MediaEviction.next_attempt_at, MediaEviction.id)
                .limit(limit)
                .with_for_update(skip_locked=True)
            )
        ).all()
    )
    removed = 0
    for eviction in evictions:
        eviction.attempts = min(eviction.attempts + 1, MAX_RECORDED_ATTEMPTS)
        try:
            await livekit.remove_participant(
                room_name=eviction.room_name, participant_identity=eviction.participant_identity
            )
        except Exception:  # LiveKit may be unavailable; the row is never dropped unconfirmed.
            eviction.next_attempt_at = now + _backoff(eviction.attempts)
            if eviction.attempts >= EVICTION_WARNING_ATTEMPTS:
                logger.warning("voice_eviction_still_pending eviction_id=%s", eviction.id)
            else:
                logger.info("voice_eviction_retry_scheduled eviction_id=%s", eviction.id)
            continue
        eviction.completed_at = now
        removed += 1
    await session.commit()
    return removed


async def attempt_after_commit(
    session: AsyncSession, livekit: LiveKitAdapter | None, ids: Sequence[UUID]
) -> None:
    """Best-effort immediate attempt; the background worker retries anything left pending."""
    if livekit is None or not ids:
        return
    try:
        await attempt_evictions(session, livekit, ids=ids)
    except Exception:
        await session.rollback()
        logger.exception("voice_eviction_immediate_attempt_failed")


class VoiceEvictionWorker:
    def __init__(self, database: Database, livekit: LiveKitAdapter, *, poll_seconds: float) -> None:
        self.database = database
        self.livekit = livekit
        self.poll_seconds = poll_seconds
        self._stop = asyncio.Event()
        self._task: asyncio.Task[None] | None = None

    async def start(self) -> None:
        if self._task is None:
            self._stop.clear()
            self._task = asyncio.create_task(self._run(), name="orbitchat-voice-evictions")

    async def close(self) -> None:
        self._stop.set()
        task = self._task
        if task is not None:
            await task
            self._task = None

    async def run_once(self) -> int:
        async with self.database.sessions() as session:
            return await attempt_evictions(session, self.livekit)

    async def _run(self) -> None:
        while not self._stop.is_set():
            try:
                await self.run_once()
            except Exception:
                logger.exception("voice_eviction_iteration_failed")
            with contextlib.suppress(TimeoutError):
                await asyncio.wait_for(self._stop.wait(), timeout=self.poll_seconds)
