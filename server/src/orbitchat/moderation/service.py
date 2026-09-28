from __future__ import annotations

import logging
from datetime import UTC, datetime, timedelta
from uuid import UUID

from sqlalchemy import delete, select, text, union
from sqlalchemy.dialects.postgresql import insert
from sqlalchemy.ext.asyncio import AsyncSession

from orbitchat.adapters.livekit import LiveKitAdapter
from orbitchat.audit.service import add_audit_event
from orbitchat.auth.service import AuthContext
from orbitchat.communities.common import (
    active_member_user_ids,
    highest_role_position,
    member_response,
)
from orbitchat.communities.schemas import ServerMemberResponse
from orbitchat.core.errors import ApiError
from orbitchat.db.models import (
    MediaParticipant,
    MediaParticipantState,
    MediaResourceType,
    MediaRoomGrant,
    MembershipState,
    Permission,
    ServerBan,
    ServerMember,
    ServerMemberRole,
)
from orbitchat.moderation.schemas import ModerationAction
from orbitchat.permissions.service import PermissionContext, require_permission
from orbitchat.realtime.outbox import enqueue_events

logger = logging.getLogger(__name__)
# Voice participants may stay connected after their short-lived join grant expires.
VOICE_EVICTION_LOOKBACK = timedelta(hours=12)


async def lock_target_member(
    session: AsyncSession, server_id: UUID, member_id: UUID
) -> ServerMember:
    member = await session.scalar(
        select(ServerMember)
        .where(ServerMember.id == member_id, ServerMember.server_id == server_id)
        .with_for_update()
    )
    if member is None:
        raise ApiError(404, "member_not_found", "Member not found")
    return member


async def ensure_moderatable(
    session: AsyncSession, actor: PermissionContext, target: ServerMember
) -> None:
    """Single policy for self, owner and role-hierarchy protection of a moderation target."""
    if target.user_id == actor.member.user_id:
        raise ApiError(422, "invalid_moderation_target", "You cannot moderate yourself")
    if target.user_id == actor.server.owner_id:
        raise ApiError(403, "owner_protected", "The server owner cannot be moderated")
    if actor.server.owner_id != actor.member.user_id:
        target_position = await highest_role_position(session, target.id)
        if actor.highest_role_position <= target_position:
            raise ApiError(403, "role_hierarchy_denied", "Role hierarchy denies this action")


async def authorize_member_action(
    session: AsyncSession,
    *,
    actor_user_id: UUID,
    server_id: UUID,
    member_id: UUID,
    permission: Permission,
) -> tuple[PermissionContext, ServerMember]:
    # Permission is checked before the target lookup so non-moderators learn nothing about IDs.
    actor = await require_permission(
        session, server_id=server_id, user_id=actor_user_id, permission=permission
    )
    target = await lock_target_member(session, server_id, member_id)
    await ensure_moderatable(session, actor, target)
    return actor, target


async def revoke_membership(
    session: AsyncSession, target: ServerMember, state: MembershipState
) -> None:
    target.state = state
    await session.execute(delete(ServerMemberRole).where(ServerMemberRole.member_id == target.id))


async def active_ban(session: AsyncSession, server_id: UUID, user_id: UUID) -> ServerBan | None:
    return await session.scalar(
        select(ServerBan).where(
            ServerBan.server_id == server_id,
            ServerBan.user_id == user_id,
            ServerBan.revoked_at.is_(None),
        )
    )


async def record_ban(
    session: AsyncSession,
    *,
    target: ServerMember,
    moderator_id: UUID,
    reason: str | None,
    now: datetime,
) -> UUID:
    ban_id = await session.scalar(
        insert(ServerBan)
        .values(
            server_id=target.server_id,
            user_id=target.user_id,
            moderator_id=moderator_id,
            reason=reason,
            created_at=now,
        )
        .on_conflict_do_nothing(
            index_elements=[ServerBan.server_id, ServerBan.user_id],
            index_where=text("revoked_at IS NULL"),
        )
        .returning(ServerBan.id)
    )
    if ban_id is None:
        raise ApiError(409, "member_already_banned", "This member is already banned")
    return ban_id


async def revoke_ban(
    session: AsyncSession, *, server_id: UUID, user_id: UUID, revoked_by_id: UUID, now: datetime
) -> bool:
    ban = await session.scalar(
        select(ServerBan)
        .where(
            ServerBan.server_id == server_id,
            ServerBan.user_id == user_id,
            ServerBan.revoked_at.is_(None),
        )
        .with_for_update()
    )
    if ban is None:
        return False
    ban.revoked_at = now
    ban.revoked_by_id = revoked_by_id
    return True


async def evict_from_server_voice(
    session: AsyncSession, livekit: LiveKitAdapter | None, *, server_id: UUID, user_id: UUID
) -> int:
    """Best-effort, post-commit removal of a user's live voice connections in one server."""
    if livekit is None:
        return 0
    prefix = f"oc_v1_vc_{server_id.hex}_"
    since = datetime.now(UTC) - VOICE_EVICTION_LOOKBACK
    rows = (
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
    removed = 0
    for room_name, identity in rows:
        try:
            await livekit.remove_participant(room_name=room_name, participant_identity=identity)
            removed += 1
        except Exception:  # The participant may already have disconnected.
            logger.info("voice_eviction_skipped room=%s", room_name)
    return removed


class ModerationService:
    def __init__(self, session: AsyncSession, livekit: LiveKitAdapter | None = None) -> None:
        self.session = session
        self.livekit = livekit

    async def _announce_removal(
        self,
        *,
        target: ServerMember,
        recipients: set[UUID],
        action: str,
        now: datetime,
    ) -> None:
        await enqueue_events(
            self.session,
            recipient_user_ids=recipients | {target.user_id},
            event_type="member.left",
            occurred_at=now,
            data={
                "server_id": str(target.server_id),
                "member_id": str(target.id),
                "user_id": str(target.user_id),
                "action": action,
            },
        )

    def _audit(
        self,
        context: AuthContext,
        *,
        action: ModerationAction,
        target: ServerMember,
        request_id: str,
        now: datetime,
        reason: str | None,
        extra: dict[str, str] | None = None,
    ) -> None:
        metadata: dict[str, str] = {
            "server_id": str(target.server_id),
            "target_user_id": str(target.user_id),
            **(extra or {}),
        }
        if reason is not None:
            metadata["reason"] = reason
        add_audit_event(
            self.session,
            action=action.value,
            request_id=request_id,
            occurred_at=now,
            actor_id=context.user.id,
            session_id=context.session.id,
            target_type="server_member",
            target_id=target.id,
            metadata_safe=metadata,
        )

    async def kick(
        self,
        context: AuthContext,
        server_id: UUID,
        member_id: UUID,
        reason: str | None,
        request_id: str,
    ) -> None:
        _, target = await authorize_member_action(
            self.session,
            actor_user_id=context.user.id,
            server_id=server_id,
            member_id=member_id,
            permission=Permission.KICK_MEMBERS,
        )
        if target.state is not MembershipState.ACTIVE:
            raise ApiError(404, "member_not_found", "Member not found")
        now = datetime.now(UTC)
        recipients = await active_member_user_ids(self.session, server_id)
        await revoke_membership(self.session, target, MembershipState.LEFT)
        await self._announce_removal(target=target, recipients=recipients, action="kick", now=now)
        self._audit(
            context,
            action=ModerationAction.KICK,
            target=target,
            request_id=request_id,
            now=now,
            reason=reason,
        )
        await self.session.commit()
        await evict_from_server_voice(
            self.session, self.livekit, server_id=server_id, user_id=target.user_id
        )

    async def ban(
        self,
        context: AuthContext,
        server_id: UUID,
        member_id: UUID,
        reason: str | None,
        request_id: str,
    ) -> None:
        _, target = await authorize_member_action(
            self.session,
            actor_user_id=context.user.id,
            server_id=server_id,
            member_id=member_id,
            permission=Permission.BAN_MEMBERS,
        )
        now = datetime.now(UTC)
        was_active = target.state is MembershipState.ACTIVE
        recipients = await active_member_user_ids(self.session, server_id)
        ban_id = await record_ban(
            self.session, target=target, moderator_id=context.user.id, reason=reason, now=now
        )
        await revoke_membership(self.session, target, MembershipState.BANNED)
        if was_active:
            await self._announce_removal(
                target=target, recipients=recipients, action="ban", now=now
            )
        self._audit(
            context,
            action=ModerationAction.BAN,
            target=target,
            request_id=request_id,
            now=now,
            reason=reason,
            extra={"ban_id": str(ban_id)},
        )
        await self.session.commit()
        await evict_from_server_voice(
            self.session, self.livekit, server_id=server_id, user_id=target.user_id
        )

    async def set_timeout(
        self,
        context: AuthContext,
        server_id: UUID,
        member_id: UUID,
        duration_seconds: int,
        reason: str | None,
        request_id: str,
    ) -> ServerMemberResponse:
        _, target = await authorize_member_action(
            self.session,
            actor_user_id=context.user.id,
            server_id=server_id,
            member_id=member_id,
            permission=Permission.MODERATE_MEMBERS,
        )
        if target.state is not MembershipState.ACTIVE:
            raise ApiError(404, "member_not_found", "Member not found")
        now = datetime.now(UTC)
        timeout_until = now + timedelta(seconds=duration_seconds)
        target.timeout_until = timeout_until
        await self._announce_timeout(target, now)
        self._audit(
            context,
            action=ModerationAction.TIMEOUT,
            target=target,
            request_id=request_id,
            now=now,
            reason=reason,
            extra={
                "timeout_until": timeout_until.isoformat(),
                "duration_seconds": str(duration_seconds),
            },
        )
        await self.session.commit()
        await evict_from_server_voice(
            self.session, self.livekit, server_id=server_id, user_id=target.user_id
        )
        return await member_response(self.session, target)

    async def remove_timeout(
        self,
        context: AuthContext,
        server_id: UUID,
        member_id: UUID,
        request_id: str,
    ) -> ServerMemberResponse:
        _, target = await authorize_member_action(
            self.session,
            actor_user_id=context.user.id,
            server_id=server_id,
            member_id=member_id,
            permission=Permission.MODERATE_MEMBERS,
        )
        now = datetime.now(UTC)
        if target.timeout_until is None:
            await self.session.commit()
            return await member_response(self.session, target)
        was_active = target.timeout_until > now
        target.timeout_until = None
        if target.state is MembershipState.ACTIVE:
            await self._announce_timeout(target, now)
        if was_active:
            self._audit(
                context,
                action=ModerationAction.TIMEOUT_REMOVED,
                target=target,
                request_id=request_id,
                now=now,
                reason=None,
            )
        await self.session.commit()
        return await member_response(self.session, target)

    async def _announce_timeout(self, target: ServerMember, now: datetime) -> None:
        await enqueue_events(
            self.session,
            recipient_user_ids=await active_member_user_ids(self.session, target.server_id),
            event_type="member.updated",
            occurred_at=now,
            data={
                "server_id": str(target.server_id),
                "member_id": str(target.id),
                "fields": ["timeout_until"],
                "timeout_until": (
                    target.timeout_until.isoformat() if target.timeout_until else None
                ),
            },
        )
