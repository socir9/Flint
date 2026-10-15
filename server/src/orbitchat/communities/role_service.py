from __future__ import annotations

from datetime import UTC, datetime
from uuid import UUID

from sqlalchemy import delete, func, select, update
from sqlalchemy.dialects.postgresql import insert
from sqlalchemy.ext.asyncio import AsyncSession

from orbitchat.audit.service import add_audit_event
from orbitchat.auth.service import AuthContext
from orbitchat.communities.common import (
    active_member_user_ids,
    highest_role_position,
    role_response,
)
from orbitchat.communities.schemas import RoleCreate, RoleResponse, RoleUpdate
from orbitchat.core.errors import ApiError
from orbitchat.db.models import (
    CommunityServer,
    MembershipState,
    Permission,
    ServerMember,
    ServerMemberRole,
    ServerRole,
)
from orbitchat.permissions.service import (
    PermissionContext,
    require_permission,
    validate_permission_bits,
)
from orbitchat.realtime.outbox import enqueue_events


class RoleService:
    def __init__(self, session: AsyncSession) -> None:
        self.session = session

    async def list(self, user_id: UUID, server_id: UUID) -> list[RoleResponse]:
        await require_permission(
            self.session,
            server_id=server_id,
            user_id=user_id,
            permission=Permission.VIEW_CHANNEL,
        )
        roles = list(
            (
                await self.session.scalars(
                    select(ServerRole)
                    .where(ServerRole.server_id == server_id)
                    .order_by(ServerRole.position, ServerRole.id)
                )
            ).all()
        )
        return [role_response(role) for role in roles]

    async def _actor(self, context: AuthContext, server_id: UUID) -> PermissionContext:
        return await require_permission(
            self.session,
            server_id=server_id,
            user_id=context.user.id,
            permission=Permission.MANAGE_ROLES,
        )

    @staticmethod
    def _require_below_actor(actor: PermissionContext, actor_user_id: UUID, position: int) -> None:
        if actor.server.owner_id != actor_user_id and actor.highest_role_position <= position:
            raise ApiError(403, "role_hierarchy_denied", "Role hierarchy denies this action")

    @staticmethod
    def _require_grant_subset(
        actor: PermissionContext, actor_user_id: UUID, permissions: int
    ) -> None:
        validate_permission_bits(permissions)
        if actor.server.owner_id != actor_user_id and permissions & ~actor.permissions:
            raise ApiError(
                403, "permission_escalation_denied", "Cannot grant unavailable permissions"
            )

    async def create(
        self, context: AuthContext, server_id: UUID, payload: RoleCreate, request_id: str
    ) -> RoleResponse:
        await self.session.scalar(
            select(CommunityServer).where(CommunityServer.id == server_id).with_for_update()
        )
        actor = await self._actor(context, server_id)
        self._require_grant_subset(actor, context.user.id, payload.permissions)
        max_position = await self.session.scalar(
            select(func.max(ServerRole.position)).where(ServerRole.server_id == server_id)
        )
        now = datetime.now(UTC)
        role = ServerRole(
            server_id=server_id,
            name=payload.name,
            position=(max_position or 0) + 1,
            permissions=payload.permissions,
            managed=False,
            created_at=now,
            updated_at=now,
        )
        self.session.add(role)
        await self.session.flush()
        if actor.server.owner_id != context.user.id:
            await self._move_role(role, actor.highest_role_position)
        await self._event_and_audit(context, role, "role.created", request_id, now)
        await self.session.commit()
        await self.session.refresh(role)
        return role_response(role)

    async def _role_for_update(self, role_id: UUID) -> ServerRole:
        server_id = await self.session.scalar(
            select(ServerRole.server_id).where(ServerRole.id == role_id)
        )
        if server_id is None:
            raise ApiError(404, "role_not_found", "Role not found")
        await self.session.scalar(
            select(CommunityServer.id).where(CommunityServer.id == server_id).with_for_update()
        )
        role = await self.session.scalar(
            select(ServerRole)
            .where(ServerRole.id == role_id)
            .with_for_update()
            .execution_options(populate_existing=True)
        )
        if role is None:
            raise ApiError(404, "role_not_found", "Role not found")
        return role

    async def _move_role(self, role: ServerRole, requested_position: int) -> None:
        max_position = await self.session.scalar(
            select(func.max(ServerRole.position)).where(ServerRole.server_id == role.server_id)
        )
        highest = max_position or role.position
        desired = min(max(requested_position, 1), highest)
        old = role.position
        if desired == old:
            return
        offset = highest + 2
        role.position = highest + 1
        await self.session.flush()
        if desired < old:
            affected = (
                ServerRole.server_id == role.server_id,
                ServerRole.position >= desired,
                ServerRole.position < old,
            )
            await self.session.execute(
                update(ServerRole).where(*affected).values(position=ServerRole.position + offset)
            )
            await self.session.execute(
                update(ServerRole)
                .where(
                    ServerRole.server_id == role.server_id,
                    ServerRole.position >= desired + offset,
                    ServerRole.position < old + offset,
                )
                .values(position=ServerRole.position - offset + 1)
            )
        else:
            affected = (
                ServerRole.server_id == role.server_id,
                ServerRole.position > old,
                ServerRole.position <= desired,
            )
            await self.session.execute(
                update(ServerRole).where(*affected).values(position=ServerRole.position + offset)
            )
            await self.session.execute(
                update(ServerRole)
                .where(
                    ServerRole.server_id == role.server_id,
                    ServerRole.position > old + offset,
                    ServerRole.position <= desired + offset,
                )
                .values(position=ServerRole.position - offset - 1)
            )
        role.position = desired
        await self.session.flush()

    async def update(
        self, context: AuthContext, role_id: UUID, payload: RoleUpdate, request_id: str
    ) -> RoleResponse:
        role = await self._role_for_update(role_id)
        actor = await self._actor(context, role.server_id)
        if role.managed:
            raise ApiError(409, "managed_role", "Managed roles cannot be modified")
        self._require_below_actor(actor, context.user.id, role.position)
        fields = payload.model_fields_set
        if "permissions" in fields:
            if payload.permissions is None:
                raise ApiError(422, "validation_failed", "Permissions cannot be null")
            self._require_grant_subset(actor, context.user.id, payload.permissions)
            role.permissions = payload.permissions
        if "name" in fields:
            if payload.name is None:
                raise ApiError(422, "validation_failed", "Role name cannot be null")
            role.name = payload.name
        if "position" in fields:
            if payload.position is None:
                raise ApiError(422, "validation_failed", "Role position cannot be null")
            self._require_below_actor(actor, context.user.id, payload.position)
            await self._move_role(role, payload.position)
        now = datetime.now(UTC)
        role.updated_at = now
        await self._event_and_audit(context, role, "role.updated", request_id, now, fields)
        await self.session.commit()
        await self.session.refresh(role)
        return role_response(role)

    async def delete(self, context: AuthContext, role_id: UUID, request_id: str) -> None:
        role = await self._role_for_update(role_id)
        actor = await self._actor(context, role.server_id)
        if role.managed:
            raise ApiError(409, "managed_role", "Managed roles cannot be deleted")
        self._require_below_actor(actor, context.user.id, role.position)
        server_id = role.server_id
        removed_position = role.position
        now = datetime.now(UTC)
        await self._event_and_audit(context, role, "role.deleted", request_id, now)
        await self.session.delete(role)
        await self.session.flush()
        max_position = await self.session.scalar(
            select(func.max(ServerRole.position)).where(ServerRole.server_id == server_id)
        )
        if max_position is not None and removed_position <= max_position:
            offset = max_position + 2
            await self.session.execute(
                update(ServerRole)
                .where(
                    ServerRole.server_id == server_id,
                    ServerRole.position > removed_position,
                )
                .values(position=ServerRole.position + offset)
            )
            await self.session.execute(
                update(ServerRole)
                .where(
                    ServerRole.server_id == server_id,
                    ServerRole.position > removed_position + offset,
                )
                .values(position=ServerRole.position - offset - 1)
            )
        await self.session.commit()

    async def _member_and_role(
        self, server_id: UUID, member_id: UUID, role_id: UUID
    ) -> tuple[ServerMember, ServerRole]:
        member = await self.session.scalar(
            select(ServerMember).where(
                ServerMember.id == member_id,
                ServerMember.server_id == server_id,
                ServerMember.state == MembershipState.ACTIVE,
            )
        )
        role = await self.session.scalar(
            select(ServerRole).where(ServerRole.id == role_id, ServerRole.server_id == server_id)
        )
        if member is None or role is None:
            raise ApiError(404, "member_or_role_not_found", "Member or role not found")
        if role.managed:
            raise ApiError(409, "managed_role", "Managed roles are assigned automatically")
        return member, role

    async def _authorize_assignment(
        self,
        context: AuthContext,
        server_id: UUID,
        member: ServerMember,
        role: ServerRole,
    ) -> None:
        actor = await self._actor(context, server_id)
        self._require_below_actor(actor, context.user.id, role.position)
        if member.user_id == actor.server.owner_id:
            raise ApiError(403, "owner_protected", "The server owner cannot be role-managed")
        if actor.server.owner_id != context.user.id:
            target_position = await highest_role_position(self.session, member.id)
            if actor.highest_role_position <= target_position:
                raise ApiError(403, "role_hierarchy_denied", "Role hierarchy denies this action")

    async def assign(
        self,
        context: AuthContext,
        server_id: UUID,
        member_id: UUID,
        role_id: UUID,
        request_id: str,
    ) -> None:
        member, role = await self._member_and_role(server_id, member_id, role_id)
        await self._authorize_assignment(context, server_id, member, role)
        now = datetime.now(UTC)
        await self.session.execute(
            insert(ServerMemberRole)
            .values(member_id=member.id, role_id=role.id, assigned_at=now)
            .on_conflict_do_nothing(
                index_elements=[ServerMemberRole.member_id, ServerMemberRole.role_id]
            )
        )
        await self._assignment_event(context, member, role, True, request_id, now)
        await self.session.commit()

    async def unassign(
        self,
        context: AuthContext,
        server_id: UUID,
        member_id: UUID,
        role_id: UUID,
        request_id: str,
    ) -> None:
        member, role = await self._member_and_role(server_id, member_id, role_id)
        await self._authorize_assignment(context, server_id, member, role)
        await self.session.execute(
            delete(ServerMemberRole).where(
                ServerMemberRole.member_id == member.id, ServerMemberRole.role_id == role.id
            )
        )
        now = datetime.now(UTC)
        await self._assignment_event(context, member, role, False, request_id, now)
        await self.session.commit()

    async def _event_and_audit(
        self,
        context: AuthContext,
        role: ServerRole,
        action: str,
        request_id: str,
        now: datetime,
        fields: set[str] | None = None,
    ) -> None:
        await enqueue_events(
            self.session,
            recipient_user_ids=await active_member_user_ids(self.session, role.server_id),
            event_type="role.updated",
            occurred_at=now,
            data={"server_id": str(role.server_id), "role_id": str(role.id), "action": action},
        )
        add_audit_event(
            self.session,
            action=action,
            request_id=request_id,
            occurred_at=now,
            server_id=role.server_id,
            actor_id=context.user.id,
            session_id=context.session.id,
            target_type="server_role",
            target_id=role.id,
            metadata_safe={"fields": sorted(fields)} if fields is not None else {},
        )

    async def _assignment_event(
        self,
        context: AuthContext,
        member: ServerMember,
        role: ServerRole,
        assigned: bool,
        request_id: str,
        now: datetime,
    ) -> None:
        recipients = await active_member_user_ids(self.session, role.server_id)
        await enqueue_events(
            self.session,
            recipient_user_ids=recipients,
            event_type="member.updated",
            occurred_at=now,
            data={
                "server_id": str(role.server_id),
                "member_id": str(member.id),
                "role_id": str(role.id),
                "assigned": assigned,
            },
        )
        add_audit_event(
            self.session,
            action="role.assigned" if assigned else "role.unassigned",
            request_id=request_id,
            occurred_at=now,
            server_id=role.server_id,
            actor_id=context.user.id,
            session_id=context.session.id,
            target_type="server_member",
            target_id=member.id,
            metadata_safe={"role_id": str(role.id)},
        )
