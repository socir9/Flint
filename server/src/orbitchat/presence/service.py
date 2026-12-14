from __future__ import annotations

import json
from datetime import UTC, datetime, timedelta
from uuid import UUID

from sqlalchemy import or_, select
from sqlalchemy.ext.asyncio import AsyncSession

from orbitchat.adapters.redis import RedisAdapter
from orbitchat.auth.service import AuthContext
from orbitchat.config import Settings
from orbitchat.db.models import (
    Friendship,
    MembershipState,
    PresencePreference,
    ServerMember,
    UserBlock,
    UserProfile,
)
from orbitchat.realtime.ephemeral import publish_ephemeral_event
from orbitchat.realtime.schemas import PresenceStatus


def presence_session_key(user_id: UUID, session_id: UUID, connection_id: UUID | None = None) -> str:
    base = f"orbitchat:presence:{user_id}:{session_id}"
    return f"{base}:{connection_id}" if connection_id else base


def presence_registry_key(user_id: UUID) -> str:
    return f"orbitchat:presence-index:{user_id}"


class PresenceService:
    def __init__(
        self,
        session: AsyncSession,
        redis: RedisAdapter,
        settings: Settings,
        *,
        connection_id: UUID | None = None,
    ) -> None:
        self.session = session
        self.redis = redis
        self.settings = settings
        self.connection_id = connection_id

    async def set(self, context: AuthContext, status: PresenceStatus) -> PresenceStatus:
        now = datetime.now(UTC)
        await self.redis.set_presence(
            presence_session_key(context.user.id, context.session.id, self.connection_id),
            json.dumps({"status": status.value, "updated_at": now.isoformat()}),
            self.settings.presence_ttl_seconds,
            registry_key=presence_registry_key(context.user.id),
        )
        aggregate = await self.aggregate(context.user.id)
        await self._publish(context.user.id, aggregate, now)
        return aggregate

    async def heartbeat(self, context: AuthContext) -> PresenceStatus:
        key = presence_session_key(context.user.id, context.session.id, self.connection_id)
        existing = await self.redis.get(key)
        if existing is not None:
            try:
                status = PresenceStatus(str(json.loads(existing)["status"]))
            except (KeyError, TypeError, ValueError, json.JSONDecodeError):
                return await self.set(context, PresenceStatus.ONLINE)
            await self.redis.set_presence(
                key,
                json.dumps({"status": status.value, "updated_at": datetime.now(UTC).isoformat()}),
                self.settings.presence_ttl_seconds,
                registry_key=presence_registry_key(context.user.id),
            )
            aggregate = await self.aggregate(context.user.id)
            now = datetime.now(UTC)
            last = await self.redis.get(f"orbitchat:presence-broadcast:{context.user.id}")
            renew = True
            if last is not None:
                try:
                    previous = json.loads(last)
                    emitted_at = datetime.fromisoformat(previous["emitted_at"])
                    renew = (
                        previous["status"] != aggregate.value
                        or (now - emitted_at).total_seconds()
                        >= self.settings.presence_ttl_seconds / 2
                    )
                except (KeyError, TypeError, ValueError, json.JSONDecodeError):
                    pass
            # Refresh device TTL on every heartbeat. Renew the wire expires_at
            # before it expires, or publish immediately on an aggregate change.
            if renew:
                await self._publish(context.user.id, aggregate, now)
            return aggregate
        return await self.set(context, PresenceStatus.ONLINE)

    async def disconnect(self, context: AuthContext) -> PresenceStatus:
        await self.redis.delete(
            presence_session_key(context.user.id, context.session.id, self.connection_id),
            registry_key=presence_registry_key(context.user.id),
        )
        now = datetime.now(UTC)
        aggregate = await self.aggregate(context.user.id)
        await self._publish(context.user.id, aggregate, now)
        return aggregate

    async def aggregate(self, user_id: UUID) -> PresenceStatus:
        payloads = await self.redis.presence_values(presence_registry_key(user_id))
        statuses: set[PresenceStatus] = set()
        for payload in payloads:
            try:
                statuses.add(PresenceStatus(str(json.loads(payload)["status"])))
            except (KeyError, TypeError, ValueError, json.JSONDecodeError):
                continue
        for candidate in (
            PresenceStatus.ONLINE,
            PresenceStatus.DO_NOT_DISTURB,
            PresenceStatus.IDLE,
            PresenceStatus.INVISIBLE,
        ):
            if candidate in statuses:
                return candidate
        return PresenceStatus.OFFLINE

    async def recipients(self, user_id: UUID) -> tuple[set[UUID], PresencePreference]:
        profile = await self.session.get(UserProfile, user_id)
        preference = (
            profile.presence_preference if profile is not None else PresencePreference.HIDDEN
        )
        recipients = {user_id}
        friendships = list(
            (
                await self.session.scalars(
                    select(Friendship).where(
                        or_(
                            Friendship.user_low_id == user_id,
                            Friendship.user_high_id == user_id,
                        )
                    )
                )
            ).all()
        )
        if preference is not PresencePreference.HIDDEN:
            recipients.update(
                friendship.user_high_id
                if friendship.user_low_id == user_id
                else friendship.user_low_id
                for friendship in friendships
            )
        if preference is PresencePreference.EVERYONE:
            server_ids = list(
                (
                    await self.session.scalars(
                        select(ServerMember.server_id).where(
                            ServerMember.user_id == user_id,
                            ServerMember.state == MembershipState.ACTIVE,
                        )
                    )
                ).all()
            )
            if server_ids:
                recipients.update(
                    (
                        await self.session.scalars(
                            select(ServerMember.user_id).where(
                                ServerMember.server_id.in_(server_ids),
                                ServerMember.state == MembershipState.ACTIVE,
                            )
                        )
                    ).all()
                )
        blocks = list(
            (
                await self.session.execute(
                    select(UserBlock.blocker_id, UserBlock.blocked_id).where(
                        or_(UserBlock.blocker_id == user_id, UserBlock.blocked_id == user_id)
                    )
                )
            ).all()
        )
        blocked_users = {
            blocked_id if blocker_id == user_id else blocker_id for blocker_id, blocked_id in blocks
        }
        recipients.difference_update(blocked_users)
        recipients.add(user_id)
        return recipients, preference

    async def _publish(
        self, user_id: UUID, aggregate: PresenceStatus, occurred_at: datetime
    ) -> None:
        recipients, preference = await self.recipients(user_id)
        external_status = aggregate
        if preference is PresencePreference.HIDDEN or aggregate is PresenceStatus.INVISIBLE:
            external_status = PresenceStatus.OFFLINE
        for recipient_id in recipients:
            visible_status = aggregate if recipient_id == user_id else external_status
            expires_at = (
                occurred_at + timedelta(seconds=self.settings.presence_ttl_seconds)
                if visible_status is not PresenceStatus.OFFLINE
                else None
            )
            await publish_ephemeral_event(
                self.redis,
                recipient_user_ids={recipient_id},
                event_type="presence.changed",
                occurred_at=occurred_at,
                data={
                    "user_id": str(user_id),
                    "status": visible_status.value,
                    "expires_at": expires_at.isoformat() if expires_at is not None else None,
                },
            )
        await self.redis.set_presence(
            f"orbitchat:presence-broadcast:{user_id}",
            json.dumps({"status": aggregate.value, "emitted_at": occurred_at.isoformat()}),
            self.settings.presence_ttl_seconds,
        )
