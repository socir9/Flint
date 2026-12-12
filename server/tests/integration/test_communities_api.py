from __future__ import annotations

import asyncio
from concurrent.futures import ThreadPoolExecutor
from datetime import UTC, datetime, timedelta
from typing import Any
from uuid import UUID, uuid4

import pytest
from fastapi.testclient import TestClient
from sqlalchemy import delete, select
from sqlalchemy.ext.asyncio import AsyncSession

from orbitchat.app import create_app
from orbitchat.config import Settings
from orbitchat.db.models import (
    Invite,
    OutboxEvent,
    Permission,
    ServerMember,
    ServerRole,
)
from orbitchat.db.session import Database
from tests.helpers import authorization, register

pytestmark = pytest.mark.integration


def _account(client: TestClient, username: str) -> tuple[str, str]:
    token, _, _ = register(client, username)
    user_id = client.get("/api/v1/users/me", headers=authorization(token)).json()["id"]
    return token, user_id


def _server(client: TestClient, token: str, name: str = "Orbital Station") -> dict[str, object]:
    response = client.post(
        "/api/v1/servers",
        headers=authorization(token),
        json={"name": name, "description": "A test community"},
    )
    assert response.status_code == 201, response.text
    return response.json()


def test_concurrent_different_invites_create_one_membership(
    api_client: TestClient, monkeypatch: pytest.MonkeyPatch
) -> None:
    owner_token, _ = _account(api_client, "invite_owner")
    member_token, _ = _account(api_client, "invite_member")
    owner_headers = authorization(owner_token)
    server_id = str(_server(api_client, owner_token)["id"])
    invites = [
        api_client.post(
            f"/api/v1/servers/{server_id}/invites", headers=owner_headers, json={}
        ).json()
        for _ in range(2)
    ]
    original_scalar = AsyncSession.scalar
    both_missing = asyncio.Event()
    missing_reads = 0

    async def synchronized_scalar(
        session: AsyncSession, statement: Any, *args: Any, **kwargs: Any
    ) -> Any:
        nonlocal missing_reads
        result = await original_scalar(session, statement, *args, **kwargs)
        columns = getattr(statement, "column_descriptions", [])
        if result is None and columns and columns[0].get("entity") is ServerMember:
            missing_reads += 1
            if missing_reads == 2:
                both_missing.set()
            await asyncio.wait_for(both_missing.wait(), timeout=5)
        return result

    monkeypatch.setattr(AsyncSession, "scalar", synchronized_scalar)
    with ThreadPoolExecutor(max_workers=2) as executor:
        results = list(
            executor.map(
                lambda invite: api_client.post(
                    f"/api/v1/invites/{invite['code']}/join", headers=authorization(member_token)
                ),
                invites,
            )
        )
    assert missing_reads == 2, "both requests must observe the missing membership"
    assert [response.status_code for response in results] == [200, 200]
    assert results[0].json()["member"]["id"] == results[1].json()["member"]["id"]
    listed = api_client.get(f"/api/v1/servers/{server_id}/invites", headers=owner_headers)
    assert sorted(invite["uses"] for invite in listed.json()["items"]) == [0, 1]
    members = api_client.get(f"/api/v1/servers/{server_id}/members", headers=owner_headers)
    assert len(members.json()["items"]) == 2


def test_server_membership_invite_and_owner_boundaries(api_client: TestClient) -> None:
    owner_token, owner_id = _account(api_client, "owner")
    bob_token, _ = _account(api_client, "bob")
    owner_headers = authorization(owner_token)
    bob_headers = authorization(bob_token)
    server = _server(api_client, owner_token)
    server_id = str(server["id"])

    assert (
        api_client.get("/api/v1/servers", headers=owner_headers).json()["items"][0]["id"]
        == server_id
    )
    roles = api_client.get(f"/api/v1/servers/{server_id}/roles", headers=owner_headers)
    assert roles.status_code == 200
    assert roles.json()["items"][0]["name"] == "@everyone"
    assert roles.json()["items"][0]["managed"] is True

    channel = api_client.post(
        f"/api/v1/servers/{server_id}/channels",
        headers=owner_headers,
        json={"type": "text", "name": "general", "topic": "Welcome"},
    )
    assert channel.status_code == 201, channel.text
    invite = api_client.post(
        f"/api/v1/servers/{server_id}/invites",
        headers=owner_headers,
        json={"channel_id": channel.json()["id"], "max_uses": 5},
    )
    assert invite.status_code == 201, invite.text
    code = invite.json()["code"]
    assert api_client.get(f"/api/v1/invites/{code}", headers=bob_headers).status_code == 200
    joined = api_client.post(f"/api/v1/invites/{code}/join", headers=bob_headers)
    assert joined.status_code == 200, joined.text
    bob_member_id = joined.json()["member"]["id"]

    members = api_client.get(f"/api/v1/servers/{server_id}/members", headers=owner_headers)
    assert {item["user"]["id"] for item in members.json()["items"]} == {
        owner_id,
        joined.json()["member"]["user"]["id"],
    }
    nickname = api_client.patch(
        f"/api/v1/servers/{server_id}/members/{bob_member_id}",
        headers=bob_headers,
        json={"nickname": "Flight Engineer"},
    )
    assert nickname.status_code == 200
    assert nickname.json()["nickname"] == "Flight Engineer"
    assert (
        api_client.patch(
            f"/api/v1/servers/{server_id}", headers=bob_headers, json={"name": "Hijacked"}
        ).status_code
        == 403
    )
    # Default members may invite but cannot enumerate every active invite code.
    assert (
        api_client.post(
            f"/api/v1/servers/{server_id}/invites", headers=bob_headers, json={}
        ).status_code
        == 201
    )
    assert (
        api_client.get(f"/api/v1/servers/{server_id}/invites", headers=bob_headers).status_code
        == 403
    )

    updated = api_client.patch(
        f"/api/v1/servers/{server_id}",
        headers=owner_headers,
        json={"name": "Renamed Station", "description": None},
    )
    assert updated.status_code == 200
    assert updated.json()["name"] == "Renamed Station"
    assert updated.json()["description"] is None
    assert api_client.delete(f"/api/v1/servers/{server_id}", headers=bob_headers).status_code == 404

    assert (
        api_client.delete(
            f"/api/v1/servers/{server_id}/members/{bob_member_id}", headers=bob_headers
        ).status_code
        == 204
    )
    assert api_client.get(f"/api/v1/servers/{server_id}", headers=bob_headers).status_code == 404
    rejoined = api_client.post(f"/api/v1/invites/{code}/join", headers=bob_headers)
    assert rejoined.status_code == 200
    assert rejoined.json()["member"]["id"] == bob_member_id
    owner_member_id = next(
        item["id"]
        for item in api_client.get(
            f"/api/v1/servers/{server_id}/members", headers=owner_headers
        ).json()["items"]
        if item["user"]["id"] == owner_id
    )
    assert (
        api_client.delete(
            f"/api/v1/servers/{server_id}/members/{owner_member_id}", headers=owner_headers
        ).status_code
        == 409
    )
    assert (
        api_client.delete(f"/api/v1/servers/{server_id}", headers=owner_headers).status_code == 204
    )
    assert api_client.get(f"/api/v1/servers/{server_id}", headers=owner_headers).status_code == 404


def test_role_hierarchy_channel_visibility_and_overrides(api_client: TestClient) -> None:
    owner_token, _ = _account(api_client, "owner")
    bob_token, _ = _account(api_client, "bob")
    owner_headers = authorization(owner_token)
    bob_headers = authorization(bob_token)
    server_id = str(_server(api_client, owner_token)["id"])
    invite = api_client.post(
        f"/api/v1/servers/{server_id}/invites", headers=owner_headers, json={}
    ).json()
    joined = api_client.post(f"/api/v1/invites/{invite['code']}/join", headers=bob_headers).json()
    bob_member_id = joined["member"]["id"]
    owner_capabilities = api_client.get(
        f"/api/v1/servers/{server_id}/capabilities", headers=owner_headers
    )
    bob_capabilities = api_client.get(
        f"/api/v1/servers/{server_id}/capabilities", headers=bob_headers
    )
    assert owner_capabilities.json()["manage_roles"] is True
    assert bob_capabilities.json()["manage_roles"] is False

    manager_permissions = int(
        Permission.VIEW_CHANNEL | Permission.MANAGE_CHANNELS | Permission.MANAGE_ROLES
    )
    manager = api_client.post(
        f"/api/v1/servers/{server_id}/roles",
        headers=owner_headers,
        json={"name": "Manager", "permissions": manager_permissions},
    )
    assert manager.status_code == 201, manager.text
    manager_id = manager.json()["id"]
    lower = api_client.post(
        f"/api/v1/servers/{server_id}/roles",
        headers=owner_headers,
        json={"name": "Lower", "permissions": int(Permission.VIEW_CHANNEL)},
    )
    assert lower.status_code == 201
    lower_id = lower.json()["id"]
    assert (
        api_client.put(
            f"/api/v1/servers/{server_id}/members/{bob_member_id}/roles/{manager_id}",
            headers=owner_headers,
        ).status_code
        == 204
    )
    delegated_capabilities = api_client.get(
        f"/api/v1/servers/{server_id}/capabilities", headers=bob_headers
    )
    assert delegated_capabilities.json()["manage_roles"] is True

    created_by_bob = api_client.post(
        f"/api/v1/servers/{server_id}/channels",
        headers=bob_headers,
        json={"type": "text", "name": "managed"},
    )
    assert created_by_bob.status_code == 201, created_by_bob.text
    delegated = api_client.post(
        f"/api/v1/servers/{server_id}/roles",
        headers=bob_headers,
        json={"name": "Delegated", "permissions": int(Permission.VIEW_CHANNEL)},
    )
    assert delegated.status_code == 201, delegated.text
    role_items = api_client.get(f"/api/v1/servers/{server_id}/roles", headers=owner_headers).json()[
        "items"
    ]
    assert (
        next(item for item in role_items if item["id"] == manager_id)["position"]
        > delegated.json()["position"]
    )
    assert (
        api_client.post(
            f"/api/v1/servers/{server_id}/roles",
            headers=bob_headers,
            json={"name": "Escalation", "permissions": int(Permission.MANAGE_SERVER)},
        ).status_code
        == 403
    )
    assert (
        api_client.patch(
            f"/api/v1/roles/{manager_id}", headers=bob_headers, json={"name": "Escalated"}
        ).status_code
        == 403
    )

    category = api_client.post(
        f"/api/v1/servers/{server_id}/channels",
        headers=owner_headers,
        json={"type": "category", "name": "Private", "position": 0},
    )
    assert category.status_code == 201
    private = api_client.post(
        f"/api/v1/servers/{server_id}/channels",
        headers=owner_headers,
        json={
            "type": "voice",
            "name": "briefing",
            "category_id": category.json()["id"],
            "is_private": True,
            "media_settings": {"max_participants": 12, "bitrate_kbps": 64},
        },
    )
    assert private.status_code == 201, private.text
    private_id = private.json()["id"]
    bob_channels = api_client.get(
        f"/api/v1/servers/{server_id}/channels", headers=bob_headers
    ).json()["items"]
    assert private_id not in {item["id"] for item in bob_channels}

    visible = api_client.put(
        f"/api/v1/channels/{private_id}/permission-overrides/member/{bob_member_id}",
        headers=owner_headers,
        json={"allow_permissions": int(Permission.VIEW_CHANNEL | Permission.CONNECT)},
    )
    assert visible.status_code == 200, visible.text
    assert api_client.get(f"/api/v1/channels/{private_id}", headers=bob_headers).status_code == 200
    hidden = api_client.put(
        f"/api/v1/channels/{private_id}/permission-overrides/member/{bob_member_id}",
        headers=owner_headers,
        json={"deny_permissions": int(Permission.VIEW_CHANNEL)},
    )
    assert hidden.status_code == 200
    assert api_client.get(f"/api/v1/channels/{private_id}", headers=bob_headers).status_code == 404
    assert (
        api_client.delete(
            f"/api/v1/channels/{private_id}/permission-overrides/member/{bob_member_id}",
            headers=owner_headers,
        ).status_code
        == 204
    )

    # Moving a role keeps positions unique and managed roles remain immutable.
    moved = api_client.patch(
        f"/api/v1/roles/{lower_id}", headers=owner_headers, json={"position": 1}
    )
    assert moved.status_code == 200, moved.text
    positions = [
        item["position"]
        for item in api_client.get(
            f"/api/v1/servers/{server_id}/roles", headers=owner_headers
        ).json()["items"]
    ]
    assert positions == sorted(set(positions))
    everyone_id = api_client.get(
        f"/api/v1/servers/{server_id}/roles", headers=owner_headers
    ).json()["items"][0]["id"]
    assert (
        api_client.patch(
            f"/api/v1/roles/{everyone_id}", headers=owner_headers, json={"name": "Nope"}
        ).status_code
        == 409
    )

    assert (
        api_client.delete(
            f"/api/v1/servers/{server_id}/members/{bob_member_id}/roles/{manager_id}",
            headers=owner_headers,
        ).status_code
        == 204
    )
    assert (
        api_client.post(
            f"/api/v1/servers/{server_id}/channels",
            headers=bob_headers,
            json={"type": "text", "name": "denied"},
        ).status_code
        == 403
    )
    assert api_client.delete(f"/api/v1/roles/{lower_id}", headers=owner_headers).status_code == 204


async def test_invite_limit_expiry_ban_and_block_restrictions(
    api_client: TestClient, integration_settings: Settings
) -> None:
    owner_token, owner_id = _account(api_client, "owner")
    bob_token, bob_id = _account(api_client, "bob")
    carol_token, carol_id = _account(api_client, "carol")
    owner_headers = authorization(owner_token)
    bob_headers = authorization(bob_token)
    carol_headers = authorization(carol_token)
    server_id = str(_server(api_client, owner_token)["id"])
    limited = api_client.post(
        f"/api/v1/servers/{server_id}/invites",
        headers=owner_headers,
        json={"max_uses": 1},
    ).json()

    def join(headers: dict[str, str]) -> int:
        return api_client.post(
            f"/api/v1/invites/{limited['code']}/join", headers=headers
        ).status_code

    with ThreadPoolExecutor(max_workers=2) as executor:
        statuses = list(executor.map(join, [bob_headers, carol_headers]))
    assert sorted(statuses) == [200, 404]
    winner_headers, winner_id = (
        (bob_headers, bob_id) if statuses[0] == 200 else (carol_headers, carol_id)
    )
    loser_headers = carol_headers if statuses[0] == 200 else bob_headers

    members = api_client.get(f"/api/v1/servers/{server_id}/members", headers=owner_headers).json()[
        "items"
    ]
    winner_member = next(item for item in members if item["user"]["id"] == winner_id)
    banned = api_client.patch(
        f"/api/v1/servers/{server_id}/members/{winner_member['id']}",
        headers=owner_headers,
        json={"state": "banned"},
    )
    assert banned.status_code == 200, banned.text
    fresh = api_client.post(
        f"/api/v1/servers/{server_id}/invites", headers=owner_headers, json={}
    ).json()
    assert (
        api_client.post(f"/api/v1/invites/{fresh['code']}/join", headers=winner_headers).status_code
        == 403
    )

    expiring = api_client.post(
        f"/api/v1/servers/{server_id}/invites", headers=owner_headers, json={}
    ).json()
    database = Database(integration_settings)
    try:
        async with database.sessions() as session:
            invite = await session.scalar(select(Invite).where(Invite.id == expiring["id"]))
            assert invite is not None
            assert invite.created_at < datetime.now(UTC)
            invite.expires_at = invite.created_at + timedelta(microseconds=1)
            await session.commit()
    finally:
        await database.close()
    assert (
        api_client.get(f"/api/v1/invites/{expiring['code']}", headers=loser_headers).status_code
        == 404
    )

    assert api_client.post(f"/api/v1/blocks/{owner_id}", headers=loser_headers).status_code == 204
    hidden = api_client.get(f"/api/v1/invites/{fresh['code']}", headers=loser_headers)
    assert hidden.status_code == 404
    blocked_join = api_client.post(f"/api/v1/invites/{fresh['code']}/join", headers=loser_headers)
    assert blocked_join.status_code == 404
    assert blocked_join.json()["error"]["code"] == "invite_not_found"
    assert (
        api_client.delete(f"/api/v1/invites/{fresh['id']}", headers=owner_headers).status_code
        == 204
    )


async def test_role_permission_edits_enforce_subset_hierarchy_idor_and_realtime(
    api_client: TestClient, integration_settings: Settings
) -> None:
    owner_token, owner_id = _account(api_client, "role_owner")
    manager_token, _ = _account(api_client, "role_manager")
    member_token, _ = _account(api_client, "role_member")
    foreign_owner_token, _ = _account(api_client, "role_foreign_owner")
    owner_headers = authorization(owner_token)
    manager_headers = authorization(manager_token)
    member_headers = authorization(member_token)
    foreign_owner_headers = authorization(foreign_owner_token)
    server_id = str(_server(api_client, owner_token)["id"])
    foreign_server_id = str(_server(api_client, foreign_owner_token, "Foreign server")["id"])
    invite = api_client.post(
        f"/api/v1/servers/{server_id}/invites", headers=owner_headers, json={}
    ).json()
    manager_join = api_client.post(
        f"/api/v1/invites/{invite['code']}/join", headers=manager_headers
    ).json()
    member_join = api_client.post(f"/api/v1/invites/{invite['code']}/join", headers=member_headers)
    assert member_join.status_code == 200

    lower = api_client.post(
        f"/api/v1/servers/{server_id}/roles",
        headers=owner_headers,
        json={"name": "Lower", "permissions": int(Permission.VIEW_CHANNEL)},
    )
    manager = api_client.post(
        f"/api/v1/servers/{server_id}/roles",
        headers=owner_headers,
        json={
            "name": "Manager",
            "permissions": int(
                Permission.VIEW_CHANNEL | Permission.SEND_MESSAGES | Permission.MANAGE_ROLES
            ),
        },
    )
    assert lower.status_code == manager.status_code == 201
    lower_id = lower.json()["id"]
    manager_id = manager.json()["id"]
    roles = api_client.get(f"/api/v1/servers/{server_id}/roles", headers=owner_headers).json()[
        "items"
    ]
    everyone_id = next(role["id"] for role in roles if role["managed"])
    assert (
        api_client.put(
            f"/api/v1/servers/{server_id}/members/{manager_join['member']['id']}/roles/{manager_id}",
            headers=owner_headers,
        ).status_code
        == 204
    )

    owner_permissions = int(Permission.VIEW_CHANNEL | Permission.SEND_MESSAGES)
    owner_edit = api_client.patch(
        f"/api/v1/roles/{lower_id}",
        headers=owner_headers,
        json={"permissions": owner_permissions},
    )
    assert owner_edit.status_code == 200
    assert owner_edit.json()["permissions"] == owner_permissions
    assert (
        api_client.get(f"/api/v1/servers/{server_id}/capabilities", headers=manager_headers).json()[
            "manage_roles"
        ]
        is True
    )

    delegated_edit = api_client.patch(
        f"/api/v1/roles/{lower_id}",
        headers=manager_headers,
        json={"permissions": int(Permission.VIEW_CHANNEL)},
    )
    assert delegated_edit.status_code == 200, delegated_edit.text
    assert delegated_edit.json()["permissions"] == int(Permission.VIEW_CHANNEL)
    persisted = api_client.get(f"/api/v1/servers/{server_id}/roles", headers=owner_headers).json()[
        "items"
    ]
    assert next(role for role in persisted if role["id"] == lower_id)["permissions"] == int(
        Permission.VIEW_CHANNEL
    )

    unauthorized = api_client.patch(
        f"/api/v1/roles/{lower_id}", headers=member_headers, json={"name": "No access"}
    )
    assert unauthorized.status_code == 403
    assert unauthorized.json()["error"]["code"] == "permission_denied"
    hierarchy = api_client.patch(
        f"/api/v1/roles/{manager_id}", headers=manager_headers, json={"name": "Self edit"}
    )
    assert hierarchy.status_code == 403
    assert hierarchy.json()["error"]["code"] == "role_hierarchy_denied"
    managed = api_client.patch(
        f"/api/v1/roles/{everyone_id}", headers=manager_headers, json={"name": "Everyone"}
    )
    assert managed.status_code == 409
    assert managed.json()["error"]["code"] == "managed_role"

    for escalation in (Permission.BAN_MEMBERS, Permission.ADMINISTRATOR):
        rejected = api_client.patch(
            f"/api/v1/roles/{lower_id}",
            headers=manager_headers,
            json={"permissions": int(Permission.VIEW_CHANNEL | escalation)},
        )
        assert rejected.status_code == 403
        assert rejected.json()["error"]["code"] == "permission_escalation_denied"

    foreign_role = api_client.post(
        f"/api/v1/servers/{foreign_server_id}/roles",
        headers=foreign_owner_headers,
        json={"name": "Foreign", "permissions": int(Permission.VIEW_CHANNEL)},
    ).json()
    foreign_edit = api_client.patch(
        f"/api/v1/roles/{foreign_role['id']}",
        headers=manager_headers,
        json={"name": "IDOR"},
    )
    assert foreign_edit.status_code == 404
    assert foreign_edit.json()["error"]["code"] == "server_not_found"

    database = Database(integration_settings)
    try:
        async with database.sessions() as session:
            events = list(
                await session.scalars(
                    select(OutboxEvent).where(
                        OutboxEvent.recipient_user_id == UUID(owner_id),
                        OutboxEvent.event_type == "role.updated",
                    )
                )
            )
            assert any(
                event.data["server_id"] == server_id and event.data["role_id"] == lower_id
                for event in events
            )
    finally:
        await database.close()


def test_channel_validation_and_unauthenticated_community_routes(api_client: TestClient) -> None:
    owner_token, _ = _account(api_client, "owner")
    headers = authorization(owner_token)
    server_id = str(_server(api_client, owner_token)["id"])
    invalid = api_client.post(
        f"/api/v1/servers/{server_id}/channels",
        headers=headers,
        json={
            "type": "category",
            "name": "nested",
            "category_id": "00000000-0000-0000-0000-000000000001",
        },
    )
    assert invalid.status_code == 422
    text_channel = api_client.post(
        f"/api/v1/servers/{server_id}/channels",
        headers=headers,
        json={"type": "text", "name": "text"},
    ).json()
    foreign_server_id = str(_server(api_client, owner_token, "Foreign server")["id"])
    foreign_category = api_client.post(
        f"/api/v1/servers/{foreign_server_id}/channels",
        headers=headers,
        json={"type": "category", "name": "Foreign category"},
    ).json()
    foreign_assignment = api_client.patch(
        f"/api/v1/channels/{text_channel['id']}",
        headers=headers,
        json={"category_id": foreign_category["id"]},
    )
    assert foreign_assignment.status_code == 422
    updated = api_client.patch(
        f"/api/v1/channels/{text_channel['id']}",
        headers=headers,
        json={"name": "renamed", "topic": "Updated topic", "position": 0},
    )
    assert updated.status_code == 200
    assert updated.json()["name"] == "renamed"
    wrong_category = api_client.post(
        f"/api/v1/servers/{server_id}/channels",
        headers=headers,
        json={"type": "text", "name": "wrong", "category_id": text_channel["id"]},
    )
    assert wrong_category.status_code == 422
    assert (
        api_client.patch(
            f"/api/v1/channels/{text_channel['id']}",
            headers=headers,
            json={"category_id": text_channel["id"]},
        ).status_code
        == 422
    )
    assert (
        api_client.delete(f"/api/v1/channels/{text_channel['id']}", headers=headers).status_code
        == 204
    )
    assert api_client.get("/api/v1/servers").status_code == 401
    assert api_client.get(f"/api/v1/servers/{server_id}/channels").status_code == 401


def test_category_delete_uncategorizes_children_and_requires_manage_channels(
    api_client: TestClient,
) -> None:
    owner_token, _ = _account(api_client, "category_owner")
    member_token, _ = _account(api_client, "category_member")
    owner_headers = authorization(owner_token)
    member_headers = authorization(member_token)
    server_id = str(_server(api_client, owner_token)["id"])
    invite = api_client.post(
        f"/api/v1/servers/{server_id}/invites", headers=owner_headers, json={}
    ).json()
    assert (
        api_client.post(
            f"/api/v1/invites/{invite['code']}/join", headers=member_headers
        ).status_code
        == 200
    )

    unauthorized_create = api_client.post(
        f"/api/v1/servers/{server_id}/channels",
        headers=member_headers,
        json={"type": "category", "name": "Unauthorized"},
    )
    assert unauthorized_create.status_code == 403

    category = api_client.post(
        f"/api/v1/servers/{server_id}/channels",
        headers=owner_headers,
        json={"type": "category", "name": "Voice"},
    )
    assert category.status_code == 201, category.text
    category_id = category.json()["id"]
    channel = api_client.post(
        f"/api/v1/servers/{server_id}/channels",
        headers=owner_headers,
        json={"type": "voice", "name": "Briefing", "category_id": category_id},
    )
    assert channel.status_code == 201, channel.text
    unauthorized_move = api_client.patch(
        f"/api/v1/channels/{channel.json()['id']}",
        headers=member_headers,
        json={"category_id": None, "position": 0},
    )
    assert unauthorized_move.status_code == 403
    canonical_child = next(
        item
        for item in api_client.get(
            f"/api/v1/servers/{server_id}/channels", headers=owner_headers
        ).json()["items"]
        if item["id"] == channel.json()["id"]
    )
    assert canonical_child["category_id"] == category_id
    assert canonical_child["position"] == channel.json()["position"]

    renamed = api_client.patch(
        f"/api/v1/channels/{category_id}",
        headers=owner_headers,
        json={"name": "Operations"},
    )
    assert renamed.status_code == 200
    assert renamed.json()["name"] == "Operations"
    assert (
        api_client.patch(
            f"/api/v1/channels/{category_id}",
            headers=member_headers,
            json={"name": "Unauthorized"},
        ).status_code
        == 403
    )
    assert (
        api_client.delete(f"/api/v1/channels/{category_id}", headers=member_headers).status_code
        == 403
    )

    foreign_server_id = str(_server(api_client, owner_token, "Foreign server")["id"])
    foreign_category = api_client.post(
        f"/api/v1/servers/{foreign_server_id}/channels",
        headers=owner_headers,
        json={"type": "category", "name": "Foreign category"},
    )
    assert foreign_category.status_code == 201, foreign_category.text
    foreign_category_id = foreign_category.json()["id"]
    foreign_rename = api_client.patch(
        f"/api/v1/channels/{foreign_category_id}",
        headers=member_headers,
        json={"name": "Unauthorized"},
    )
    assert foreign_rename.status_code == 404
    assert foreign_rename.json()["error"]["code"] == "server_not_found"
    foreign_delete = api_client.delete(
        f"/api/v1/channels/{foreign_category_id}", headers=member_headers
    )
    assert foreign_delete.status_code == 404
    assert foreign_delete.json()["error"]["code"] == "server_not_found"
    foreign_channels = api_client.get(
        f"/api/v1/servers/{foreign_server_id}/channels", headers=owner_headers
    ).json()["items"]
    assert any(
        item["id"] == foreign_category_id and item["name"] == "Foreign category"
        for item in foreign_channels
    )

    deleted = api_client.delete(f"/api/v1/channels/{category_id}", headers=owner_headers)
    assert deleted.status_code == 204
    remaining = api_client.get(
        f"/api/v1/servers/{server_id}/channels", headers=owner_headers
    ).json()["items"]
    by_id = {item["id"]: item for item in remaining}
    assert category_id not in by_id
    assert channel.json()["id"] in by_id
    assert by_id[channel.json()["id"]]["category_id"] is None


def test_channel_order_lock_serializes_concurrent_moves(api_client: TestClient) -> None:
    owner_token, _ = _account(api_client, "channel_order_owner")
    headers = authorization(owner_token)
    server_id = str(_server(api_client, owner_token)["id"])
    category_ids = [
        api_client.post(
            f"/api/v1/servers/{server_id}/channels",
            headers=headers,
            json={"type": "category", "name": name},
        ).json()["id"]
        for name in ("Voice", "Text")
    ]
    channel_ids = [
        api_client.post(
            f"/api/v1/servers/{server_id}/channels",
            headers=headers,
            json={"type": "text", "name": name, "category_id": category_ids[0]},
        ).json()["id"]
        for name in ("one", "two", "three")
    ]

    def patch_channel(channel_id: str, payload: dict[str, object]) -> tuple[int, str]:
        response = api_client.patch(f"/api/v1/channels/{channel_id}", headers=headers, json=payload)
        return response.status_code, response.text

    operations = [
        (channel_ids[0], {"category_id": category_ids[1], "position": 3}),
        (channel_ids[1], {"position": 1}),
        (category_ids[1], {"position": 0}),
    ]
    with ThreadPoolExecutor(max_workers=len(operations)) as executor:
        results = list(executor.map(lambda item: patch_channel(*item), operations))
    assert [status for status, _ in results] == [200] * len(operations), results

    channels = api_client.get(f"/api/v1/servers/{server_id}/channels", headers=headers).json()[
        "items"
    ]
    ordered = sorted(channels, key=lambda item: (item["position"], item["id"]))
    positions = [item["position"] for item in ordered]
    assert positions == list(range(len(channels)))
    assert len(positions) == len(set(positions))
    moved = next(item for item in channels if item["id"] == channel_ids[0])
    assert moved["category_id"] == category_ids[1]


def test_invite_join_abuse_is_rate_limited(integration_settings: Settings) -> None:
    settings = integration_settings.model_copy(
        update={"invite_rate_limit_attempts": 2, "invite_rate_limit_window_seconds": 60}
    )
    with TestClient(create_app(settings)) as client:
        owner_token, _ = _account(client, "owner")
        member_token, _ = _account(client, "member")
        server_id = str(_server(client, owner_token)["id"])
        invite = client.post(
            f"/api/v1/servers/{server_id}/invites",
            headers=authorization(owner_token),
            json={},
        )
        assert invite.status_code == 201
        join_url = f"/api/v1/invites/{invite.json()['code']}/join"
        member_headers = authorization(member_token)
        assert client.post(join_url, headers=member_headers).status_code == 200
        assert client.post(join_url, headers=member_headers).status_code == 200
        limited = client.post(join_url, headers=member_headers)
        assert limited.status_code == 429
        assert limited.json()["error"]["code"] == "invite_rate_limited"
        assert 1 <= int(limited.headers["Retry-After"]) <= 60


def test_channel_role_invite_mutations_and_validation_matrix(api_client: TestClient) -> None:
    owner_token, owner_id = _account(api_client, "owner")
    bob_token, _ = _account(api_client, "bob")
    owner_headers = authorization(owner_token)
    bob_headers = authorization(bob_token)
    server_id = str(_server(api_client, owner_token)["id"])
    invite = api_client.post(
        f"/api/v1/servers/{server_id}/invites", headers=owner_headers, json={}
    ).json()
    joined = api_client.post(f"/api/v1/invites/{invite['code']}/join", headers=bob_headers).json()
    bob_member_id = joined["member"]["id"]
    members = api_client.get(f"/api/v1/servers/{server_id}/members", headers=owner_headers).json()[
        "items"
    ]
    owner_member_id = next(item["id"] for item in members if item["user"]["id"] == owner_id)

    fetched = api_client.get(f"/api/v1/servers/{server_id}", headers=owner_headers)
    assert fetched.status_code == 200
    assert fetched.json()["id"] == server_id
    null_name = api_client.patch(
        f"/api/v1/servers/{server_id}", headers=owner_headers, json={"name": None}
    )
    assert null_name.status_code == 422
    assert null_name.json()["error"]["code"] == "validation_failed"
    description_only = api_client.patch(
        f"/api/v1/servers/{server_id}",
        headers=owner_headers,
        json={"description": "Description only"},
    )
    name_only = api_client.patch(
        f"/api/v1/servers/{server_id}",
        headers=owner_headers,
        json={"name": "Name only"},
    )
    assert description_only.status_code == name_only.status_code == 200
    assert description_only.json()["description"] == "Description only"
    assert name_only.json()["name"] == "Name only"

    missing_id = str(uuid4())
    missing_channel = api_client.get(f"/api/v1/channels/{missing_id}", headers=owner_headers)
    assert missing_channel.status_code == 404
    assert missing_channel.json()["error"]["code"] == "channel_not_found"
    invalid_invite_channel = api_client.post(
        f"/api/v1/servers/{server_id}/invites",
        headers=owner_headers,
        json={"channel_id": missing_id},
    )
    assert invalid_invite_channel.status_code == 404
    assert invalid_invite_channel.json()["error"]["code"] == "channel_not_found"
    listed_invites = api_client.get(f"/api/v1/servers/{server_id}/invites", headers=owner_headers)
    assert listed_invites.status_code == 200
    assert invite["id"] in {item["id"] for item in listed_invites.json()["items"]}

    category = api_client.post(
        f"/api/v1/servers/{server_id}/channels",
        headers=owner_headers,
        json={"type": "category", "name": "Group"},
    ).json()
    channels = [
        api_client.post(
            f"/api/v1/servers/{server_id}/channels",
            headers=owner_headers,
            json={"type": "text", "name": name},
        ).json()
        for name in ("one", "two", "three")
    ]
    categorized = api_client.patch(
        f"/api/v1/channels/{channels[0]['id']}",
        headers=owner_headers,
        json={"category_id": category["id"]},
    )
    assert categorized.status_code == 200
    assert categorized.json()["category_id"] == category["id"]
    for field in ("name", "is_private", "media_settings", "position"):
        rejected = api_client.patch(
            f"/api/v1/channels/{channels[0]['id']}",
            headers=owner_headers,
            json={field: None},
        )
        assert rejected.status_code == 422, (field, rejected.text)
        assert rejected.json()["error"]["code"] == "validation_failed"
    moved_down = api_client.patch(
        f"/api/v1/channels/{channels[0]['id']}",
        headers=owner_headers,
        json={"position": 99, "is_private": True, "media_settings": {}},
    )
    assert moved_down.status_code == 200
    assert moved_down.json()["is_private"] is True
    assert (
        api_client.delete(
            f"/api/v1/channels/{channels[1]['id']}", headers=owner_headers
        ).status_code
        == 204
    )
    remaining_positions = [
        item["position"]
        for item in api_client.get(
            f"/api/v1/servers/{server_id}/channels", headers=owner_headers
        ).json()["items"]
    ]
    assert remaining_positions == list(range(len(remaining_positions)))

    roles = api_client.get(f"/api/v1/servers/{server_id}/roles", headers=owner_headers).json()[
        "items"
    ]
    everyone_id = roles[0]["id"]
    role_one = api_client.post(
        f"/api/v1/servers/{server_id}/roles",
        headers=owner_headers,
        json={"name": "One", "permissions": int(Permission.VIEW_CHANNEL)},
    ).json()
    role_two = api_client.post(
        f"/api/v1/servers/{server_id}/roles",
        headers=owner_headers,
        json={"name": "Two", "permissions": int(Permission.VIEW_CHANNEL)},
    ).json()
    no_move = api_client.patch(
        f"/api/v1/roles/{role_one['id']}",
        headers=owner_headers,
        json={"position": role_one["position"]},
    )
    assert no_move.status_code == 200
    moved_role = api_client.patch(
        f"/api/v1/roles/{role_one['id']}",
        headers=owner_headers,
        json={"position": role_two["position"], "permissions": int(Permission.VIEW_CHANNEL)},
    )
    assert moved_role.status_code == 200
    renamed_role = api_client.patch(
        f"/api/v1/roles/{role_one['id']}",
        headers=owner_headers,
        json={"name": "Renamed role"},
    )
    assert renamed_role.status_code == 200
    assert renamed_role.json()["name"] == "Renamed role"
    for field in ("permissions", "name", "position"):
        rejected = api_client.patch(
            f"/api/v1/roles/{role_one['id']}",
            headers=owner_headers,
            json={field: None},
        )
        assert rejected.status_code == 422, (field, rejected.text)
        assert rejected.json()["error"]["code"] == "validation_failed"
    missing_role = api_client.patch(
        f"/api/v1/roles/{missing_id}", headers=owner_headers, json={"name": "Missing"}
    )
    assert missing_role.status_code == 404
    assert missing_role.json()["error"]["code"] == "role_not_found"
    managed_delete = api_client.delete(f"/api/v1/roles/{everyone_id}", headers=owner_headers)
    assert managed_delete.status_code == 409
    assert managed_delete.json()["error"]["code"] == "managed_role"
    managed_assignment = api_client.put(
        f"/api/v1/servers/{server_id}/members/{bob_member_id}/roles/{everyone_id}",
        headers=owner_headers,
    )
    assert managed_assignment.status_code == 409
    assert managed_assignment.json()["error"]["code"] == "managed_role"
    owner_assignment = api_client.put(
        f"/api/v1/servers/{server_id}/members/{owner_member_id}/roles/{role_two['id']}",
        headers=owner_headers,
    )
    assert owner_assignment.status_code == 403
    assert owner_assignment.json()["error"]["code"] == "owner_protected"
    missing_assignment = api_client.put(
        f"/api/v1/servers/{server_id}/members/{missing_id}/roles/{role_two['id']}",
        headers=owner_headers,
    )
    assert missing_assignment.status_code == 404
    assert missing_assignment.json()["error"]["code"] == "member_or_role_not_found"

    valid_role_override = api_client.put(
        f"/api/v1/channels/{channels[2]['id']}/permission-overrides/role/{everyone_id}",
        headers=owner_headers,
        json={"allow_permissions": int(Permission.VIEW_CHANNEL)},
    )
    assert valid_role_override.status_code == 200
    missing_override = api_client.put(
        f"/api/v1/channels/{channels[2]['id']}/permission-overrides/role/{missing_id}",
        headers=owner_headers,
        json={"allow_permissions": int(Permission.VIEW_CHANNEL)},
    )
    assert missing_override.status_code == 404
    assert missing_override.json()["error"]["code"] == "override_target_not_found"

    highest = api_client.post(
        f"/api/v1/servers/{server_id}/roles",
        headers=owner_headers,
        json={"name": "Disposable highest", "permissions": 0},
    ).json()
    assert (
        api_client.delete(f"/api/v1/roles/{highest['id']}", headers=owner_headers).status_code
        == 204
    )

    bob_invite = api_client.post(
        f"/api/v1/servers/{server_id}/invites", headers=bob_headers, json={}
    ).json()
    assert (
        api_client.delete(f"/api/v1/invites/{bob_invite['id']}", headers=owner_headers).status_code
        == 204
    )
    missing_invite = api_client.delete(f"/api/v1/invites/{missing_id}", headers=owner_headers)
    assert missing_invite.status_code == 404
    assert missing_invite.json()["error"]["code"] == "invite_not_found"


def test_member_hierarchy_state_and_reactivation_matrix(api_client: TestClient) -> None:
    owner_token, owner_id = _account(api_client, "owner")
    bob_token, bob_id = _account(api_client, "bob")
    carol_token, _ = _account(api_client, "carol")
    dave_token, _ = _account(api_client, "dave")
    owner_headers = authorization(owner_token)
    bob_headers = authorization(bob_token)
    server_id = str(_server(api_client, owner_token)["id"])

    def join(token: str) -> dict[str, object]:
        invite = api_client.post(
            f"/api/v1/servers/{server_id}/invites", headers=owner_headers, json={}
        ).json()
        return api_client.post(
            f"/api/v1/invites/{invite['code']}/join", headers=authorization(token)
        ).json()["member"]

    bob_member = join(bob_token)
    carol_member = join(carol_token)
    dave_member = join(dave_token)
    owner_member = next(
        item
        for item in api_client.get(
            f"/api/v1/servers/{server_id}/members", headers=owner_headers
        ).json()["items"]
        if item["user"]["id"] == owner_id
    )
    low = api_client.post(
        f"/api/v1/servers/{server_id}/roles",
        headers=owner_headers,
        json={"name": "Low", "permissions": int(Permission.VIEW_CHANNEL)},
    ).json()
    manager_permissions = int(
        Permission.VIEW_CHANNEL
        | Permission.MANAGE_ROLES
        | Permission.KICK_MEMBERS
        | Permission.BAN_MEMBERS
    )
    manager = api_client.post(
        f"/api/v1/servers/{server_id}/roles",
        headers=owner_headers,
        json={"name": "Manager", "permissions": manager_permissions},
    ).json()
    high = api_client.post(
        f"/api/v1/servers/{server_id}/roles",
        headers=owner_headers,
        json={"name": "High", "permissions": int(Permission.VIEW_CHANNEL)},
    ).json()
    for member_id, role_id in (
        (bob_member["id"], manager["id"]),
        (carol_member["id"], high["id"]),
    ):
        assert (
            api_client.put(
                f"/api/v1/servers/{server_id}/members/{member_id}/roles/{role_id}",
                headers=owner_headers,
            ).status_code
            == 204
        )

    allowed_assignment = api_client.put(
        f"/api/v1/servers/{server_id}/members/{dave_member['id']}/roles/{low['id']}",
        headers=bob_headers,
    )
    assert allowed_assignment.status_code == 204
    allowed_kick = api_client.delete(
        f"/api/v1/servers/{server_id}/members/{dave_member['id']}", headers=bob_headers
    )
    assert allowed_kick.status_code == 204

    denied_assignment = api_client.put(
        f"/api/v1/servers/{server_id}/members/{carol_member['id']}/roles/{low['id']}",
        headers=bob_headers,
    )
    assert denied_assignment.status_code == 403
    assert denied_assignment.json()["error"]["code"] == "role_hierarchy_denied"
    denied_kick = api_client.delete(
        f"/api/v1/servers/{server_id}/members/{carol_member['id']}", headers=bob_headers
    )
    assert denied_kick.status_code == 403
    assert denied_kick.json()["error"]["code"] == "role_hierarchy_denied"
    owner_protected = api_client.delete(
        f"/api/v1/servers/{server_id}/members/{owner_member['id']}", headers=bob_headers
    )
    assert owner_protected.status_code == 403
    assert owner_protected.json()["error"]["code"] == "owner_protected"
    nickname_denied = api_client.patch(
        f"/api/v1/servers/{server_id}/members/{carol_member['id']}",
        headers=bob_headers,
        json={"nickname": "Not allowed"},
    )
    assert nickname_denied.status_code == 403
    assert nickname_denied.json()["error"]["code"] == "permission_denied"

    missing_id = str(uuid4())
    missing_member = api_client.patch(
        f"/api/v1/servers/{server_id}/members/{missing_id}",
        headers=owner_headers,
        json={"nickname": "Missing"},
    )
    assert missing_member.status_code == 404
    assert missing_member.json()["error"]["code"] == "member_not_found"
    null_state = api_client.patch(
        f"/api/v1/servers/{server_id}/members/{bob_member['id']}",
        headers=owner_headers,
        json={"state": None},
    )
    assert null_state.status_code == 422
    assert null_state.json()["error"]["code"] == "validation_failed"
    self_state = api_client.patch(
        f"/api/v1/servers/{server_id}/members/{bob_member['id']}",
        headers=bob_headers,
        json={"state": "left"},
    )
    assert self_state.status_code == 409
    assert self_state.json()["error"]["code"] == "use_leave_endpoint"

    banned = api_client.patch(
        f"/api/v1/servers/{server_id}/members/{bob_member['id']}",
        headers=owner_headers,
        json={"state": "banned"},
    )
    reactivated = api_client.patch(
        f"/api/v1/servers/{server_id}/members/{bob_member['id']}",
        headers=owner_headers,
        json={"state": "active"},
    )
    assert banned.status_code == 200
    assert reactivated.status_code == 409
    assert reactivated.json()["error"]["code"] == "unban_requires_rejoin"
    assert api_client.get(f"/api/v1/servers/{server_id}", headers=bob_headers).status_code == 404
    unbanned = api_client.post(
        f"/api/v1/servers/{server_id}/bans/{bob_id}/unban", headers=owner_headers, json={}
    )
    assert unbanned.status_code == 204
    assert join(bob_token)["state"] == "active"
    assert (
        api_client.delete(
            f"/api/v1/servers/{server_id}/members/{bob_member['id']}", headers=owner_headers
        ).status_code
        == 204
    )


async def test_join_rolls_back_when_everyone_role_is_missing(
    api_client: TestClient, integration_settings: Settings
) -> None:
    owner_token, _ = _account(api_client, "owner")
    bob_token, bob_id = _account(api_client, "bob")
    owner_headers = authorization(owner_token)
    server_id = str(_server(api_client, owner_token)["id"])
    invite = api_client.post(
        f"/api/v1/servers/{server_id}/invites", headers=owner_headers, json={}
    ).json()
    database = Database(integration_settings)
    try:
        async with database.sessions() as session:
            await session.execute(
                delete(ServerRole).where(
                    ServerRole.server_id == UUID(server_id),
                    ServerRole.managed.is_(True),
                    ServerRole.position == 0,
                )
            )
            await session.commit()

        failed = api_client.post(
            f"/api/v1/invites/{invite['code']}/join", headers=authorization(bob_token)
        )
        assert failed.status_code == 500
        assert failed.json()["error"]["code"] == "permission_configuration_invalid"
        async with database.sessions() as session:
            member = await session.scalar(
                select(ServerMember).where(
                    ServerMember.server_id == UUID(server_id),
                    ServerMember.user_id == UUID(bob_id),
                )
            )
            stored_invite = await session.get(Invite, UUID(invite["id"]))
            assert member is None
            assert stored_invite is not None and stored_invite.uses == 0
    finally:
        await database.close()


def test_member_pages_preserve_legacy_snapshot_and_scope(api_client: TestClient) -> None:
    owner, _ = _account(api_client, "members.owner")
    peer, _ = _account(api_client, "members.peer")
    outsider, _ = _account(api_client, "members.outsider")
    headers = authorization(owner)
    server = _server(api_client, owner)["id"]
    other = _server(api_client, owner, "Other members")["id"]
    invite = api_client.post(f"/api/v1/servers/{server}/invites", headers=headers, json={})
    assert invite.status_code == 201
    joined = api_client.post(
        f"/api/v1/invites/{invite.json()['code']}/join", headers=authorization(peer)
    )
    assert joined.status_code == 200
    path = f"/api/v1/servers/{server}/members"
    legacy = api_client.get(path, headers=headers).json()
    assert set(legacy) == {"items"} and len(legacy["items"]) == 2

    first = api_client.get(path + "/page", headers=headers, params={"limit": 1})
    assert first.status_code == 200, first.text
    token = first.json()["next_cursor"]
    assert token
    second = api_client.get(path + "/page", headers=headers, params={"limit": 1, "cursor": token})
    assert second.status_code == 200
    assert second.json()["next_cursor"] is None
    assert first.json()["items"] + second.json()["items"] == legacy["items"]
    assert api_client.get(path + "/page", headers=authorization(outsider)).status_code in {403, 404}
    foreign = api_client.get(
        f"/api/v1/servers/{other}/members/page", headers=headers, params={"cursor": token}
    )
    assert foreign.status_code == 400
