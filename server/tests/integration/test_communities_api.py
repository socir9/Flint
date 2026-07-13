from __future__ import annotations

from concurrent.futures import ThreadPoolExecutor
from datetime import UTC, datetime, timedelta

import pytest
from fastapi.testclient import TestClient
from sqlalchemy import select

from orbitchat.app import create_app
from orbitchat.config import Settings
from orbitchat.db.models import Invite, Permission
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
    assert (
        api_client.delete(f"/api/v1/invites/{fresh['id']}", headers=owner_headers).status_code
        == 204
    )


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
