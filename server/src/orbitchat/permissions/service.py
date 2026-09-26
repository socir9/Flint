from __future__ import annotations

from collections.abc import Iterable
from dataclasses import dataclass, replace
from uuid import UUID

from sqlalchemy import select
from sqlalchemy.ext.asyncio import AsyncSession

from orbitchat.core.errors import ApiError
from orbitchat.db.models import (
    ALL_PERMISSIONS,
    Channel,
    ChannelPermissionOverride,
    CommunityServer,
    MembershipState,
    OverrideTargetType,
    Permission,
    ServerMember,
    ServerMemberRole,
    ServerRole,
)


@dataclass(frozen=True, slots=True)
class PermissionContext:
    server: CommunityServer
    member: ServerMember
    permissions: int
    highest_role_position: int
    role_ids: frozenset[UUID]
    everyone_role_id: UUID

    def has(self, permission: Permission) -> bool:
        return bool(self.permissions & int(permission))


def apply_overrides(
    base_permissions: int,
    *,
    everyone_allow: int = 0,
    everyone_deny: int = 0,
    role_allow: int = 0,
    role_deny: int = 0,
    member_allow: int = 0,
    member_deny: int = 0,
) -> int:
    permissions = (base_permissions & ~everyone_deny) | everyone_allow
    permissions = (permissions & ~role_deny) | role_allow
    return ((permissions & ~member_deny) | member_allow) & ALL_PERMISSIONS


def validate_permission_bits(permissions: int) -> None:
    if permissions < 0 or permissions & ~ALL_PERMISSIONS:
        raise ApiError(422, "invalid_permissions", "Permission bit set is invalid")


async def evaluate_permissions(
    session: AsyncSession,
    *,
    server_id: UUID,
    user_id: UUID,
    channel: Channel | None = None,
) -> PermissionContext:
    server = await session.get(CommunityServer, server_id)
    if server is None:
        raise ApiError(404, "server_not_found", "Server not found")
    member = await session.scalar(
        select(ServerMember).where(
            ServerMember.server_id == server_id,
            ServerMember.user_id == user_id,
            ServerMember.state == MembershipState.ACTIVE,
        )
    )
    if member is None:
        raise ApiError(404, "server_not_found", "Server not found")

    everyone_role = await session.scalar(
        select(ServerRole).where(
            ServerRole.server_id == server_id,
            ServerRole.managed.is_(True),
            ServerRole.position == 0,
        )
    )
    if everyone_role is None:
        raise ApiError(500, "permission_configuration_invalid", "Server permissions unavailable")

    assigned_roles = list(
        (
            await session.scalars(
                select(ServerRole)
                .join(ServerMemberRole, ServerMemberRole.role_id == ServerRole.id)
                .where(
                    ServerMemberRole.member_id == member.id,
                    ServerRole.server_id == server_id,
                )
            )
        ).all()
    )
    role_ids = {role.id for role in assigned_roles}
    role_ids.add(everyone_role.id)
    permissions = everyone_role.permissions
    highest_position = 0
    for role in assigned_roles:
        permissions |= role.permissions
        highest_position = max(highest_position, role.position)

    if server.owner_id == user_id or permissions & int(Permission.ADMINISTRATOR):
        permissions = ALL_PERMISSIONS
    context = PermissionContext(
        server=server,
        member=member,
        permissions=permissions,
        highest_role_position=highest_position,
        role_ids=frozenset(role_ids),
        everyone_role_id=everyone_role.id,
    )
    if channel is None or permissions == ALL_PERMISSIONS:
        return context
    overrides = list(
        (
            await session.scalars(
                select(ChannelPermissionOverride).where(
                    ChannelPermissionOverride.channel_id == channel.id
                )
            )
        ).all()
    )
    return replace(context, permissions=channel_permissions(context, channel, overrides))


def channel_permissions(
    context: PermissionContext,
    channel: Channel,
    overrides: Iterable[ChannelPermissionOverride],
) -> int:
    """Apply a channel's privacy and overrides to server-level member permissions."""
    permissions = context.permissions
    if permissions == ALL_PERMISSIONS:
        return permissions
    if channel.server_id != context.server.id:
        raise ApiError(404, "channel_not_found", "Channel not found")
    if channel.is_private:
        permissions &= ~int(
            Permission.VIEW_CHANNEL
            | Permission.SEND_MESSAGES
            | Permission.CONNECT
            | Permission.SPEAK
            | Permission.STREAM
        )
    everyone_allow = everyone_deny = role_allow = role_deny = 0
    member_allow = member_deny = 0
    for override in overrides:
        if (
            override.target_type is OverrideTargetType.ROLE
            and override.target_id == context.everyone_role_id
        ):
            everyone_allow |= override.allow_permissions
            everyone_deny |= override.deny_permissions
        elif (
            override.target_type is OverrideTargetType.ROLE
            and override.target_id in context.role_ids
        ):
            role_allow |= override.allow_permissions
            role_deny |= override.deny_permissions
        elif (
            override.target_type is OverrideTargetType.MEMBER
            and override.target_id == context.member.id
        ):
            member_allow |= override.allow_permissions
            member_deny |= override.deny_permissions
    return apply_overrides(
        permissions,
        everyone_allow=everyone_allow,
        everyone_deny=everyone_deny,
        role_allow=role_allow,
        role_deny=role_deny,
        member_allow=member_allow,
        member_deny=member_deny,
    )


async def require_permission(
    session: AsyncSession,
    *,
    server_id: UUID,
    user_id: UUID,
    permission: Permission,
    channel: Channel | None = None,
) -> PermissionContext:
    context = await evaluate_permissions(
        session, server_id=server_id, user_id=user_id, channel=channel
    )
    if not context.has(permission):
        raise ApiError(403, "permission_denied", "You do not have permission for this action")
    return context


async def users_with_permission(
    session: AsyncSession,
    *,
    server_id: UUID,
    permission: Permission,
    channel: Channel | None = None,
) -> set[UUID]:
    user_ids = set(
        (
            await session.scalars(
                select(ServerMember.user_id).where(
                    ServerMember.server_id == server_id,
                    ServerMember.state == MembershipState.ACTIVE,
                )
            )
        ).all()
    )
    allowed: set[UUID] = set()
    for user_id in user_ids:
        context = await evaluate_permissions(
            session, server_id=server_id, user_id=user_id, channel=channel
        )
        if context.has(permission):
            allowed.add(user_id)
    return allowed
