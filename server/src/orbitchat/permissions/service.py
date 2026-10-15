from __future__ import annotations

from collections.abc import Iterable
from dataclasses import dataclass, replace
from datetime import UTC, datetime
from uuid import UUID

from sqlalchemy import select
from sqlalchemy.ext.asyncio import AsyncSession

from orbitchat.core.errors import ApiError
from orbitchat.db.models import (
    ALL_PERMISSIONS,
    TIMEOUT_ALLOWED_PERMISSIONS,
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
    timeout_until: datetime | None = None
    base_permissions: int | None = None

    def has(self, permission: Permission) -> bool:
        return bool(self.permissions & int(permission))


def active_timeout(
    member: ServerMember, owner_id: UUID, now: datetime | None = None
) -> datetime | None:
    """Return the member's unexpired timeout according to server time; owners are exempt."""
    until = member.timeout_until
    if until is None or member.user_id == owner_id:
        return None
    return until if until > (now or datetime.now(UTC)) else None


def restrict_timed_out(permissions: int, timeout_until: datetime | None) -> int:
    return permissions & TIMEOUT_ALLOWED_PERMISSIONS if timeout_until is not None else permissions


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
    fresh: bool = False,
) -> PermissionContext:
    server = await session.get(CommunityServer, server_id, populate_existing=fresh)
    if server is None:
        raise ApiError(404, "server_not_found", "Server not found")
    member = await session.scalar(
        select(ServerMember)
        .where(
            ServerMember.server_id == server_id,
            ServerMember.user_id == user_id,
            ServerMember.state == MembershipState.ACTIVE,
        )
        .execution_options(populate_existing=fresh)
    )
    if member is None:
        raise ApiError(404, "server_not_found", "Server not found")

    everyone_role = await session.scalar(
        select(ServerRole)
        .where(
            ServerRole.server_id == server_id,
            ServerRole.managed.is_(True),
            ServerRole.position == 0,
        )
        .execution_options(populate_existing=fresh)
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
                .execution_options(populate_existing=fresh)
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
    timeout_until = active_timeout(member, server.owner_id)
    context = PermissionContext(
        server=server,
        member=member,
        permissions=restrict_timed_out(permissions, timeout_until),
        highest_role_position=highest_position,
        role_ids=frozenset(role_ids),
        everyone_role_id=everyone_role.id,
        timeout_until=timeout_until,
        base_permissions=permissions,
    )
    if channel is None or permissions == ALL_PERMISSIONS:
        return context
    overrides = list(
        (
            await session.scalars(
                select(ChannelPermissionOverride)
                .where(ChannelPermissionOverride.channel_id == channel.id)
                .execution_options(populate_existing=fresh)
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
    permissions = (
        context.base_permissions if context.base_permissions is not None else context.permissions
    )
    if permissions == ALL_PERMISSIONS:
        return restrict_timed_out(permissions, context.timeout_until)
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
    return restrict_timed_out(
        apply_overrides(
            permissions,
            everyone_allow=everyone_allow,
            everyone_deny=everyone_deny,
            role_allow=role_allow,
            role_deny=role_deny,
            member_allow=member_allow,
            member_deny=member_deny,
        ),
        context.timeout_until,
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
    fresh: bool = False,
) -> set[UUID]:
    contexts = await load_permission_contexts(session, server_ids={server_id}, fresh=fresh)
    overrides = (
        list(
            (
                await session.scalars(
                    select(ChannelPermissionOverride)
                    .where(ChannelPermissionOverride.channel_id == channel.id)
                    .execution_options(populate_existing=fresh)
                )
            ).all()
        )
        if channel is not None
        else []
    )
    return {
        user_id
        for (_, user_id), context in contexts.items()
        if (
            channel_permissions(context, channel, overrides)
            if channel is not None
            else context.permissions
        )
        & int(permission)
    }


async def load_permission_contexts(
    session: AsyncSession,
    *,
    server_ids: set[UUID],
    user_ids: set[UUID] | None = None,
    skip_invalid: bool = False,
    fresh: bool = False,
) -> dict[tuple[UUID, UUID], PermissionContext]:
    """Load server-level authorization in four queries, independent of fanout size.

    Contexts belong to this operation only; mutations never reuse a request-wide
    permission cache after changing roles, membership or overrides.
    """
    if not server_ids:
        return {}
    servers = {
        row.id: row
        for row in (
            await session.scalars(
                select(CommunityServer)
                .where(CommunityServer.id.in_(server_ids))
                .execution_options(populate_existing=fresh)
            )
        ).all()
    }
    statement = select(ServerMember).where(
        ServerMember.server_id.in_(server_ids), ServerMember.state == MembershipState.ACTIVE
    )
    if user_ids is not None:
        statement = statement.where(ServerMember.user_id.in_(user_ids))
    members = list(
        (await session.scalars(statement.execution_options(populate_existing=fresh))).all()
    )
    if not members:
        return {}
    everyone = {
        row.server_id: row
        for row in (
            await session.scalars(
                select(ServerRole)
                .where(
                    ServerRole.server_id.in_(server_ids),
                    ServerRole.managed.is_(True),
                    ServerRole.position == 0,
                )
                .execution_options(populate_existing=fresh)
            )
        ).all()
    }
    assigned: dict[UUID, list[ServerRole]] = {}
    for member_id, role in (
        await session.execute(
            select(ServerMemberRole.member_id, ServerRole)
            .join(ServerRole, ServerRole.id == ServerMemberRole.role_id)
            .join(ServerMember, ServerMember.id == ServerMemberRole.member_id)
            .where(
                ServerMember.server_id.in_(server_ids),
                ServerMember.state == MembershipState.ACTIVE,
                ServerRole.server_id == ServerMember.server_id,
                *([ServerMember.user_id.in_(user_ids)] if user_ids is not None else []),
            )
            .execution_options(populate_existing=fresh)
        )
    ).all():
        assigned.setdefault(member_id, []).append(role)
    result: dict[tuple[UUID, UUID], PermissionContext] = {}
    now = datetime.now(UTC)
    for member in members:
        server = servers.get(member.server_id)
        role = everyone.get(member.server_id)
        if server is None or role is None:
            if skip_invalid:
                continue
            raise ApiError(
                500, "permission_configuration_invalid", "Server permissions unavailable"
            )
        roles = assigned.get(member.id, [])
        permissions = role.permissions
        for item in roles:
            permissions |= item.permissions
        if server.owner_id == member.user_id or permissions & int(Permission.ADMINISTRATOR):
            permissions = ALL_PERMISSIONS
        timeout = active_timeout(member, server.owner_id, now)
        result[(server.id, member.user_id)] = PermissionContext(
            server=server,
            member=member,
            base_permissions=permissions,
            permissions=restrict_timed_out(permissions, timeout),
            highest_role_position=max((item.position for item in roles), default=0),
            role_ids=frozenset({role.id, *(item.id for item in roles)}),
            everyone_role_id=role.id,
            timeout_until=timeout,
        )
    return result
