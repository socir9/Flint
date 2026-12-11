from __future__ import annotations

from datetime import UTC, datetime
from typing import Annotated, Any
from uuid import UUID

from fastapi import APIRouter, Body, Query, Response, status
from sqlalchemy import select

from orbitchat.api.dependencies import (
    AuthDependency,
    LiveKitDependency,
    RedisDependency,
    RequestIdDependency,
    SessionDependency,
    SettingsDependency,
)
from orbitchat.audit.schemas import ServerAuditPage
from orbitchat.audit.service import AuditFilters, ServerAuditService
from orbitchat.communities.channel_service import ChannelService
from orbitchat.communities.invite_service import InviteService
from orbitchat.communities.role_service import RoleService
from orbitchat.communities.schemas import (
    ChannelCreate,
    ChannelResponse,
    ChannelsResponse,
    ChannelUpdate,
    InviteCreate,
    InviteJoinResponse,
    InviteResponse,
    InvitesResponse,
    PermissionOverrideRequest,
    PermissionOverrideResponse,
    RoleCreate,
    RoleResponse,
    RolesResponse,
    RoleUpdate,
    ServerCapabilities,
    ServerCreate,
    ServerMemberResponse,
    ServerMembersPage,
    ServerMembersResponse,
    ServerMemberUpdate,
    ServerResponse,
    ServersResponse,
    ServerUpdate,
)
from orbitchat.communities.server_service import ServerService
from orbitchat.core.errors import ApiError, ErrorEnvelope
from orbitchat.core.pagination import decode_cursor, encode_cursor
from orbitchat.db.models import (
    Channel,
    ChannelPermissionOverride,
    ChannelType,
    OverrideTargetType,
    Permission,
)
from orbitchat.moderation.bans import BanListService
from orbitchat.moderation.schemas import (
    MemberBanRequest,
    MemberKickRequest,
    MemberTimeoutRemoveRequest,
    MemberTimeoutRequest,
    MemberUnbanRequest,
    ServerBanPage,
)
from orbitchat.moderation.service import ModerationService
from orbitchat.permissions.service import channel_permissions, evaluate_permissions

router = APIRouter()
ERRORS: dict[int | str, dict[str, Any]] = {
    401: {"model": ErrorEnvelope, "description": "Authentication required"},
    403: {"model": ErrorEnvelope, "description": "Permission denied"},
    404: {"model": ErrorEnvelope, "description": "Resource not found"},
    409: {"model": ErrorEnvelope, "description": "Resource state conflict"},
    422: {"model": ErrorEnvelope, "description": "Input validation failed"},
}
INVITE_ERRORS = {
    **ERRORS,
    429: {"model": ErrorEnvelope, "description": "Invitation rate limit exceeded"},
    503: {"model": ErrorEnvelope, "description": "Invitation rate limiter unavailable"},
}


@router.post(
    "/servers",
    response_model=ServerResponse,
    status_code=status.HTTP_201_CREATED,
    tags=["servers"],
    responses=ERRORS,
    operation_id="serversCreate",
)
async def create_server(
    payload: ServerCreate,
    context: AuthDependency,
    session: SessionDependency,
    request_id: RequestIdDependency,
) -> ServerResponse:
    return await ServerService(session).create(context, payload, request_id)


@router.get(
    "/servers",
    response_model=ServersResponse,
    tags=["servers"],
    responses=ERRORS,
    operation_id="serversList",
)
async def list_servers(context: AuthDependency, session: SessionDependency) -> ServersResponse:
    return ServersResponse(items=await ServerService(session).list_for_user(context.user.id))


@router.get(
    "/servers/{server_id}",
    response_model=ServerResponse,
    tags=["servers"],
    responses=ERRORS,
    operation_id="serversGet",
)
async def get_server(
    server_id: UUID, context: AuthDependency, session: SessionDependency
) -> ServerResponse:
    return await ServerService(session).get(context.user.id, server_id)


@router.get(
    "/servers/{server_id}/capabilities",
    response_model=ServerCapabilities,
    tags=["servers"],
    responses=ERRORS,
    operation_id="serversCapabilities",
)
async def server_capabilities(
    server_id: UUID, context: AuthDependency, session: SessionDependency
) -> ServerCapabilities:
    permissions = await evaluate_permissions(session, server_id=server_id, user_id=context.user.id)
    channels = list(
        (
            await session.scalars(
                select(Channel).where(
                    Channel.server_id == server_id, Channel.type != ChannelType.CATEGORY
                )
            )
        ).all()
    )
    overrides: dict[UUID, list[ChannelPermissionOverride]] = {}
    for override in (
        await session.scalars(
            select(ChannelPermissionOverride).where(
                ChannelPermissionOverride.channel_id.in_([channel.id for channel in channels])
            )
        )
    ).all():
        overrides.setdefault(override.channel_id, []).append(override)
    moderated = int(Permission.VIEW_CHANNEL | Permission.MANAGE_MESSAGES)
    return ServerCapabilities(
        create_invites=permissions.has(Permission.CREATE_INVITES),
        manage_channels=permissions.has(Permission.MANAGE_CHANNELS),
        manage_roles=permissions.has(Permission.MANAGE_ROLES),
        manage_invites=permissions.has(Permission.MANAGE_SERVER),
        manage_messages=permissions.has(Permission.MANAGE_MESSAGES),
        manage_messages_channel_ids=sorted(
            (
                channel.id
                for channel in channels
                if channel_permissions(permissions, channel, overrides.get(channel.id, []))
                & moderated
                == moderated
            ),
            key=str,
        ),
        kick_members=permissions.has(Permission.KICK_MEMBERS),
        ban_members=permissions.has(Permission.BAN_MEMBERS),
        moderate_members=permissions.has(Permission.MODERATE_MEMBERS),
        view_audit_log=permissions.has(Permission.VIEW_AUDIT_LOG),
        timeout_until=permissions.timeout_until,
        server_time=datetime.now(UTC),
    )


@router.get(
    "/servers/{server_id}/audit-logs",
    response_model=ServerAuditPage,
    tags=["moderation"],
    responses={400: {"model": ErrorEnvelope, "description": "Invalid cursor"}, **ERRORS},
    operation_id="serverAuditList",
)
async def list_server_audit(
    server_id: UUID,
    context: AuthDependency,
    session: SessionDependency,
    settings: SettingsDependency,
    limit: Annotated[int, Query(ge=1, le=100)] = 50,
    cursor: Annotated[str | None, Query(max_length=2048)] = None,
    action: Annotated[str | None, Query(max_length=100, pattern=r"^[a-z][a-z0-9_.]*$")] = None,
    actor_id: UUID | None = None,
    target_type: Annotated[str | None, Query(max_length=50, pattern=r"^[a-z_]+$")] = None,
    target_id: UUID | None = None,
    after: datetime | None = None,
    before: datetime | None = None,
) -> ServerAuditPage:
    return await ServerAuditService(session, settings).list(
        context.user.id,
        server_id,
        limit=limit,
        cursor=cursor,
        filters=AuditFilters(
            action=action,
            actor_id=actor_id,
            target_type=target_type,
            target_id=target_id,
            after=after,
            before=before,
        ),
    )


@router.patch(
    "/servers/{server_id}",
    response_model=ServerResponse,
    tags=["servers"],
    responses=ERRORS,
    operation_id="serversUpdate",
)
async def update_server(
    server_id: UUID,
    payload: ServerUpdate,
    context: AuthDependency,
    session: SessionDependency,
    request_id: RequestIdDependency,
) -> ServerResponse:
    return await ServerService(session).update(context, server_id, payload, request_id)


@router.delete(
    "/servers/{server_id}",
    status_code=status.HTTP_204_NO_CONTENT,
    tags=["servers"],
    responses=ERRORS,
    operation_id="serversDelete",
)
async def delete_server(
    server_id: UUID,
    context: AuthDependency,
    session: SessionDependency,
    request_id: RequestIdDependency,
) -> Response:
    await ServerService(session).delete(context, server_id, request_id)
    return Response(status_code=status.HTTP_204_NO_CONTENT)


@router.get(
    "/servers/{server_id}/members",
    response_model=ServerMembersResponse,
    tags=["server-members"],
    responses=ERRORS,
    operation_id="serverMembersList",
)
async def list_server_members(
    server_id: UUID, context: AuthDependency, session: SessionDependency
) -> ServerMembersResponse:
    return ServerMembersResponse(
        items=await ServerService(session).list_members(context.user.id, server_id)
    )


@router.get(
    "/servers/{server_id}/members/page",
    response_model=ServerMembersPage,
    tags=["server-members"],
    responses={**ERRORS, 400: {"model": ErrorEnvelope, "description": "Invalid member cursor"}},
    operation_id="serverMembersPage",
)
async def page_server_members(
    server_id: UUID,
    context: AuthDependency,
    session: SessionDependency,
    settings: SettingsDependency,
    limit: Annotated[int, Query(ge=1, le=100)] = 50,
    cursor: Annotated[str | None, Query(max_length=1024)] = None,
) -> ServerMembersPage:
    after = None
    if cursor is not None:
        payload = decode_cursor(cursor, settings)
        try:
            joined_at = datetime.fromisoformat(payload["member_joined_at"])
            if payload["member_server_id"] != str(server_id) or joined_at.tzinfo is None:
                raise ValueError("cursor does not identify this member list")
            after = (joined_at, UUID(payload["member_id"]))
        except (KeyError, ValueError) as exc:
            raise ApiError(400, "invalid_cursor", "Pagination cursor is invalid") from exc
    rows = await ServerService(session).list_members(
        context.user.id, server_id, after=after, fetch_limit=limit + 1
    )
    items = rows[:limit]
    next_cursor = None
    if len(rows) > limit:
        last = items[-1]
        next_cursor = encode_cursor(
            {
                "member_server_id": str(server_id),
                "member_joined_at": last.joined_at.isoformat(),
                "member_id": str(last.id),
            },
            settings,
        )
    return ServerMembersPage(items=items, next_cursor=next_cursor)


@router.patch(
    "/servers/{server_id}/members/{member_id}",
    response_model=ServerMemberResponse,
    tags=["server-members"],
    responses=ERRORS,
    operation_id="serverMembersUpdate",
)
async def update_server_member(
    server_id: UUID,
    member_id: UUID,
    payload: ServerMemberUpdate,
    context: AuthDependency,
    session: SessionDependency,
    livekit: LiveKitDependency,
    request_id: RequestIdDependency,
) -> ServerMemberResponse:
    return await ServerService(session, livekit).update_member(
        context, server_id, member_id, payload, request_id
    )


@router.delete(
    "/servers/{server_id}/members/{member_id}",
    status_code=status.HTTP_204_NO_CONTENT,
    tags=["server-members"],
    responses=ERRORS,
    operation_id="serverMembersRemove",
)
async def remove_server_member(
    server_id: UUID,
    member_id: UUID,
    context: AuthDependency,
    session: SessionDependency,
    livekit: LiveKitDependency,
    request_id: RequestIdDependency,
) -> Response:
    await ServerService(session, livekit).remove_member(context, server_id, member_id, request_id)
    return Response(status_code=status.HTTP_204_NO_CONTENT)


@router.post(
    "/servers/{server_id}/members/{member_id}/kick",
    status_code=status.HTTP_204_NO_CONTENT,
    tags=["moderation"],
    responses=ERRORS,
    operation_id="moderationKick",
    description=(
        "Remove an active member. Requires `KICK_MEMBERS`, a strictly higher role than the "
        "target (unless the caller owns the server) and never targets the owner or the caller."
    ),
)
async def kick_server_member(
    server_id: UUID,
    member_id: UUID,
    payload: MemberKickRequest,
    context: AuthDependency,
    session: SessionDependency,
    livekit: LiveKitDependency,
    request_id: RequestIdDependency,
) -> Response:
    await ModerationService(session, livekit).kick(
        context, server_id, member_id, payload.reason, request_id
    )
    return Response(status_code=status.HTTP_204_NO_CONTENT)


@router.post(
    "/servers/{server_id}/members/{member_id}/ban",
    status_code=status.HTTP_204_NO_CONTENT,
    tags=["moderation"],
    responses=ERRORS,
    operation_id="moderationBan",
    description=(
        "Persist a server ban for a current or former member, revoke access and block "
        "rejoining through any invitation. Requires `BAN_MEMBERS` and role hierarchy."
    ),
)
async def ban_server_member(
    server_id: UUID,
    member_id: UUID,
    payload: MemberBanRequest,
    context: AuthDependency,
    session: SessionDependency,
    livekit: LiveKitDependency,
    request_id: RequestIdDependency,
) -> Response:
    await ModerationService(session, livekit).ban(
        context, server_id, member_id, payload.reason, request_id
    )
    return Response(status_code=status.HTTP_204_NO_CONTENT)


@router.get(
    "/servers/{server_id}/bans",
    response_model=ServerBanPage,
    tags=["moderation"],
    responses={400: {"model": ErrorEnvelope, "description": "Invalid cursor"}, **ERRORS},
    operation_id="moderationBansList",
)
async def list_server_bans(
    server_id: UUID,
    context: AuthDependency,
    session: SessionDependency,
    settings: SettingsDependency,
    search: Annotated[str | None, Query(max_length=64)] = None,
    limit: Annotated[int, Query(ge=1, le=100)] = 50,
    cursor: Annotated[str | None, Query(max_length=2048)] = None,
) -> ServerBanPage:
    return await BanListService(session, settings).list(
        context.user.id, server_id, search=search, limit=limit, cursor=cursor
    )


@router.post(
    "/servers/{server_id}/bans/{user_id}/unban",
    status_code=status.HTTP_204_NO_CONTENT,
    tags=["moderation"],
    responses=ERRORS,
    operation_id="moderationUnban",
)
async def unban_server_user(
    server_id: UUID,
    user_id: UUID,
    payload: MemberUnbanRequest,
    context: AuthDependency,
    session: SessionDependency,
    request_id: RequestIdDependency,
) -> Response:
    await ModerationService(session).unban(context, server_id, user_id, payload.reason, request_id)
    return Response(status_code=status.HTTP_204_NO_CONTENT)


@router.put(
    "/servers/{server_id}/members/{member_id}/timeout",
    response_model=ServerMemberResponse,
    tags=["moderation"],
    responses=ERRORS,
    operation_id="moderationTimeoutSet",
    description=(
        "Restrict an active member to read-only access until server time plus the duration. "
        "Requires `MODERATE_MEMBERS` and role hierarchy; replaces any current timeout."
    ),
)
async def timeout_server_member(
    server_id: UUID,
    member_id: UUID,
    payload: MemberTimeoutRequest,
    context: AuthDependency,
    session: SessionDependency,
    livekit: LiveKitDependency,
    request_id: RequestIdDependency,
) -> ServerMemberResponse:
    return await ModerationService(session, livekit).set_timeout(
        context, server_id, member_id, payload.duration_seconds, payload.reason, request_id
    )


@router.delete(
    "/servers/{server_id}/members/{member_id}/timeout",
    response_model=ServerMemberResponse,
    tags=["moderation"],
    responses=ERRORS,
    operation_id="moderationTimeoutRemove",
    description="End a member's timeout early. Idempotent when no timeout is active.",
)
async def remove_server_member_timeout(
    server_id: UUID,
    member_id: UUID,
    context: AuthDependency,
    session: SessionDependency,
    request_id: RequestIdDependency,
    payload: Annotated[MemberTimeoutRemoveRequest | None, Body()] = None,
) -> ServerMemberResponse:
    return await ModerationService(session).remove_timeout(
        context, server_id, member_id, payload.reason if payload else None, request_id
    )


@router.get(
    "/servers/{server_id}/roles",
    response_model=RolesResponse,
    tags=["roles"],
    responses=ERRORS,
    operation_id="rolesList",
)
async def list_roles(
    server_id: UUID, context: AuthDependency, session: SessionDependency
) -> RolesResponse:
    return RolesResponse(items=await RoleService(session).list(context.user.id, server_id))


@router.post(
    "/servers/{server_id}/roles",
    response_model=RoleResponse,
    status_code=status.HTTP_201_CREATED,
    tags=["roles"],
    responses=ERRORS,
    operation_id="rolesCreate",
)
async def create_role(
    server_id: UUID,
    payload: RoleCreate,
    context: AuthDependency,
    session: SessionDependency,
    request_id: RequestIdDependency,
) -> RoleResponse:
    return await RoleService(session).create(context, server_id, payload, request_id)


@router.patch(
    "/roles/{role_id}",
    response_model=RoleResponse,
    tags=["roles"],
    responses=ERRORS,
    operation_id="rolesUpdate",
)
async def update_role(
    role_id: UUID,
    payload: RoleUpdate,
    context: AuthDependency,
    session: SessionDependency,
    request_id: RequestIdDependency,
) -> RoleResponse:
    return await RoleService(session).update(context, role_id, payload, request_id)


@router.delete(
    "/roles/{role_id}",
    status_code=status.HTTP_204_NO_CONTENT,
    tags=["roles"],
    responses=ERRORS,
    operation_id="rolesDelete",
)
async def delete_role(
    role_id: UUID,
    context: AuthDependency,
    session: SessionDependency,
    request_id: RequestIdDependency,
) -> Response:
    await RoleService(session).delete(context, role_id, request_id)
    return Response(status_code=status.HTTP_204_NO_CONTENT)


@router.put(
    "/servers/{server_id}/members/{member_id}/roles/{role_id}",
    status_code=status.HTTP_204_NO_CONTENT,
    tags=["roles"],
    responses=ERRORS,
    operation_id="rolesAssign",
)
async def assign_role(
    server_id: UUID,
    member_id: UUID,
    role_id: UUID,
    context: AuthDependency,
    session: SessionDependency,
    request_id: RequestIdDependency,
) -> Response:
    await RoleService(session).assign(context, server_id, member_id, role_id, request_id)
    return Response(status_code=status.HTTP_204_NO_CONTENT)


@router.delete(
    "/servers/{server_id}/members/{member_id}/roles/{role_id}",
    status_code=status.HTTP_204_NO_CONTENT,
    tags=["roles"],
    responses=ERRORS,
    operation_id="rolesUnassign",
)
async def unassign_role(
    server_id: UUID,
    member_id: UUID,
    role_id: UUID,
    context: AuthDependency,
    session: SessionDependency,
    request_id: RequestIdDependency,
) -> Response:
    await RoleService(session).unassign(context, server_id, member_id, role_id, request_id)
    return Response(status_code=status.HTTP_204_NO_CONTENT)


@router.get(
    "/servers/{server_id}/channels",
    response_model=ChannelsResponse,
    tags=["channels"],
    responses=ERRORS,
    operation_id="channelsList",
)
async def list_channels(
    server_id: UUID, context: AuthDependency, session: SessionDependency
) -> ChannelsResponse:
    return ChannelsResponse(items=await ChannelService(session).list(context.user.id, server_id))


@router.post(
    "/servers/{server_id}/channels",
    response_model=ChannelResponse,
    status_code=status.HTTP_201_CREATED,
    tags=["channels"],
    responses=ERRORS,
    operation_id="channelsCreate",
)
async def create_channel(
    server_id: UUID,
    payload: ChannelCreate,
    context: AuthDependency,
    session: SessionDependency,
    request_id: RequestIdDependency,
) -> ChannelResponse:
    return await ChannelService(session).create(context, server_id, payload, request_id)


@router.get(
    "/channels/{channel_id}",
    response_model=ChannelResponse,
    tags=["channels"],
    responses=ERRORS,
    operation_id="channelsGet",
)
async def get_channel(
    channel_id: UUID, context: AuthDependency, session: SessionDependency
) -> ChannelResponse:
    return await ChannelService(session).get(context.user.id, channel_id)


@router.patch(
    "/channels/{channel_id}",
    response_model=ChannelResponse,
    tags=["channels"],
    responses=ERRORS,
    operation_id="channelsUpdate",
)
async def update_channel(
    channel_id: UUID,
    payload: ChannelUpdate,
    context: AuthDependency,
    session: SessionDependency,
    request_id: RequestIdDependency,
) -> ChannelResponse:
    return await ChannelService(session).update(context, channel_id, payload, request_id)


@router.delete(
    "/channels/{channel_id}",
    status_code=status.HTTP_204_NO_CONTENT,
    tags=["channels"],
    responses=ERRORS,
    operation_id="channelsDelete",
)
async def delete_channel(
    channel_id: UUID,
    context: AuthDependency,
    session: SessionDependency,
    request_id: RequestIdDependency,
) -> Response:
    await ChannelService(session).delete(context, channel_id, request_id)
    return Response(status_code=status.HTTP_204_NO_CONTENT)


@router.put(
    "/channels/{channel_id}/permission-overrides/{target_type}/{target_id}",
    response_model=PermissionOverrideResponse,
    tags=["channels"],
    responses=ERRORS,
    operation_id="channelOverridesSet",
)
async def set_channel_override(
    channel_id: UUID,
    target_type: OverrideTargetType,
    target_id: UUID,
    payload: PermissionOverrideRequest,
    context: AuthDependency,
    session: SessionDependency,
    request_id: RequestIdDependency,
) -> PermissionOverrideResponse:
    return await ChannelService(session).set_override(
        context, channel_id, target_type, target_id, payload, request_id
    )


@router.delete(
    "/channels/{channel_id}/permission-overrides/{target_type}/{target_id}",
    status_code=status.HTTP_204_NO_CONTENT,
    tags=["channels"],
    responses=ERRORS,
    operation_id="channelOverridesDelete",
)
async def delete_channel_override(
    channel_id: UUID,
    target_type: OverrideTargetType,
    target_id: UUID,
    context: AuthDependency,
    session: SessionDependency,
    request_id: RequestIdDependency,
) -> Response:
    await ChannelService(session).delete_override(
        context, channel_id, target_type, target_id, request_id
    )
    return Response(status_code=status.HTTP_204_NO_CONTENT)


@router.post(
    "/servers/{server_id}/invites",
    response_model=InviteResponse,
    status_code=status.HTTP_201_CREATED,
    tags=["invites"],
    responses=INVITE_ERRORS,
    operation_id="invitesCreate",
)
async def create_invite(
    server_id: UUID,
    payload: InviteCreate,
    context: AuthDependency,
    session: SessionDependency,
    redis: RedisDependency,
    settings: SettingsDependency,
    request_id: RequestIdDependency,
) -> InviteResponse:
    return await InviteService(session).create(
        context, server_id, payload, request_id, redis=redis, settings=settings
    )


@router.get(
    "/servers/{server_id}/invites",
    response_model=InvitesResponse,
    tags=["invites"],
    responses=ERRORS,
    operation_id="invitesList",
)
async def list_invites(
    server_id: UUID, context: AuthDependency, session: SessionDependency
) -> InvitesResponse:
    return InvitesResponse(items=await InviteService(session).list(context, server_id))


@router.get(
    "/invites/{code}",
    response_model=InviteResponse,
    tags=["invites"],
    responses=INVITE_ERRORS,
    operation_id="invitesGet",
)
async def get_invite(
    code: str,
    context: AuthDependency,
    session: SessionDependency,
    redis: RedisDependency,
    settings: SettingsDependency,
) -> InviteResponse:
    return await InviteService(session).preview(
        context.user.id, code, redis=redis, settings=settings
    )


@router.post(
    "/invites/{code}/join",
    response_model=InviteJoinResponse,
    tags=["invites"],
    responses=INVITE_ERRORS,
    operation_id="invitesJoin",
)
async def join_invite(
    code: str,
    context: AuthDependency,
    session: SessionDependency,
    redis: RedisDependency,
    settings: SettingsDependency,
    request_id: RequestIdDependency,
) -> InviteJoinResponse:
    return await InviteService(session).join(
        context, code, request_id, redis=redis, settings=settings
    )


@router.delete(
    "/invites/{invite_id}",
    status_code=status.HTTP_204_NO_CONTENT,
    tags=["invites"],
    responses=ERRORS,
    operation_id="invitesDelete",
)
async def delete_invite(
    invite_id: UUID,
    context: AuthDependency,
    session: SessionDependency,
    request_id: RequestIdDependency,
) -> Response:
    await InviteService(session).revoke(context, invite_id, request_id)
    return Response(status_code=status.HTTP_204_NO_CONTENT)
