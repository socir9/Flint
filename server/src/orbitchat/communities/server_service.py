from __future__ import annotations

from datetime import UTC, datetime
from uuid import UUID

from sqlalchemy import delete, select
from sqlalchemy.dialects.postgresql import insert
from sqlalchemy.ext.asyncio import AsyncSession

from orbitchat.audit.service import add_audit_event
from orbitchat.auth.service import AuthContext
from orbitchat.communities.common import (
    active_member_user_ids,
    highest_role_position,
    member_response,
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
    CommunityServer,
    MembershipState,
    Permission,
    ServerMember,
    ServerMemberRole,
    ServerRole,
)
from orbitchat.permissions.service import evaluate_permissions, require_permission
from orbitchat.realtime.outbox import enqueue_event, enqueue_events


class ServerService:
    def __init__(self, session: AsyncSession) -> None:
        self.session = session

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
            actor_id=context.user.id,
            session_id=context.session.id,
            target_type="server",
            target_id=server_id,
        )
        await self.session.delete(server)
        await self.session.commit()

    async def list_members(self, user_id: UUID, server_id: UUID) -> list[ServerMemberResponse]:
        await evaluate_permissions(self.session, server_id=server_id, user_id=user_id)
        members = list(
            (
                await self.session.scalars(
                    select(ServerMember)
                    .where(
                        ServerMember.server_id == server_id,
                        ServerMember.state == MembershipState.ACTIVE,
                    )
                    .order_by(ServerMember.joined_at, ServerMember.id)
                )
            ).all()
        )
        return [await member_response(self.session, member) for member in members]

    async def _target_member(self, server_id: UUID, member_id: UUID) -> ServerMember:
        member = await self.session.scalar(
            select(ServerMember)
            .where(ServerMember.id == member_id, ServerMember.server_id == server_id)
            .with_for_update()
        )
        if member is None:
            raise ApiError(404, "member_not_found", "Member not found")
        return member

    async def _check_hierarchy(
        self,
        context: AuthContext,
        server_id: UUID,
        target: ServerMember,
        permission: Permission,
    ) -> None:
        actor = await require_permission(
            self.session,
            server_id=server_id,
            user_id=context.user.id,
            permission=permission,
        )
        if target.user_id == actor.server.owner_id:
            raise ApiError(403, "owner_protected", "The server owner cannot be moderated")
        if actor.server.owner_id != context.user.id:
            target_position = await highest_role_position(self.session, target.id)
            if actor.highest_role_position <= target_position:
                raise ApiError(403, "role_hierarchy_denied", "Role hierarchy denies this action")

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
        if "state" in fields:
            if payload.state is None:
                raise ApiError(422, "validation_failed", "Membership state cannot be null")
            if target.user_id == context.user.id:
                raise ApiError(409, "use_leave_endpoint", "Use the leave endpoint for yourself")
            required = (
                Permission.BAN_MEMBERS
                if payload.state in {MembershipState.BANNED, MembershipState.ACTIVE}
                and (
                    payload.state is MembershipState.BANNED
                    or target.state is MembershipState.BANNED
                )
                else Permission.KICK_MEMBERS
            )
            await self._check_hierarchy(context, server_id, target, required)
            target.state = payload.state
            if target.state is MembershipState.ACTIVE:
                target.joined_at = datetime.now(UTC)
                await self.session.execute(
                    insert(ServerMemberRole)
                    .values(
                        member_id=target.id,
                        role_id=actor.everyone_role_id,
                        assigned_at=target.joined_at,
                    )
                    .on_conflict_do_nothing(
                        index_elements=[ServerMemberRole.member_id, ServerMemberRole.role_id]
                    )
                )
            else:
                await self.session.execute(
                    delete(ServerMemberRole).where(ServerMemberRole.member_id == target.id)
                )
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
            actor_id=context.user.id,
            session_id=context.session.id,
            target_type="server_member",
            target_id=member_id,
            metadata_safe={"fields": sorted(fields)},
        )
        await self.session.commit()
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
        if target.user_id == context.user.id:
            if actor.server.owner_id == context.user.id:
                raise ApiError(409, "owner_cannot_leave", "Transfer or delete the server first")
        else:
            await self._check_hierarchy(context, server_id, target, Permission.KICK_MEMBERS)
        target.state = MembershipState.LEFT
        await self.session.execute(
            delete(ServerMemberRole).where(ServerMemberRole.member_id == target.id)
        )
        now = datetime.now(UTC)
        recipients = await active_member_user_ids(self.session, server_id)
        recipients.add(target.user_id)
        await enqueue_events(
            self.session,
            recipient_user_ids=recipients,
            event_type="member.left",
            occurred_at=now,
            data={"server_id": str(server_id), "member_id": str(member_id)},
        )
        add_audit_event(
            self.session,
            action="member.left",
            request_id=request_id,
            occurred_at=now,
            actor_id=context.user.id,
            session_id=context.session.id,
            target_type="server_member",
            target_id=member_id,
        )
        await self.session.commit()
