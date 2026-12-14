from __future__ import annotations

from datetime import UTC, datetime, timedelta
from uuid import UUID

from sqlalchemy import delete, select, text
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
    MembershipState,
    Permission,
    ServerBan,
    ServerMember,
    ServerMemberRole,
)
from orbitchat.moderation.evictions import attempt_after_commit, schedule_server_voice_evictions
from orbitchat.moderation.schemas import ModerationAction
from orbitchat.permissions.service import (
    PermissionContext,
    require_permission,
    users_with_permission,
)
from orbitchat.realtime.outbox import enqueue_events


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


def ensure_unban_hierarchy(actor: PermissionContext, ban: ServerBan) -> None:
    if actor.server.owner_id != actor.member.user_id and (
        ban.target_role_position is None or actor.highest_role_position <= ban.target_role_position
    ):
        raise ApiError(403, "role_hierarchy_denied", "Role hierarchy denies this action")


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
            target_role_position=await highest_role_position(session, target.id),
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


class ModerationService:
    def __init__(self, session: AsyncSession, livekit: LiveKitAdapter | None = None) -> None:
        self.session = session
        self.livekit = livekit

    async def _commit_and_evict(self, server_id: UUID, user_id: UUID, now: datetime) -> None:
        # Evictions are queued in the moderation transaction so a LiveKit outage cannot lose them.
        evictions = await schedule_server_voice_evictions(
            self.session, server_id=server_id, user_id=user_id, now=now
        )
        await self.session.commit()
        await attempt_after_commit(self.session, self.livekit, evictions)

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
            server_id=target.server_id,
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
        await self._commit_and_evict(server_id, target.user_id, now)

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
        await self._commit_and_evict(server_id, target.user_id, now)

    async def unban(
        self,
        context: AuthContext,
        server_id: UUID,
        user_id: UUID,
        reason: str | None,
        request_id: str,
    ) -> None:
        actor = await require_permission(
            self.session,
            server_id=server_id,
            user_id=context.user.id,
            permission=Permission.BAN_MEMBERS,
        )
        target = await self.session.scalar(
            select(ServerMember)
            .where(ServerMember.server_id == server_id, ServerMember.user_id == user_id)
            .with_for_update()
        )
        if target is None:
            raise ApiError(404, "ban_not_found", "Active ban not found")
        await ensure_moderatable(self.session, actor, target)
        ban = await active_ban(self.session, server_id, user_id)
        if ban is None:
            raise ApiError(404, "ban_not_found", "Active ban not found")
        ensure_unban_hierarchy(actor, ban)
        now = datetime.now(UTC)
        if not await revoke_ban(
            self.session,
            server_id=server_id,
            user_id=user_id,
            revoked_by_id=context.user.id,
            now=now,
        ):
            raise ApiError(404, "ban_not_found", "Active ban not found")
        await revoke_membership(self.session, target, MembershipState.LEFT)
        self._audit(
            context,
            action=ModerationAction.UNBAN,
            target=target,
            request_id=request_id,
            now=now,
            reason=reason,
            extra={"ban_id": str(ban.id)},
        )
        await enqueue_events(
            self.session,
            recipient_user_ids=await users_with_permission(
                self.session, server_id=server_id, permission=Permission.BAN_MEMBERS
            ),
            event_type="member.updated",
            occurred_at=now,
            data={
                "server_id": str(server_id),
                "member_id": str(target.id),
                "user_id": str(user_id),
                "fields": ["ban"],
                "action": "unban",
            },
        )
        await self.session.commit()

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
        await self._commit_and_evict(server_id, target.user_id, now)
        return await member_response(self.session, target)

    async def remove_timeout(
        self,
        context: AuthContext,
        server_id: UUID,
        member_id: UUID,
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
                reason=reason,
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
