from __future__ import annotations

from dataclasses import dataclass
from datetime import UTC, datetime, timedelta
from uuid import UUID

from sqlalchemy import delete, exists, func, or_, select
from sqlalchemy.ext.asyncio import AsyncSession
from sqlalchemy.orm import aliased

from orbitchat.config import Settings
from orbitchat.db.models import (
    MediaEviction,
    MediaParticipant,
    MediaParticipantState,
    MediaRoomGrant,
    MediaWebhookEvent,
    OutboxEvent,
)


@dataclass(frozen=True, slots=True)
class RetentionCleanupResult:
    outbox_events: int
    media_grants: int
    media_participants: int
    media_webhook_events: int
    media_evictions: int = 0


class RetentionService:
    def __init__(self, session: AsyncSession, settings: Settings) -> None:
        self.session = session
        self.settings = settings

    async def cleanup(self, *, limit: int = 1000) -> RetentionCleanupResult:
        if not 1 <= limit <= 10_000:
            raise ValueError("cleanup limit must be between 1 and 10000")
        now = datetime.now(UTC)
        outbox_cutoff = now - timedelta(days=self.settings.realtime_event_retention_days)
        media_cutoff = now - timedelta(days=self.settings.media_event_retention_days)

        participant_ids = list(
            (
                await self.session.scalars(
                    select(MediaParticipant.id)
                    .where(
                        MediaParticipant.state != MediaParticipantState.JOINED,
                        MediaParticipant.left_at.is_not(None),
                        MediaParticipant.left_at < media_cutoff,
                    )
                    .order_by(MediaParticipant.left_at, MediaParticipant.id)
                    .limit(limit)
                    .with_for_update(skip_locked=True)
                )
            ).all()
        )
        if participant_ids:
            await self.session.execute(
                delete(MediaParticipant).where(MediaParticipant.id.in_(participant_ids))
            )

        grant_ids = list(
            (
                await self.session.scalars(
                    select(MediaRoomGrant.id)
                    .where(MediaRoomGrant.expires_at < media_cutoff)
                    .order_by(MediaRoomGrant.expires_at, MediaRoomGrant.id)
                    .limit(limit)
                    .with_for_update(skip_locked=True)
                )
            ).all()
        )
        if grant_ids:
            await self.session.execute(
                delete(MediaRoomGrant).where(MediaRoomGrant.id.in_(grant_ids))
            )

        webhook_ids = list(
            (
                await self.session.scalars(
                    select(MediaWebhookEvent.id)
                    .where(
                        MediaWebhookEvent.received_at < media_cutoff,
                        MediaWebhookEvent.id.not_in(select(MediaParticipant.last_event_id)),
                    )
                    .order_by(MediaWebhookEvent.received_at, MediaWebhookEvent.id)
                    .limit(limit)
                    .with_for_update(skip_locked=True)
                )
            ).all()
        )
        if webhook_ids:
            await self.session.execute(
                delete(MediaWebhookEvent).where(MediaWebhookEvent.id.in_(webhook_ids))
            )

        previous = aliased(OutboxEvent)
        outbox_rows = list(
            (
                await self.session.scalars(
                    select(OutboxEvent)
                    .where(
                        OutboxEvent.published_at.is_not(None),
                        OutboxEvent.published_at < outbox_cutoff,
                        ~exists().where(
                            previous.recipient_user_id == OutboxEvent.recipient_user_id,
                            previous.sequence < OutboxEvent.sequence,
                            or_(
                                previous.published_at.is_(None),
                                previous.published_at >= outbox_cutoff,
                            ),
                        ),
                    )
                    .order_by(OutboxEvent.recipient_user_id, OutboxEvent.sequence)
                    .limit(limit)
                    .with_for_update(skip_locked=True)
                )
            ).all()
        )
        minimums = (
            {
                recipient: minimum
                for recipient, minimum in (
                    await self.session.execute(
                        select(OutboxEvent.recipient_user_id, func.min(OutboxEvent.sequence))
                        .where(
                            OutboxEvent.recipient_user_id.in_(
                                {row.recipient_user_id for row in outbox_rows}
                            )
                        )
                        .group_by(OutboxEvent.recipient_user_id)
                    )
                ).all()
            }
            if outbox_rows
            else {}
        )
        outbox_ids: list[UUID] = []
        for row in outbox_rows:
            # SKIP LOCKED must never skip a retained prefix and delete behind it.
            expected = minimums.get(row.recipient_user_id)
            if row.sequence == expected:
                outbox_ids.append(row.id)
                minimums[row.recipient_user_id] = row.sequence + 1
        if outbox_ids:
            await self.session.execute(delete(OutboxEvent).where(OutboxEvent.id.in_(outbox_ids)))

        eviction_ids = list(
            (
                await self.session.scalars(
                    select(MediaEviction.id)
                    .where(
                        MediaEviction.completed_at.is_not(None),
                        MediaEviction.completed_at < media_cutoff,
                    )
                    .order_by(MediaEviction.completed_at, MediaEviction.id)
                    .limit(limit)
                    .with_for_update(skip_locked=True)
                )
            ).all()
        )
        if eviction_ids:
            await self.session.execute(
                delete(MediaEviction).where(MediaEviction.id.in_(eviction_ids))
            )

        await self.session.commit()
        return RetentionCleanupResult(
            outbox_events=len(outbox_ids),
            media_grants=len(grant_ids),
            media_participants=len(participant_ids),
            media_webhook_events=len(webhook_ids),
            media_evictions=len(eviction_ids),
        )
