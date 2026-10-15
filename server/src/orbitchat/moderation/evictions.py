from __future__ import annotations

import asyncio
import contextlib
import logging
from collections.abc import Sequence
from datetime import UTC, datetime, timedelta
from uuid import UUID

from sqlalchemy import select, text, union, update
from sqlalchemy.dialects.postgresql import insert
from sqlalchemy.ext.asyncio import AsyncSession

from orbitchat.adapters.livekit import LiveKitAdapter, LiveParticipant
from orbitchat.core.errors import ApiError
from orbitchat.core.ids import uuid7
from orbitchat.db.models import (
    AccountState,
    Channel,
    ChannelType,
    DeviceSession,
    DirectCall,
    DirectConversationParticipant,
    MediaEviction,
    MediaParticipant,
    MediaParticipantState,
    MediaResourceType,
    MediaRoomGrant,
    Permission,
    User,
    UserBlock,
)
from orbitchat.db.session import Database
from orbitchat.media.rooms import parse_media_room, parse_participant_identity
from orbitchat.permissions.service import evaluate_permissions

logger = logging.getLogger(__name__)
VOICE_ROOM_PREFIX = "oc_v1_vc_"
EVICTION_WARNING_ATTEMPTS = 20
MAX_EVICTION_BACKOFF_SECONDS = 300
MAX_RECORDED_ATTEMPTS = 32_767


async def schedule_user_media_evictions(
    session: AsyncSession,
    *,
    user_id: UUID,
    now: datetime,
    session_id: UUID | None = None,
    exclude_session_id: UUID | None = None,
) -> list[UUID]:
    """Persist revocation for all retained rooms, including expired join tokens."""
    conditions = [MediaRoomGrant.user_id == user_id]
    participant_conditions = [
        MediaParticipant.user_id == user_id,
        MediaParticipant.state == MediaParticipantState.JOINED,
    ]
    if session_id is not None:
        conditions.append(MediaRoomGrant.session_id == session_id)
        participant_conditions.append(MediaParticipant.session_id == session_id)
    if exclude_session_id is not None:
        conditions.append(MediaRoomGrant.session_id != exclude_session_id)
        participant_conditions.append(MediaParticipant.session_id != exclude_session_id)
    targets = (
        await session.execute(
            union(
                select(MediaRoomGrant.room_name, MediaRoomGrant.participant_identity).where(
                    *conditions
                ),
                select(MediaParticipant.room_name, MediaParticipant.participant_identity).where(
                    *participant_conditions
                ),
            )
        )
    ).all()
    scheduled: list[UUID] = []
    for room_name, identity in targets:
        eviction = await schedule_participant_eviction(
            session,
            user_id=user_id,
            room_name=room_name,
            participant_identity=identity,
            now=now,
        )
        if eviction is not None:
            scheduled.append(eviction)
    return scheduled


async def schedule_direct_media_evictions(
    session: AsyncSession,
    *,
    conversation_id: UUID,
    now: datetime,
) -> None:
    targets = (
        await session.execute(
            union(
                select(
                    MediaRoomGrant.user_id,
                    MediaRoomGrant.room_name,
                    MediaRoomGrant.participant_identity,
                ).where(
                    MediaRoomGrant.resource_type == MediaResourceType.DIRECT_CALL,
                    MediaRoomGrant.resource_id == conversation_id,
                ),
                select(
                    MediaParticipant.user_id,
                    MediaParticipant.room_name,
                    MediaParticipant.participant_identity,
                ).where(
                    MediaParticipant.resource_type == MediaResourceType.DIRECT_CALL,
                    MediaParticipant.resource_id == conversation_id,
                    MediaParticipant.state == MediaParticipantState.JOINED,
                ),
            )
        )
    ).all()
    for user_id, room_name, identity in targets:
        await schedule_participant_eviction(
            session,
            user_id=user_id,
            room_name=room_name,
            participant_identity=identity,
            now=now,
        )


async def media_participant_allowed(
    session: AsyncSession,
    room_name: str,
    identity: str,
    sources: frozenset[str] | None,
) -> bool:
    room = parse_media_room(room_name)
    participant = parse_participant_identity(identity)
    now = datetime.now(UTC)
    user = await session.get(User, participant.user_id)
    device = await session.get(DeviceSession, participant.session_id)
    if (
        user is None
        or user.state is not AccountState.ACTIVE
        or device is None
        or device.user_id != user.id
        or device.revoked_at is not None
        or device.expires_at <= now
    ):
        return False
    if room.resource_type is MediaResourceType.VOICE_CHANNEL and room.server_id is not None:
        if not await voice_access_allowed(
            session, server_id=room.server_id, channel_id=room.resource_id, user_id=user.id
        ):
            return False
        channel = await session.get(Channel, room.resource_id)
        assert channel is not None
        permissions = await evaluate_permissions(
            session, server_id=room.server_id, user_id=user.id, channel=channel
        )
        allowed: set[str] = set()
        if permissions.has(Permission.SPEAK):
            allowed.add("microphone")
            if channel.media_settings.get("video_enabled", True):
                allowed.add("camera")
        if permissions.has(Permission.STREAM) and channel.media_settings.get(
            "screen_share_enabled", True
        ):
            allowed.update({"screen_share", "screen_share_audio"})
        if sources is None:
            grant = await session.scalar(
                select(MediaRoomGrant)
                .where(
                    MediaRoomGrant.room_name == room_name,
                    MediaRoomGrant.participant_identity == identity,
                )
                .order_by(MediaRoomGrant.issued_at.desc())
                .limit(1)
            )
            sources = frozenset(grant.publish_sources) if grant is not None else frozenset()
        return sources <= allowed
    participants = set(
        await session.scalars(
            select(DirectConversationParticipant.user_id).where(
                DirectConversationParticipant.conversation_id == room.resource_id
            )
        )
    )
    if user.id not in participants:
        return False
    if (
        await session.scalar(
            select(UserBlock.blocker_id).where(
                UserBlock.blocker_id.in_(participants), UserBlock.blocked_id.in_(participants)
            )
        )
        is not None
    ):
        return False
    call = await session.get(DirectCall, room.resource_id)
    if call is None:
        return room.call_id is None  # Existing legacy direct-call protocol.
    return (
        call.state == "accepted"
        and call.expires_at > now
        and room.call_id == call.call_id
    )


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
    """Queue every retained voice grant or joined participant of a user in one server.

    Grants are not filtered by age: an established LiveKit connection outlives its token,
    so every grant kept by maintenance retention remains an eviction candidate.
    """
    prefix = f"{VOICE_ROOM_PREFIX}{server_id.hex}_"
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


async def voice_access_allowed(
    session: AsyncSession, *, server_id: UUID, channel_id: UUID, user_id: UUID
) -> bool:
    """Whether the user may currently be connected to the voice channel."""
    channel = await session.get(Channel, channel_id)
    if channel is None or channel.server_id != server_id or channel.type is not ChannelType.VOICE:
        return False
    try:
        permissions = await evaluate_permissions(
            session, server_id=server_id, user_id=user_id, channel=channel
        )
    except ApiError:
        return False
    # A timeout reduces permissions to VIEW_CHANNEL, so it also fails the CONNECT check.
    return permissions.has(Permission.VIEW_CHANNEL) and permissions.has(Permission.CONNECT)


async def reconcile_voice_participants(session: AsyncSession, livekit: LiveKitAdapter) -> int:
    """Queue every participant LiveKit reports in a voice room who lost voice access.

    This is authoritative: it does not depend on webhooks, grants or retention, so a kicked,
    banned or timed-out user is found even when no local record of the connection is left.
    """
    now = datetime.now(UTC)
    queued = 0
    orphans: list[tuple[str, str]] = []
    for item in await livekit.list_room_participants(room_prefix="oc_v1_"):
        if isinstance(item, LiveParticipant):
            room_name, identity, sources = item
        else:
            room_name, identity = item
            sources = None
        try:
            parse_media_room(room_name)
            user_id = parse_participant_identity(identity).user_id
            allowed = await media_participant_allowed(session, room_name, identity, sources)
        except ValueError:
            continue  # Not an OrbitChat-issued room or identity.
        if allowed:
            continue
        if await session.get(User, user_id) is None:
            # A deleted account cannot own a queued row; the next reconciliation retries it.
            orphans.append((room_name, identity))
            continue
        eviction_id = await schedule_participant_eviction(
            session, user_id=user_id, room_name=room_name, participant_identity=identity, now=now
        )
        queued += eviction_id is not None
    await session.commit()
    for room_name, identity in orphans:
        try:
            await livekit.remove_participant(room_name=room_name, participant_identity=identity)
        except Exception:
            logger.warning("voice_reconciliation_orphan_removal_failed room=%s", room_name)
    if queued or orphans:
        logger.info("voice_reconciliation count=%d orphans=%d", queued, len(orphans))
    return queued + len(orphans)


async def attempt_evictions(
    session: AsyncSession,
    livekit: LiveKitAdapter,
    *,
    ids: Sequence[UUID] | None = None,
    limit: int = 50,
) -> int:
    """Claim briefly, remove without SQL locks, then finalize only the same claim."""
    removed = 0
    for _ in range(limit):
        now = datetime.now(UTC)
        statement = select(MediaEviction).where(
            MediaEviction.completed_at.is_(None), MediaEviction.next_attempt_at <= now
        )
        if ids is not None:
            statement = statement.where(MediaEviction.id.in_(ids))
        eviction = await session.scalar(
            statement.order_by(MediaEviction.next_attempt_at, MediaEviction.id)
            .limit(1)
            .with_for_update(skip_locked=True)
            .execution_options(populate_existing=True)
        )
        if eviction is None:
            await session.commit()
            break
        eviction.attempts = min(eviction.attempts + 1, MAX_RECORDED_ATTEMPTS)
        # Existing due-time acts as a short claim lease. Its exact value fences
        # completion even when the attempts counter is saturated.
        deadline = now + timedelta(seconds=30)
        eviction.next_attempt_at = deadline
        eviction_id, room, identity, attempts = (
            eviction.id,
            eviction.room_name,
            eviction.participant_identity,
            eviction.attempts,
        )
        await session.commit()
        succeeded = False
        try:
            async with asyncio.timeout(10):
                await livekit.remove_participant(room_name=room, participant_identity=identity)
            succeeded = True
        except Exception:
            if attempts >= EVICTION_WARNING_ATTEMPTS:
                logger.warning("voice_eviction_still_pending eviction_id=%s", eviction_id)
            else:
                logger.info("voice_eviction_retry_scheduled eviction_id=%s", eviction_id)
        finished = datetime.now(UTC)
        values = (
            {"completed_at": finished}
            if succeeded
            else {"next_attempt_at": finished + _backoff(attempts)}
        )
        finalized = await session.scalar(
            update(MediaEviction)
            .where(
                MediaEviction.id == eviction_id,
                MediaEviction.completed_at.is_(None),
                MediaEviction.next_attempt_at == deadline,
                MediaEviction.attempts == attempts,
            )
            .values(**values)
            .returning(MediaEviction.id)
        )
        await session.commit()
        removed += succeeded and finalized is not None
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
    def __init__(
        self,
        database: Database,
        livekit: LiveKitAdapter,
        *,
        poll_seconds: float,
        reconcile_seconds: float | None = None,
    ) -> None:
        self.database = database
        self.livekit = livekit
        self.poll_seconds = poll_seconds
        self.reconcile_seconds = reconcile_seconds
        self._next_reconcile = 0.0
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

    async def reconcile_once(self) -> int:
        async with self.database.sessions() as session:
            return await reconcile_voice_participants(session, self.livekit)

    async def _run(self) -> None:
        loop = asyncio.get_running_loop()
        while not self._stop.is_set():
            if self.reconcile_seconds is not None and loop.time() >= self._next_reconcile:
                self._next_reconcile = loop.time() + self.reconcile_seconds
                try:
                    await self.reconcile_once()
                except Exception:
                    logger.exception("voice_reconciliation_failed")
            try:
                await self.run_once()
            except Exception:
                logger.exception("voice_eviction_iteration_failed")
            with contextlib.suppress(TimeoutError):
                await asyncio.wait_for(self._stop.wait(), timeout=self.poll_seconds)
