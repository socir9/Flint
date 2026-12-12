from __future__ import annotations

from datetime import UTC, datetime
from uuid import UUID

from sqlalchemy import literal, select, tuple_
from sqlalchemy.dialects.postgresql import insert
from sqlalchemy.ext.asyncio import AsyncSession

from orbitchat.adapters.livekit import LiveKitAdapter
from orbitchat.audit.service import add_audit_event
from orbitchat.auth.service import AuthContext
from orbitchat.communities.common import (
    active_member_user_ids,
    member_response,
    member_snapshot,
    server_response,
)
from orbitchat.communities.schemas import (
    ServerCreate,
    ServerMemberResponse,
    ServerMemberUpdate,
    ServerResponse,
    ServerUpdate,
)
from orbitchat.core.errors import ApiError
from orbitchat.db.models import (
    DEFAULT_MEMBER_PERMISSIONS,
    Channel,
    CommunityServer,
    MembershipState,
    Message,
    Permission,
    ServerMember,
    ServerMemberRole,
    ServerRole,
    User,
    UserProfile,
)
from orbitchat.moderation.evictions import attempt_after_commit, schedule_server_voice_evictions
from orbitchat.moderation.schemas import ModerationAction
from orbitchat.moderation.service import (
    ModerationService,
    active_ban,
    ensure_moderatable,
    ensure_unban_hierarchy,
    lock_target_member,
    record_ban,
    revoke_ban,
    revoke_membership,
)
from orbitchat.permissions.service import evaluate_permissions, require_permission
from orbitchat.realtime.outbox import enqueue_event, enqueue_events
from orbitchat.uploads.lifecycle import retire_message_files


class ServerService:
    def __init__(self, session: AsyncSession, livekit: LiveKitAdapter | None = None) -> None:
        self.session = session
        self.livekit = livekit

    async def create(
        self, context: AuthContext, payload: ServerCreate, request_id: str
    ) -> ServerResponse:
        now = datetime.now(UTC)
        server = CommunityServer(
            owner_id=context.user.id,
            name=payload.name,
            description=payload.description,
            icon_storage_id=None,
            created_at=now,
            updated_at=now,
        )
        self.session.add(server)
        await self.session.flush()
        everyone_role = ServerRole(
            server_id=server.id,
            name="@everyone",
            position=0,
            permissions=DEFAULT_MEMBER_PERMISSIONS,
            managed=True,
            created_at=now,
            updated_at=now,
        )
        self.session.add(everyone_role)
        await self.session.flush()
        owner_member = ServerMember(
            server_id=server.id,
            user_id=context.user.id,
            nickname=None,
            joined_at=now,
            state=MembershipState.ACTIVE,
        )
        self.session.add(owner_member)
        await self.session.flush()
        self.session.add(
            ServerMemberRole(
                member_id=owner_member.id,
                role_id=everyone_role.id,
                assigned_at=now,
            )
        )
        await enqueue_event(
            self.session,
            recipient_user_id=context.user.id,
            event_type="server.updated",
            occurred_at=now,
            data={"server_id": str(server.id), "created": True},
        )
        add_audit_event(
            self.session,
            action="server.created",
            request_id=request_id,
            occurred_at=now,
            server_id=server.id,
            actor_id=context.user.id,
            session_id=context.session.id,
            target_type="server",
            target_id=server.id,
        )
        await self.session.commit()
        return server_response(server)

    async def list_for_user(self, user_id: UUID) -> list[ServerResponse]:
        servers = list(
            (
                await self.session.scalars(
                    select(CommunityServer)
                    .join(ServerMember, ServerMember.server_id == CommunityServer.id)
                    .where(
                        ServerMember.user_id == user_id,
                        ServerMember.state == MembershipState.ACTIVE,
                    )
                    .order_by(CommunityServer.name, CommunityServer.id)
                )
            ).all()
        )
        return [server_response(server) for server in servers]

    async def get(self, user_id: UUID, server_id: UUID) -> ServerResponse:
        context = await evaluate_permissions(self.session, server_id=server_id, user_id=user_id)
        return server_response(context.server)

    async def update(
        self,
        context: AuthContext,
        server_id: UUID,
        payload: ServerUpdate,
        request_id: str,
    ) -> ServerResponse:
        await require_permission(
            self.session,
            server_id=server_id,
            user_id=context.user.id,
            permission=Permission.MANAGE_SERVER,
        )
        server = await self.session.scalar(
            select(CommunityServer).where(CommunityServer.id == server_id).with_for_update()
        )
        if server is None:
            raise ApiError(404, "server_not_found", "Server not found")
        fields = payload.model_fields_set
        if "name" in fields:
            if payload.name is None:
                raise ApiError(422, "validation_failed", "Server name cannot be empty")
            server.name = payload.name
        if "description" in fields:
            server.description = payload.description
        now = datetime.now(UTC)
        server.updated_at = now
        await enqueue_events(
            self.session,
            recipient_user_ids=await active_member_user_ids(self.session, server_id),
            event_type="server.updated",
            occurred_at=now,
            data={"server_id": str(server_id), "fields": sorted(fields)},
        )
        add_audit_event(
            self.session,
            action="server.updated",
            request_id=request_id,
            occurred_at=now,
            server_id=server_id,
            actor_id=context.user.id,
            session_id=context.session.id,
            target_type="server",
            target_id=server_id,
            metadata_safe={"fields": sorted(fields)},
        )
        await self.session.commit()
        return server_response(server)

    async def delete(self, context: AuthContext, server_id: UUID, request_id: str) -> None:
        server = await self.session.scalar(
            select(CommunityServer).where(CommunityServer.id == server_id).with_for_update()
        )
        if server is None or server.owner_id != context.user.id:
            raise ApiError(404, "server_not_found", "Server not found")
        now = datetime.now(UTC)
        # Fence message creation on every existing channel before collecting files.
        await self.session.execute(
            select(Channel.id)
            .where(Channel.server_id == server_id)
            .order_by(Channel.id)
            .with_for_update()
        )
        await retire_message_files(
            self.session,
            select(Message.id)
            .join(Channel, Message.channel_id == Channel.id)
            .where(Channel.server_id == server_id),
        )
        recipients = await active_member_user_ids(self.session, server_id)
        await enqueue_events(
            self.session,
            recipient_user_ids=recipients,
            event_type="server.updated",
            occurred_at=now,
            data={"server_id": str(server_id), "deleted": True},
        )
        add_audit_event(
            self.session,
            action="server.deleted",
            request_id=request_id,
            occurred_at=now,
            server_id=server_id,
            actor_id=context.user.id,
            session_id=context.session.id,
            target_type="server",
            target_id=server_id,
        )
        await self.session.delete(server)
        await self.session.commit()

    async def list_members(
        self,
        user_id: UUID,
        server_id: UUID,
        *,
        after: tuple[datetime, UUID] | None = None,
        fetch_limit: int | None = None,
    ) -> list[ServerMemberResponse]:
        await evaluate_permissions(self.session, server_id=server_id, user_id=user_id)
        query = (
            select(ServerMember, User, UserProfile)
            .join(User, User.id == ServerMember.user_id)
            .join(UserProfile, UserProfile.user_id == User.id)
            .where(
                ServerMember.server_id == server_id,
                ServerMember.state == MembershipState.ACTIVE,
            )
            .order_by(ServerMember.joined_at, ServerMember.id)
        )
        if after is not None:
            query = query.where(
                tuple_(ServerMember.joined_at, ServerMember.id)
                > tuple_(literal(after[0]), literal(after[1]))
            )
        if fetch_limit is not None:
            query = query.limit(fetch_limit)
        rows = (await self.session.execute(query)).all()
        roles: dict[UUID, list[UUID]] = {}
        role_query = (
            select(ServerMemberRole.member_id, ServerMemberRole.role_id)
            .join(ServerMember, ServerMember.id == ServerMemberRole.member_id)
            .where(
                ServerMember.server_id == server_id, ServerMember.state == MembershipState.ACTIVE
            )
            .order_by(ServerMemberRole.role_id)
        )
        if fetch_limit is not None:
            role_query = role_query.where(
                ServerMemberRole.member_id.in_([membership.id for membership, _, _ in rows])
            )
        for member_id, role_id in await self.session.execute(role_query):
            roles.setdefault(member_id, []).append(role_id)
        return [
            member_snapshot(member, user, profile, roles.get(member.id, []))
            for member, user, profile in rows
        ]

    async def _target_member(self, server_id: UUID, member_id: UUID) -> ServerMember:
        return await lock_target_member(self.session, server_id, member_id)

    async def _apply_state(
        self,
        context: AuthContext,
        target: ServerMember,
        state: MembershipState,
        everyone_role_id: UUID,
        request_id: str,
    ) -> None:
        if target.user_id == context.user.id:
            raise ApiError(409, "use_leave_endpoint", "Use the leave endpoint for yourself")
        required = (
            Permission.BAN_MEMBERS
            if MembershipState.BANNED in {state, target.state}
            else Permission.KICK_MEMBERS
        )
        actor = await require_permission(
            self.session,
            server_id=target.server_id,
            user_id=context.user.id,
            permission=required,
        )
        await ensure_moderatable(self.session, actor, target)
        previous = target.state
        if state is MembershipState.ACTIVE and (
            previous is MembershipState.BANNED
            or await active_ban(self.session, target.server_id, target.user_id) is not None
        ):
            raise ApiError(
                409,
                "unban_requires_rejoin",
                "Unban first, then rejoin with an invitation",
            )
        if state is previous:
            return
        now = datetime.now(UTC)
        action: ModerationAction | None = None
        if state is MembershipState.BANNED:
            await record_ban(
                self.session, target=target, moderator_id=context.user.id, reason=None, now=now
            )
            action = ModerationAction.BAN
        elif previous is MembershipState.BANNED:
            ban = await active_ban(self.session, target.server_id, target.user_id)
            if ban is not None:
                ensure_unban_hierarchy(actor, ban)
            elif actor.server.owner_id != context.user.id:
                raise ApiError(403, "role_hierarchy_denied", "Role hierarchy denies this action")
            await revoke_ban(
                self.session,
                server_id=target.server_id,
                user_id=target.user_id,
                revoked_by_id=context.user.id,
                now=now,
            )
            action = ModerationAction.UNBAN
        elif state is MembershipState.LEFT:
            action = ModerationAction.KICK
        if state is MembershipState.ACTIVE:
            target.state = state
            target.joined_at = now
            await self.session.execute(
                insert(ServerMemberRole)
                .values(member_id=target.id, role_id=everyone_role_id, assigned_at=now)
                .on_conflict_do_nothing(
                    index_elements=[ServerMemberRole.member_id, ServerMemberRole.role_id]
                )
            )
        else:
            await revoke_membership(self.session, target, state)
        if action is not None:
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
                metadata_safe={
                    "server_id": str(target.server_id),
                    "target_user_id": str(target.user_id),
                },
            )

    async def update_member(
        self,
        context: AuthContext,
        server_id: UUID,
        member_id: UUID,
        payload: ServerMemberUpdate,
        request_id: str,
    ) -> ServerMemberResponse:
        actor = await evaluate_permissions(
            self.session, server_id=server_id, user_id=context.user.id
        )
        target = await self._target_member(server_id, member_id)
        fields = payload.model_fields_set
        if "nickname" in fields:
            if target.user_id != context.user.id and not actor.has(Permission.MANAGE_SERVER):
                raise ApiError(403, "permission_denied", "Cannot change another member's nickname")
            target.nickname = payload.nickname
        lost_access = False
        if "state" in fields:
            if payload.state is None:
                raise ApiError(422, "validation_failed", "Membership state cannot be null")
            was_active = target.state is MembershipState.ACTIVE
            await self._apply_state(
                context, target, payload.state, actor.everyone_role_id, request_id
            )
            lost_access = was_active and target.state is not MembershipState.ACTIVE
        now = datetime.now(UTC)
        recipients = await active_member_user_ids(self.session, server_id)
        recipients.add(target.user_id)
        await enqueue_events(
            self.session,
            recipient_user_ids=recipients,
            event_type="member.updated",
            occurred_at=now,
            data={
                "server_id": str(server_id),
                "member_id": str(member_id),
                "fields": sorted(fields),
            },
        )
        add_audit_event(
            self.session,
            action="member.updated",
            request_id=request_id,
            occurred_at=now,
            server_id=server_id,
            actor_id=context.user.id,
            session_id=context.session.id,
            target_type="server_member",
            target_id=member_id,
            metadata_safe={"fields": sorted(fields)},
        )
        evictions = (
            await schedule_server_voice_evictions(
                self.session, server_id=server_id, user_id=target.user_id, now=now
            )
            if lost_access
            else []
        )
        await self.session.commit()
        await attempt_after_commit(self.session, self.livekit, evictions)
        return await member_response(self.session, target)

    async def remove_member(
        self,
        context: AuthContext,
        server_id: UUID,
        member_id: UUID,
        request_id: str,
    ) -> None:
        actor = await evaluate_permissions(
            self.session, server_id=server_id, user_id=context.user.id
        )
        target = await self._target_member(server_id, member_id)
        if target.user_id != context.user.id:
            await ModerationService(self.session, self.livekit).kick(
                context, server_id, member_id, None, request_id
            )
            return
        if actor.server.owner_id == context.user.id:
            raise ApiError(409, "owner_cannot_leave", "Transfer or delete the server first")
        await revoke_membership(self.session, target, MembershipState.LEFT)
        now = datetime.now(UTC)
        recipients = await active_member_user_ids(self.session, server_id)
        recipients.add(target.user_id)
        await enqueue_events(
            self.session,
            recipient_user_ids=recipients,
            event_type="member.left",
            occurred_at=now,
            data={
                "server_id": str(server_id),
                "member_id": str(member_id),
                "user_id": str(target.user_id),
                "action": "leave",
            },
        )
        add_audit_event(
            self.session,
            action="member.left",
            request_id=request_id,
            occurred_at=now,
            server_id=server_id,
            actor_id=context.user.id,
            session_id=context.session.id,
            target_type="server_member",
            target_id=member_id,
        )
        evictions = await schedule_server_voice_evictions(
            self.session, server_id=server_id, user_id=target.user_id, now=now
        )
        await self.session.commit()
        await attempt_after_commit(self.session, self.livekit, evictions)
