from __future__ import annotations

import secrets
from datetime import UTC, datetime, timedelta
from uuid import UUID

from redis.exceptions import RedisError
from sqlalchemy import and_, or_, select
from sqlalchemy.dialects.postgresql import insert
from sqlalchemy.ext.asyncio import AsyncSession

from orbitchat.adapters.redis import RedisAdapter
from orbitchat.audit.service import add_audit_event
from orbitchat.auth.service import AuthContext
from orbitchat.communities.common import (
    active_member_user_ids,
    member_response,
    server_response,
)
from orbitchat.communities.schemas import (
    InviteCreate,
    InviteJoinResponse,
    InviteResponse,
)
from orbitchat.config import Settings
from orbitchat.core.errors import ApiError
from orbitchat.db.models import (
    Channel,
    CommunityServer,
    Invite,
    MembershipState,
    Permission,
    ServerMember,
    ServerMemberRole,
    ServerRole,
    UserBlock,
)
from orbitchat.moderation.service import active_ban
from orbitchat.permissions.service import require_permission
from orbitchat.realtime.outbox import enqueue_events


class InviteService:
    def __init__(self, session: AsyncSession) -> None:
        self.session = session

    @staticmethod
    async def _rate_limit(
        redis: RedisAdapter,
        settings: Settings,
        *,
        action: str,
        user_id: UUID,
    ) -> None:
        try:
            allowed, retry_after = await redis.rate_limit(
                f"rate:invite:{action}:{user_id}",
                settings.invite_rate_limit_attempts,
                settings.invite_rate_limit_window_seconds,
            )
        except (RedisError, OSError, ConnectionError) as exc:
            raise ApiError(
                503, "invite_rate_limiter_unavailable", "Invitation service unavailable"
            ) from exc
        if not allowed:
            raise ApiError(
                429,
                "invite_rate_limited",
                "Too many invitation requests",
                headers={"Retry-After": str(max(retry_after, 1))},
            )

    @staticmethod
    def _usable(invite: Invite, now: datetime) -> bool:
        return (
            invite.revoked_at is None
            and (invite.expires_at is None or invite.expires_at > now)
            and (invite.max_uses is None or invite.uses < invite.max_uses)
        )

    async def _response(self, invite: Invite) -> InviteResponse:
        server = await self.session.get(CommunityServer, invite.server_id)
        if server is None:
            raise ApiError(404, "invite_not_found", "Invite not found")
        return InviteResponse(
            id=invite.id,
            code=invite.code,
            server=server_response(server),
            channel_id=invite.channel_id,
            creator_id=invite.creator_id,
            created_at=invite.created_at,
            expires_at=invite.expires_at,
            max_uses=invite.max_uses,
            uses=invite.uses,
        )

    async def create(
        self,
        context: AuthContext,
        server_id: UUID,
        payload: InviteCreate,
        request_id: str,
        *,
        redis: RedisAdapter,
        settings: Settings,
    ) -> InviteResponse:
        await self._rate_limit(redis, settings, action="create", user_id=context.user.id)
        await require_permission(
            self.session,
            server_id=server_id,
            user_id=context.user.id,
            permission=Permission.CREATE_INVITES,
        )
        if payload.channel_id is not None:
            channel = await self.session.get(Channel, payload.channel_id)
            if channel is None or channel.server_id != server_id:
                raise ApiError(404, "channel_not_found", "Channel not found")
            await require_permission(
                self.session,
                server_id=server_id,
                user_id=context.user.id,
                permission=Permission.VIEW_CHANNEL,
                channel=channel,
            )
        now = datetime.now(UTC)
        invite = Invite(
            code=secrets.token_urlsafe(12),
            server_id=server_id,
            channel_id=payload.channel_id,
            creator_id=context.user.id,
            created_at=now,
            expires_at=(
                now + timedelta(seconds=payload.expires_in_seconds)
                if payload.expires_in_seconds is not None
                else None
            ),
            max_uses=payload.max_uses,
            uses=0,
            revoked_at=None,
        )
        self.session.add(invite)
        await self.session.flush()
        add_audit_event(
            self.session,
            action="invite.created",
            request_id=request_id,
            occurred_at=now,
            server_id=server_id,
            actor_id=context.user.id,
            session_id=context.session.id,
            target_type="invite",
            target_id=invite.id,
            metadata_safe={"server_id": str(server_id)},
        )
        await self.session.commit()
        return await self._response(invite)

    async def list(self, context: AuthContext, server_id: UUID) -> list[InviteResponse]:
        await require_permission(
            self.session,
            server_id=server_id,
            user_id=context.user.id,
            permission=Permission.MANAGE_SERVER,
        )
        invites = list(
            (
                await self.session.scalars(
                    select(Invite)
                    .where(Invite.server_id == server_id, Invite.revoked_at.is_(None))
                    .order_by(Invite.created_at.desc(), Invite.id.desc())
                )
            ).all()
        )
        return [await self._response(invite) for invite in invites]

    async def _blocked_from_owner(self, user_id: UUID, owner_id: UUID) -> bool:
        return (
            await self.session.scalar(
                select(UserBlock.blocker_id).where(
                    or_(
                        and_(UserBlock.blocker_id == user_id, UserBlock.blocked_id == owner_id),
                        and_(UserBlock.blocker_id == owner_id, UserBlock.blocked_id == user_id),
                    )
                )
            )
            is not None
        )

    async def preview(
        self,
        user_id: UUID,
        code: str,
        *,
        redis: RedisAdapter,
        settings: Settings,
    ) -> InviteResponse:
        await self._rate_limit(redis, settings, action="preview", user_id=user_id)
        invite = await self.session.scalar(select(Invite).where(Invite.code == code))
        now = datetime.now(UTC)
        if invite is None or not self._usable(invite, now):
            raise ApiError(404, "invite_not_found", "Invite not found")
        server = await self.session.get(CommunityServer, invite.server_id)
        if server is None or await self._blocked_from_owner(user_id, server.owner_id):
            raise ApiError(404, "invite_not_found", "Invite not found")
        return await self._response(invite)

    async def join(
        self,
        context: AuthContext,
        code: str,
        request_id: str,
        *,
        redis: RedisAdapter,
        settings: Settings,
    ) -> InviteJoinResponse:
        await self._rate_limit(redis, settings, action="join", user_id=context.user.id)
        invite = await self.session.scalar(
            select(Invite).where(Invite.code == code).with_for_update()
        )
        now = datetime.now(UTC)
        if invite is None or not self._usable(invite, now):
            raise ApiError(404, "invite_not_found", "Invite not found")
        server = await self.session.get(CommunityServer, invite.server_id)
        if server is None or await self._blocked_from_owner(context.user.id, server.owner_id):
            raise ApiError(404, "invite_not_found", "Invite not found")
        member_query = (
            select(ServerMember)
            .where(
                ServerMember.server_id == server.id,
                ServerMember.user_id == context.user.id,
            )
            .with_for_update()
        )
        member = await self.session.scalar(member_query)
        created = False
        if member is None:
            # Different invite rows do not serialize the first membership insert.
            # The unique server/user pair arbitrates concurrent joins, while a
            # losing request reads the winner's committed state under a row lock.
            member = await self.session.scalar(
                insert(ServerMember)
                .values(
                    server_id=server.id,
                    user_id=context.user.id,
                    nickname=None,
                    joined_at=now,
                    state=MembershipState.ACTIVE,
                )
                .on_conflict_do_nothing(
                    index_elements=[ServerMember.server_id, ServerMember.user_id]
                )
                .returning(ServerMember)
            )
            created = member is not None
            if member is None:
                member = await self.session.scalar(
                    member_query.execution_options(populate_existing=True)
                )
            if member is None:  # pragma: no cover - unique insert/foreign-key invariant
                raise RuntimeError("Membership insert did not produce a row")
        if member.state is MembershipState.BANNED or (
            await active_ban(self.session, server.id, context.user.id) is not None
        ):
            raise ApiError(403, "server_join_denied", "You cannot join this server")
        if member.state is MembershipState.ACTIVE and not created:
            return InviteJoinResponse(
                server=server_response(server), member=await member_response(self.session, member)
            )
        member.state = MembershipState.ACTIVE
        member.joined_at = now
        everyone_role = await self.session.scalar(
            select(ServerRole).where(
                ServerRole.server_id == server.id,
                ServerRole.managed.is_(True),
                ServerRole.position == 0,
            )
        )
        if everyone_role is None:
            raise ApiError(
                500, "permission_configuration_invalid", "Server permissions unavailable"
            )
        await self.session.execute(
            insert(ServerMemberRole)
            .values(member_id=member.id, role_id=everyone_role.id, assigned_at=now)
            .on_conflict_do_nothing(
                index_elements=[ServerMemberRole.member_id, ServerMemberRole.role_id]
            )
        )
        invite.uses += 1
        await enqueue_events(
            self.session,
            recipient_user_ids=await active_member_user_ids(self.session, server.id),
            event_type="member.joined",
            occurred_at=now,
            data={"server_id": str(server.id), "member_id": str(member.id)},
        )
        add_audit_event(
            self.session,
            action="invite.joined",
            request_id=request_id,
            occurred_at=now,
            server_id=server.id,
            actor_id=context.user.id,
            session_id=context.session.id,
            target_type="invite",
            target_id=invite.id,
            metadata_safe={"server_id": str(server.id)},
        )
        await self.session.commit()
        return InviteJoinResponse(
            server=server_response(server), member=await member_response(self.session, member)
        )

    async def revoke(self, context: AuthContext, invite_id: UUID, request_id: str) -> None:
        invite = await self.session.scalar(
            select(Invite).where(Invite.id == invite_id).with_for_update()
        )
        if invite is None:
            raise ApiError(404, "invite_not_found", "Invite not found")
        if invite.creator_id != context.user.id:
            await require_permission(
                self.session,
                server_id=invite.server_id,
                user_id=context.user.id,
                permission=Permission.MANAGE_SERVER,
            )
        now = datetime.now(UTC)
        invite.revoked_at = now
        add_audit_event(
            self.session,
            action="invite.revoked",
            request_id=request_id,
            occurred_at=now,
            server_id=invite.server_id,
            actor_id=context.user.id,
            session_id=context.session.id,
            target_type="invite",
            target_id=invite.id,
        )
        await self.session.commit()
