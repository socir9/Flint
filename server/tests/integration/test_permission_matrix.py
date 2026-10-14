from __future__ import annotations

from datetime import UTC, datetime
from uuid import UUID

import pytest
from fastapi.testclient import TestClient
from sqlalchemy import select

from orbitchat.config import Settings
from orbitchat.core.errors import ApiError
from orbitchat.core.ids import uuid7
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
from orbitchat.db.session import Database
from orbitchat.permissions.service import (
    evaluate_permissions,
    require_permission,
    users_with_permission,
)
from tests.helpers import authorization, register

pytestmark = pytest.mark.integration


async def test_complete_permission_override_matrix_and_fail_closed_invariants(
    api_client: TestClient, integration_settings: Settings
) -> None:
    owner_token, _, _ = register(api_client, "owner")
    bob_token, _, _ = register(api_client, "bob")
    owner_headers = authorization(owner_token)
    bob_headers = authorization(bob_token)
    owner_id = UUID(api_client.get("/api/v1/users/me", headers=owner_headers).json()["id"])
    bob_id = UUID(api_client.get("/api/v1/users/me", headers=bob_headers).json()["id"])
    server = api_client.post(
        "/api/v1/servers", headers=owner_headers, json={"name": "Permissions"}
    ).json()
    server_id = UUID(server["id"])
    channel = api_client.post(
        f"/api/v1/servers/{server_id}/channels",
        headers=owner_headers,
        json={"type": "text", "name": "matrix"},
    ).json()
    other_server = api_client.post(
        "/api/v1/servers", headers=owner_headers, json={"name": "Other"}
    ).json()
    other_channel = api_client.post(
        f"/api/v1/servers/{other_server['id']}/channels",
        headers=owner_headers,
        json={"type": "text", "name": "other"},
    ).json()
    invite = api_client.post(
        f"/api/v1/servers/{server_id}/invites", headers=owner_headers, json={}
    ).json()
    assert (
        api_client.post(f"/api/v1/invites/{invite['code']}/join", headers=bob_headers).status_code
        == 200
    )

    database = Database(integration_settings)
    try:
        async with database.sessions() as session:
            server_row = await session.get(CommunityServer, server_id)
            channel_row = await session.get(Channel, channel["id"])
            other_channel_row = await session.get(Channel, other_channel["id"])
            member = await session.scalar(
                select(ServerMember).where(
                    ServerMember.server_id == server_id, ServerMember.user_id == bob_id
                )
            )
            everyone = await session.scalar(
                select(ServerRole).where(
                    ServerRole.server_id == server_id,
                    ServerRole.managed.is_(True),
                )
            )
            assert server_row is not None
            assert channel_row is not None
            assert other_channel_row is not None
            assert member is not None
            assert everyone is not None
            now = datetime.now(UTC)
            assigned = ServerRole(
                server_id=server_row.id,
                name="Assigned",
                position=1,
                permissions=0,
                managed=False,
                created_at=now,
                updated_at=now,
            )
            session.add(assigned)
            await session.flush()
            session.add(ServerMemberRole(member_id=member.id, role_id=assigned.id, assigned_at=now))
            session.add_all(
                [
                    ChannelPermissionOverride(
                        channel_id=channel_row.id,
                        target_type=OverrideTargetType.ROLE,
                        target_id=everyone.id,
                        allow_permissions=int(Permission.STREAM),
                        deny_permissions=int(Permission.VIEW_CHANNEL | Permission.CONNECT),
                    ),
                    ChannelPermissionOverride(
                        channel_id=channel_row.id,
                        target_type=OverrideTargetType.ROLE,
                        target_id=assigned.id,
                        allow_permissions=int(Permission.VIEW_CHANNEL),
                        deny_permissions=int(Permission.SEND_MESSAGES),
                    ),
                    ChannelPermissionOverride(
                        channel_id=channel_row.id,
                        target_type=OverrideTargetType.MEMBER,
                        target_id=member.id,
                        allow_permissions=int(Permission.SEND_MESSAGES),
                        deny_permissions=int(Permission.CONNECT | Permission.STREAM),
                    ),
                    ChannelPermissionOverride(
                        channel_id=channel_row.id,
                        target_type=OverrideTargetType.ROLE,
                        target_id=uuid7(),
                        allow_permissions=int(Permission.ADMINISTRATOR),
                        deny_permissions=0,
                    ),
                    ChannelPermissionOverride(
                        channel_id=channel_row.id,
                        target_type=OverrideTargetType.MEMBER,
                        target_id=uuid7(),
                        allow_permissions=int(Permission.ADMINISTRATOR),
                        deny_permissions=0,
                    ),
                ]
            )
            await session.flush()

            permissions = await evaluate_permissions(
                session, server_id=server_row.id, user_id=bob_id, channel=channel_row
            )
            assert permissions.has(Permission.VIEW_CHANNEL)
            assert permissions.has(Permission.SEND_MESSAGES)
            assert not permissions.has(Permission.CONNECT)
            assert not permissions.has(Permission.STREAM)
            assert permissions.highest_role_position == 1
            assert permissions.role_ids == frozenset({everyone.id, assigned.id})
            assert await users_with_permission(
                session,
                server_id=server_id,
                channel=channel_row,
                permission=Permission.SEND_MESSAGES,
            ) == {owner_id, bob_id}

            with pytest.raises(ApiError) as mismatch:
                await evaluate_permissions(
                    session,
                    server_id=server_row.id,
                    user_id=bob_id,
                    channel=other_channel_row,
                )
            assert mismatch.value.code == "channel_not_found"
            with pytest.raises(ApiError) as missing_server:
                await evaluate_permissions(session, server_id=uuid7(), user_id=bob_id)
            assert missing_server.value.code == "server_not_found"
            with pytest.raises(ApiError) as missing_member:
                await evaluate_permissions(
                    session, server_id=UUID(other_server["id"]), user_id=bob_id
                )
            assert missing_member.value.code == "server_not_found"
            with pytest.raises(ApiError) as denied:
                await require_permission(
                    session,
                    server_id=server_row.id,
                    user_id=bob_id,
                    permission=Permission.MANAGE_SERVER,
                )
            assert denied.value.code == "permission_denied"
            managers = await users_with_permission(
                session,
                server_id=server_row.id,
                permission=Permission.MANAGE_SERVER,
            )
            assert managers == {owner_id}

            admin = ServerRole(
                server_id=server_row.id,
                name="Administrator",
                position=2,
                permissions=int(Permission.ADMINISTRATOR),
                managed=False,
                created_at=now,
                updated_at=now,
            )
            session.add(admin)
            await session.flush()
            session.add(ServerMemberRole(member_id=member.id, role_id=admin.id, assigned_at=now))
            channel_row.is_private = True
            await session.flush()
            admin_permissions = await evaluate_permissions(
                session, server_id=server_row.id, user_id=bob_id, channel=channel_row
            )
            assert admin_permissions.permissions == ALL_PERMISSIONS
            owner_permissions = await evaluate_permissions(
                session, server_id=server_row.id, user_id=owner_id, channel=channel_row
            )
            assert owner_permissions.permissions == ALL_PERMISSIONS
            member.timeout_until = datetime.now(UTC).replace(year=2099)
            await session.flush()
            assert await users_with_permission(
                session,
                server_id=server_id,
                channel=channel_row,
                permission=Permission.SEND_MESSAGES,
            ) == {owner_id}
            member.state = MembershipState.BANNED
            await session.flush()
            assert await users_with_permission(
                session,
                server_id=server_id,
                channel=channel_row,
                permission=Permission.VIEW_CHANNEL,
            ) == {owner_id}
            member.state = MembershipState.ACTIVE
            member.timeout_until = None
            await session.flush()

            await session.delete(everyone)
            await session.flush()
            with pytest.raises(ApiError) as invalid:
                await evaluate_permissions(
                    session, server_id=server_row.id, user_id=bob_id, channel=channel_row
                )
            assert invalid.value.code == "permission_configuration_invalid"
    finally:
        await database.close()
