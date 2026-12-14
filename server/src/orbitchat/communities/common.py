from __future__ import annotations

from datetime import UTC, datetime
from uuid import UUID

from sqlalchemy import select
from sqlalchemy.ext.asyncio import AsyncSession

from orbitchat.communities.schemas import (
    ChannelResponse,
    RoleResponse,
    ServerMemberResponse,
    ServerResponse,
)
from orbitchat.core.errors import ApiError
from orbitchat.db.models import (
    Channel,
    CommunityServer,
    MembershipState,
    ServerMember,
    ServerMemberRole,
    ServerRole,
    User,
    UserProfile,
)
from orbitchat.users.schemas import UserResponse


def server_response(server: CommunityServer) -> ServerResponse:
    return ServerResponse(
        id=server.id,
        owner_id=server.owner_id,
        name=server.name,
        description=server.description,
        icon_storage_id=server.icon_storage_id,
        created_at=server.created_at,
        updated_at=server.updated_at,
    )


def role_response(role: ServerRole) -> RoleResponse:
    return RoleResponse(
        id=role.id,
        server_id=role.server_id,
        name=role.name,
        position=role.position,
        permissions=role.permissions,
        managed=role.managed,
        created_at=role.created_at,
        updated_at=role.updated_at,
    )


def channel_response(channel: Channel) -> ChannelResponse:
    return ChannelResponse(
        id=channel.id,
        server_id=channel.server_id,
        type=channel.type,
        name=channel.name,
        topic=channel.topic,
        category_id=channel.category_id,
        position=channel.position,
        is_private=channel.is_private,
        media_settings=channel.media_settings,
        slowmode_seconds=channel.slowmode_seconds,
        created_at=channel.created_at,
        updated_at=channel.updated_at,
    )


async def member_response(session: AsyncSession, member: ServerMember) -> ServerMemberResponse:
    row = (
        await session.execute(
            select(User, UserProfile)
            .join(UserProfile, UserProfile.user_id == User.id)
            .where(User.id == member.user_id)
        )
    ).one_or_none()
    if row is None:
        raise ApiError(500, "member_user_missing", "Member account is unavailable")
    user, profile = row
    role_ids = list(
        (
            await session.scalars(
                select(ServerMemberRole.role_id)
                .where(ServerMemberRole.member_id == member.id)
                .order_by(ServerMemberRole.role_id)
            )
        ).all()
    )
    return member_snapshot(member, user, profile, role_ids)


def member_snapshot(
    member: ServerMember, user: User, profile: UserProfile, role_ids: list[UUID]
) -> ServerMemberResponse:
    return ServerMemberResponse(
        id=member.id,
        server_id=member.server_id,
        user=UserResponse(
            id=user.id,
            username=user.username,
            display_name=user.display_name,
            avatar_storage_id=profile.avatar_storage_id,
            created_at=user.created_at,
        ),
        nickname=member.nickname,
        joined_at=member.joined_at,
        state=member.state,
        role_ids=role_ids,
        timeout_until=(
            member.timeout_until
            if member.timeout_until is not None and member.timeout_until > datetime.now(UTC)
            else None
        ),
    )


async def active_member_user_ids(session: AsyncSession, server_id: UUID) -> set[UUID]:
    return set(
        (
            await session.scalars(
                select(ServerMember.user_id).where(
                    ServerMember.server_id == server_id,
                    ServerMember.state == MembershipState.ACTIVE,
                )
            )
        ).all()
    )


async def highest_role_position(session: AsyncSession, member_id: UUID) -> int:
    roles = list(
        (
            await session.scalars(
                select(ServerRole.position)
                .join(ServerMemberRole, ServerMemberRole.role_id == ServerRole.id)
                .where(ServerMemberRole.member_id == member_id)
            )
        ).all()
    )
    return max(roles, default=0)
