from __future__ import annotations

import json
import time
from collections.abc import Iterator
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass, field
from datetime import UTC, datetime, timedelta
from typing import Any, cast
from uuid import UUID

import pytest
from fastapi.testclient import TestClient
from sqlalchemy import select, update
from starlette.testclient import WebSocketTestSession

from orbitchat.adapters.livekit import LiveKitAdapter
from orbitchat.app import create_app
from orbitchat.config import Settings
from orbitchat.core.ids import uuid7
from orbitchat.db.models import (
    AuditLog,
    MediaEviction,
    MediaResourceType,
    MediaRoomGrant,
    MembershipState,
    Message,
    MessageAttachment,
    Permission,
    ServerBan,
    ServerMember,
    StorageObject,
    UploadPurpose,
    UploadState,
)
from orbitchat.db.session import Database
from orbitchat.media.rooms import direct_call_room, participant_identity, voice_channel_room
from orbitchat.moderation.evictions import (
    MAX_EVICTION_BACKOFF_SECONDS,
    MAX_RECORDED_ATTEMPTS,
    VoiceEvictionWorker,
)
from tests.helpers import authorization, register
from tests.integration.test_media_api import _signed_webhook

pytestmark = pytest.mark.integration

MODERATOR_PERMISSIONS = int(
    Permission.VIEW_CHANNEL
    | Permission.SEND_MESSAGES
    | Permission.KICK_MEMBERS
    | Permission.BAN_MEMBERS
    | Permission.MODERATE_MEMBERS
    | Permission.MANAGE_MESSAGES
)
ROLE_BY_ACCOUNT = {"low": "Low", "mod": "Mod", "peer": "Mod", "admin": "Admin"}


@pytest.fixture
def realtime_client(integration_settings: Settings) -> Iterator[TestClient]:
    settings = integration_settings.model_copy(
        update={"realtime_publisher_enabled": True, "realtime_outbox_poll_seconds": 0.02}
    )
    with TestClient(create_app(settings)) as client:
        yield client


@dataclass
class Community:
    client: TestClient
    server_id: str
    channel_id: str
    voice_id: str
    invite_code: str
    tokens: dict[str, str] = field(default_factory=dict[str, str])
    users: dict[str, str] = field(default_factory=dict[str, str])
    members: dict[str, str] = field(default_factory=dict[str, str])
    roles: dict[str, str] = field(default_factory=dict[str, str])

    def headers(self, name: str) -> dict[str, str]:
        return authorization(self.tokens[name])

    def member_path(self, name: str, suffix: str = "") -> str:
        return f"/api/v1/servers/{self.server_id}/members/{self.members[name]}{suffix}"

    def post_message(self, name: str, content: str) -> str:
        response = self.client.post(
            f"/api/v1/channels/{self.channel_id}/messages",
            headers={**self.headers(name), "Idempotency-Key": str(uuid7())},
            json={"content": content},
        )
        assert response.status_code == 201, response.text
        return str(response.json()["id"])

    def join(self, name: str) -> Any:
        return self.client.post(
            f"/api/v1/invites/{self.invite_code}/join", headers=self.headers(name)
        )

    def restore(self, name: str) -> None:
        """Bring a kicked or banned account back with its original role."""
        member = self.client.get(
            f"/api/v1/servers/{self.server_id}/members", headers=self.headers("owner")
        ).json()["items"]
        if not any(item["id"] == self.members[name] for item in member):
            joined = self.join(name)
            if joined.status_code == 403:
                unbanned = self.client.post(
                    f"/api/v1/servers/{self.server_id}/bans/{self.users[name]}/unban",
                    headers=self.headers("owner"),
                    json={},
                )
                assert unbanned.status_code == 204, unbanned.text
                joined = self.join(name)
            assert joined.status_code == 200, joined.text
        role = ROLE_BY_ACCOUNT.get(name)
        if role is not None:
            assigned = self.client.put(
                self.member_path(name, f"/roles/{self.roles[role]}"), headers=self.headers("owner")
            )
            assert assigned.status_code == 204, assigned.text


def _account(client: TestClient, username: str) -> tuple[str, str]:
    token, _, _ = register(client, username)
    user_id = client.get("/api/v1/users/me", headers=authorization(token)).json()["id"]
    return token, str(user_id)


def _community(client: TestClient, names: tuple[str, ...] = tuple(ROLE_BY_ACCOUNT)) -> Community:
    owner_token, owner_id = _account(client, "owner")
    owner = authorization(owner_token)
    server = client.post("/api/v1/servers", headers=owner, json={"name": "Moderated"}).json()
    base = f"/api/v1/servers/{server['id']}"
    channel = client.post(base + "/channels", headers=owner, json={"type": "text", "name": "chat"})
    voice = client.post(base + "/channels", headers=owner, json={"type": "voice", "name": "room"})
    invite = client.post(base + "/invites", headers=owner, json={"max_uses": None}).json()
    community = Community(
        client=client,
        server_id=str(server["id"]),
        channel_id=str(channel.json()["id"]),
        voice_id=str(voice.json()["id"]),
        invite_code=str(invite["code"]),
    )
    community.tokens["owner"], community.users["owner"] = owner_token, owner_id
    for role_name, permissions in (
        ("Low", int(Permission.VIEW_CHANNEL | Permission.SEND_MESSAGES)),
        ("Mod", MODERATOR_PERMISSIONS),
        ("Admin", int(Permission.ADMINISTRATOR)),
    ):
        created = client.post(
            base + "/roles", headers=owner, json={"name": role_name, "permissions": permissions}
        )
        assert created.status_code == 201, created.text
        community.roles[role_name] = str(created.json()["id"])
    for name in (*names, "normal"):
        community.tokens[name], community.users[name] = _account(client, name)
        joined = community.join(name)
        assert joined.status_code == 200, joined.text
        community.members[name] = str(joined.json()["member"]["id"])
        community.restore(name)
    owner_member = next(
        item
        for item in client.get(base + "/members", headers=owner).json()["items"]
        if item["user"]["id"] == owner_id
    )
    community.members["owner"] = str(owner_member["id"])
    return community


def _moderate(community: Community, operation: str, actor: str, target: str) -> Any:
    client = community.client
    headers = community.headers(actor)
    if operation == "kick":
        return client.post(community.member_path(target, "/kick"), headers=headers, json={})
    if operation == "ban":
        return client.post(community.member_path(target, "/ban"), headers=headers, json={})
    if operation == "timeout":
        return client.put(
            community.member_path(target, "/timeout"),
            headers=headers,
            json={"duration_seconds": 600},
        )
    message_id = community.post_message(target, f"{operation} {actor} {target} {uuid7()}")
    return client.post(f"/api/v1/messages/{message_id}/moderator-delete", headers=headers, json={})


def _restore_after(community: Community, operation: str, target: str) -> None:
    if operation in {"kick", "ban"}:
        community.restore(target)
    elif operation == "timeout":
        removed = community.client.delete(
            community.member_path(target, "/timeout"), headers=community.headers("owner")
        )
        assert removed.status_code == 200 and removed.json()["timeout_until"] is None


DENIED = (
    ("normal", "low", 403, "permission_denied"),
    ("low", "normal", 403, "permission_denied"),
    ("normal", "owner", 403, "permission_denied"),
    ("mod", "peer", 403, "role_hierarchy_denied"),
    ("mod", "admin", 403, "role_hierarchy_denied"),
    ("mod", "owner", 403, "owner_protected"),
    ("admin", "owner", 403, "owner_protected"),
    ("mod", "mod", 422, "invalid_moderation_target"),
    ("admin", "admin", 422, "invalid_moderation_target"),
    ("owner", "owner", 422, "invalid_moderation_target"),
)
ALLOWED = (("mod", "low"), ("mod", "normal"), ("admin", "mod"), ("owner", "admin"))


def test_server_audit_log_scopes_filters_and_permission(api_client: TestClient) -> None:
    community = _community(api_client)
    outsider_token, _ = _account(api_client, "auditoutsider")
    path = f"/api/v1/servers/{community.server_id}/audit-logs"
    for target in ("low", "peer"):
        removed = api_client.post(
            community.member_path(target, "/kick"),
            headers=community.headers("owner"),
            json={"reason": " Policy incident "},
        )
        assert removed.status_code == 204

    for actor, status in (("owner", 200), ("admin", 200), ("mod", 403), ("normal", 403)):
        response = api_client.get(path, headers=community.headers(actor))
        assert response.status_code == status, (actor, response.text)
    assert api_client.get(path, headers=authorization(outsider_token)).status_code == 404

    granted = api_client.patch(
        f"/api/v1/roles/{community.roles['Mod']}",
        headers=community.headers("owner"),
        json={"permissions": MODERATOR_PERMISSIONS | int(Permission.VIEW_AUDIT_LOG)},
    )
    assert granted.status_code == 200
    first = api_client.get(
        path,
        headers=community.headers("mod"),
        params={"action": "member.kicked", "limit": 1},
    )
    assert first.status_code == 200
    assert len(first.json()["items"]) == 1
    assert first.json()["next_cursor"]
    entry = first.json()["items"][0]
    assert entry["actor_id"] == community.users["owner"]
    assert entry["server_id"] == community.server_id
    assert entry["metadata_safe"]["reason"] == "Policy incident"
    second = api_client.get(
        path,
        headers=community.headers("mod"),
        params={"action": "member.kicked", "limit": 1, "cursor": first.json()["next_cursor"]},
    )
    assert second.status_code == 200
    assert len(second.json()["items"]) == 1
    assert second.json()["next_cursor"] is None
    assert second.json()["items"][0]["id"] != entry["id"]
    mismatched = api_client.get(
        path,
        headers=community.headers("mod"),
        params={"action": "member.banned", "limit": 1, "cursor": first.json()["next_cursor"]},
    )
    assert mismatched.status_code == 400
    assert mismatched.json()["error"]["code"] == "invalid_cursor"
    assert (
        api_client.get(
            path,
            headers=community.headers("mod"),
            params={"action": "member.kicked", "cursor": "tampered"},
        ).status_code
        == 400
    )
    assert (
        api_client.get(
            path,
            headers=community.headers("normal"),
            params={"cursor": "tampered"},
        ).status_code
        == 403
    )

    other = api_client.post(
        "/api/v1/servers", headers=community.headers("owner"), json={"name": "Other server"}
    )
    assert other.status_code == 201
    foreign_cursor = api_client.get(
        f"/api/v1/servers/{other.json()['id']}/audit-logs",
        headers=community.headers("owner"),
        params={"action": "member.kicked", "limit": 1, "cursor": first.json()["next_cursor"]},
    )
    assert foreign_cursor.status_code == 400
    filtered = api_client.get(
        path,
        headers=community.headers("owner"),
        params={"action": "member.kicked", "target_id": community.members["low"]},
    )
    assert filtered.status_code == 200
    assert [row["target_id"] for row in filtered.json()["items"]] == [community.members["low"]]


def test_server_audit_includes_invites_without_exposing_codes(api_client: TestClient) -> None:
    community = _community(api_client, names=())
    created = api_client.post(
        f"/api/v1/servers/{community.server_id}/invites",
        headers=community.headers("owner"),
        json={},
    )
    assert created.status_code == 201
    invitation = created.json()
    revoked = api_client.delete(
        f"/api/v1/invites/{invitation['id']}", headers=community.headers("owner")
    )
    assert revoked.status_code == 204

    for action, target_id in (
        ("invite.created", invitation["id"]),
        ("invite.joined", None),
        ("invite.revoked", invitation["id"]),
    ):
        response = api_client.get(
            f"/api/v1/servers/{community.server_id}/audit-logs",
            headers=community.headers("owner"),
            params={"action": action},
        )
        assert response.status_code == 200
        entries = response.json()["items"]
        assert entries, action
        if target_id:
            assert any(entry["target_id"] == target_id for entry in entries)
        assert all("code" not in entry["metadata_safe"] for entry in entries)


async def test_channel_slowmode_change_audits_reason_and_broadcasts_setting(
    realtime_client: TestClient, integration_settings: Settings
) -> None:
    community = _community(realtime_client, names=())
    path = f"/api/v1/channels/{community.channel_id}"
    denied = realtime_client.patch(
        path, headers=community.headers("normal"), json={"slowmode_seconds": 30}
    )
    assert denied.status_code == 403
    invalid = realtime_client.patch(
        path,
        headers=community.headers("owner"),
        json={"slowmode_seconds": 30, "reason": "bad\nreason"},
    )
    assert invalid.status_code == 422

    manager = realtime_client.websocket_connect(
        "/api/v1/realtime", headers=community.headers("normal")
    )
    watcher = manager.__enter__()
    try:
        _receive_type(watcher, "connection.ready")
        changed = realtime_client.patch(
            path,
            headers=community.headers("owner"),
            json={"slowmode_seconds": 30, "reason": "  Raid   mitigation  "},
        )
        assert changed.status_code == 200 and changed.json()["slowmode_seconds"] == 30
        event = _receive_type(watcher, "channel.updated")
        assert event["data"]["slowmode_seconds"] == 30
        assert "reason" not in event["data"]
    finally:
        manager.__exit__(None, None, None)

    audit = [
        row
        for row in await _audit(integration_settings, "channel.updated")
        if str(row.target_id) == community.channel_id
    ]
    assert len(audit) == 1
    assert audit[0].metadata_safe == {
        "fields": ["slowmode_seconds"],
        "slowmode_seconds": 30,
        "previous_slowmode_seconds": 0,
        "reason": "Raid mitigation",
    }


@pytest.mark.parametrize("operation", ["timeout", "delete", "kick", "ban"])
def test_moderation_permission_and_hierarchy_matrix(api_client: TestClient, operation: str) -> None:
    community = _community(api_client)
    for actor, target, status, code in DENIED:
        if operation == "delete" and code == "permission_denied":
            code = "message_delete_denied"
        response = _moderate(community, operation, actor, target)
        assert response.status_code == status, (operation, actor, target, response.text)
        assert response.json()["error"]["code"] == code, (operation, actor, target)
    for actor, target in ALLOWED:
        response = _moderate(community, operation, actor, target)
        assert response.status_code in {200, 204}, (operation, actor, target, response.text)
        _restore_after(community, operation, target)


def test_moderation_rejects_unknown_foreign_and_unauthenticated_targets(
    api_client: TestClient,
) -> None:
    community = _community(api_client, names=("mod",))
    other_token, _ = _account(api_client, "other_owner")
    other = api_client.post(
        "/api/v1/servers", headers=authorization(other_token), json={"name": "Elsewhere"}
    ).json()
    foreign_member = api_client.get(
        f"/api/v1/servers/{other['id']}/members", headers=authorization(other_token)
    ).json()["items"][0]["id"]
    base = f"/api/v1/servers/{community.server_id}/members"
    for member_id in (str(uuid7()), foreign_member):
        for method, suffix, body in (
            ("post", "/kick", {}),
            ("post", "/ban", {}),
            ("put", "/timeout", {"duration_seconds": 60}),
        ):
            response = api_client.request(
                method,
                f"{base}/{member_id}{suffix}",
                headers=community.headers("mod"),
                json=body,
            )
            assert response.status_code == 404
            assert response.json()["error"]["code"] == "member_not_found"
    # Non-members cannot probe whether a server or member exists.
    outsider = api_client.post(
        community.member_path("normal", "/kick"), headers=authorization(other_token), json={}
    )
    assert outsider.status_code == 404
    assert outsider.json()["error"]["code"] == "server_not_found"
    assert api_client.post(community.member_path("normal", "/kick"), json={}).status_code == 401
    # A member without permission receives the same answer for real and random member IDs.
    random_target = api_client.post(
        f"{base}/{uuid7()}/kick", headers=community.headers("normal"), json={}
    )
    assert random_target.status_code == 403
    assert random_target.json()["error"]["code"] == "permission_denied"


async def test_kick_revokes_access_realtime_state_and_records_reason(
    realtime_client: TestClient, integration_settings: Settings
) -> None:
    community = _community(realtime_client, names=("mod",))
    manager = realtime_client.websocket_connect(
        "/api/v1/realtime", headers=community.headers("mod")
    )
    moderator_ws = manager.__enter__()
    target_manager = realtime_client.websocket_connect(
        "/api/v1/realtime", headers=community.headers("normal")
    )
    target_ws = target_manager.__enter__()
    try:
        _receive_type(moderator_ws, "connection.ready")
        _receive_type(target_ws, "connection.ready")
        invalid_reasons: list[Any] = ["bad\u0000reason", "x" * 513, "spoof\u202eright", 7]
        for reason in invalid_reasons:
            invalid = realtime_client.post(
                community.member_path("normal", "/kick"),
                headers=community.headers("mod"),
                json={"reason": reason},
            )
            assert invalid.status_code == 422, reason
        forged = realtime_client.post(
            community.member_path("normal", "/kick"),
            headers=community.headers("mod"),
            json={"reason": "ok", "actor_id": community.users["owner"]},
        )
        assert forged.status_code == 422
        kicked = realtime_client.post(
            community.member_path("normal", "/kick"),
            headers=community.headers("mod"),
            json={"reason": "  Repeated   spam  "},
        )
        assert kicked.status_code == 204, kicked.text
        for websocket in (moderator_ws, target_ws):
            event = _receive_type(websocket, "member.left", action="kick")
            assert event["data"] == {
                "server_id": community.server_id,
                "member_id": community.members["normal"],
                "user_id": community.users["normal"],
                "action": "kick",
            }
        target_ws.send_json({"op": "typing.start", "channel_id": community.channel_id})
        assert _receive_error(target_ws, "server_not_found")["message"]
    finally:
        target_manager.__exit__(None, None, None)
        manager.__exit__(None, None, None)

    target = community.headers("normal")
    assert realtime_client.get("/api/v1/servers", headers=target).json()["items"] == []
    for path in (
        f"/api/v1/servers/{community.server_id}",
        f"/api/v1/servers/{community.server_id}/channels",
        f"/api/v1/channels/{community.channel_id}/messages",
    ):
        assert realtime_client.get(path, headers=target).status_code == 404, path
    send = realtime_client.post(
        f"/api/v1/channels/{community.channel_id}/messages",
        headers={**target, "Idempotency-Key": "after-kick"},
        json={"content": "still here?"},
    )
    assert send.status_code == 404
    voice = realtime_client.post(
        "/api/v1/media/token",
        headers=target,
        json={
            "resource_type": "voice_channel",
            "resource_id": community.voice_id,
            "publish_sources": [],
        },
    )
    assert voice.status_code == 404
    listed = realtime_client.get(
        f"/api/v1/servers/{community.server_id}/members", headers=community.headers("mod")
    ).json()["items"]
    assert community.members["normal"] not in {item["id"] for item in listed}
    # Reconnecting does not restore access that the backend revoked.
    with realtime_client.websocket_connect("/api/v1/realtime", headers=target) as reconnected:
        _receive_type(reconnected, "connection.ready")
        reconnected.send_json({"op": "typing.start", "channel_id": community.channel_id})
        assert _receive_error(reconnected, "server_not_found")["message"]
    repeated = realtime_client.post(
        community.member_path("normal", "/kick"), headers=community.headers("mod"), json={}
    )
    assert repeated.status_code == 404
    assert repeated.json()["error"]["code"] == "member_not_found"
    assert community.join("normal").status_code == 200

    audit = await _audit(integration_settings, "member.kicked")
    assert len(audit) == 1
    assert audit[0].actor_id == UUID(community.users["mod"])
    assert audit[0].target_id == UUID(community.members["normal"])
    assert audit[0].metadata_safe == {
        "server_id": community.server_id,
        "target_user_id": community.users["normal"],
        "reason": "Repeated spam",
    }


def test_ban_list_unban_preserves_invite_rules_and_audits_reason(api_client: TestClient) -> None:
    community = _community(api_client, names=("mod", "low", "peer"))
    outsider_token, _ = _account(api_client, "banoutsider")
    path = f"/api/v1/servers/{community.server_id}/bans"
    banned = api_client.post(
        community.member_path("low", "/ban"),
        headers=community.headers("mod"),
        json={"reason": "Repeated spam"},
    )
    assert banned.status_code == 204
    assert community.join("low").status_code == 403
    assert api_client.get(path, headers=community.headers("normal")).status_code == 403
    assert api_client.get(path, headers=authorization(outsider_token)).status_code == 404
    assert api_client.get(path, headers=community.headers("mod")).status_code == 200

    other_ban = api_client.post(
        community.member_path("peer", "/ban"), headers=community.headers("owner"), json={}
    )
    assert other_ban.status_code == 204
    first = api_client.get(path, headers=community.headers("owner"), params={"limit": 1})
    assert first.status_code == 200
    assert first.json()["next_cursor"]
    second = api_client.get(
        path,
        headers=community.headers("owner"),
        params={"limit": 1, "cursor": first.json()["next_cursor"]},
    )
    assert second.status_code == 200 and second.json()["next_cursor"] is None
    assert first.json()["items"][0]["id"] != second.json()["items"][0]["id"]
    assert (
        api_client.get(
            path,
            headers=community.headers("owner"),
            params={"search": "low", "limit": 1, "cursor": first.json()["next_cursor"]},
        ).status_code
        == 400
    )
    assert (
        api_client.get(
            path, headers=community.headers("owner"), params={"cursor": "tampered"}
        ).status_code
        == 400
    )
    assert (
        api_client.get(
            path, headers=authorization(outsider_token), params={"cursor": "tampered"}
        ).status_code
        == 404
    )

    other_server = api_client.post(
        "/api/v1/servers", headers=community.headers("owner"), json={"name": "Other ban list"}
    )
    assert other_server.status_code == 201
    foreign_bans = f"/api/v1/servers/{other_server.json()['id']}/bans"
    assert (
        api_client.get(
            foreign_bans,
            headers=community.headers("owner"),
            params={"limit": 1, "cursor": first.json()["next_cursor"]},
        ).status_code
        == 400
    )
    assert (
        api_client.post(
            f"{foreign_bans}/{community.users['low']}/unban",
            headers=community.headers("owner"),
            json={},
        ).status_code
        == 404
    )
    assert (
        api_client.get(path, headers=community.headers("owner"), params={"search": "%"}).json()[
            "items"
        ]
        == []
    )
    found = api_client.get(path, headers=community.headers("mod"), params={"search": "low"})
    assert found.status_code == 200
    assert len(found.json()["items"]) == 1
    assert found.json()["items"][0]["user"]["username"] == "low"
    assert found.json()["items"][0]["moderator"]["username"] == "mod"
    assert found.json()["items"][0]["reason"] == "Repeated spam"

    unban = f"{path}/{community.users['low']}/unban"
    assert (
        api_client.post(
            f"{path}/{community.users['peer']}/unban",
            headers=community.headers("mod"),
            json={},
        ).status_code
        == 403
    )
    assert (
        api_client.post(
            unban, headers=community.headers("mod"), json={"reason": "bad\treason"}
        ).status_code
        == 422
    )
    assert api_client.post(unban, headers=community.headers("normal"), json={}).status_code == 403
    assert api_client.post(unban, headers=authorization(outsider_token), json={}).status_code == 404
    assert (
        api_client.post(
            f"{path}/{uuid7()}/unban", headers=community.headers("mod"), json={}
        ).status_code
        == 404
    )
    released = api_client.post(
        unban, headers=community.headers("mod"), json={"reason": "Appeal accepted"}
    )
    assert released.status_code == 204, released.text
    assert (
        api_client.get(
            f"/api/v1/servers/{community.server_id}", headers=community.headers("low")
        ).status_code
        == 404
    )
    assert community.join("low").status_code == 200
    assert (
        api_client.get(path, headers=community.headers("mod"), params={"search": "low"}).json()[
            "items"
        ]
        == []
    )
    audit = api_client.get(
        f"/api/v1/servers/{community.server_id}/audit-logs",
        headers=community.headers("owner"),
        params={"action": "member.unbanned"},
    )
    assert audit.status_code == 200
    assert any(
        entry["actor_id"] == community.users["mod"]
        and entry["metadata_safe"].get("reason") == "Appeal accepted"
        for entry in audit.json()["items"]
    )


def test_legacy_unban_enforces_ban_hierarchy_and_requires_rejoin(api_client: TestClient) -> None:
    community = _community(api_client, names=("mod", "peer"))
    banned = api_client.post(
        community.member_path("peer", "/ban"), headers=community.headers("owner"), json={}
    )
    assert banned.status_code == 204
    delegated = api_client.patch(
        community.member_path("peer"),
        headers=community.headers("mod"),
        json={"state": "left"},
    )
    assert delegated.status_code == 403
    assert delegated.json()["error"]["code"] == "role_hierarchy_denied"
    direct_reactivation = api_client.patch(
        community.member_path("peer"),
        headers=community.headers("owner"),
        json={"state": "active"},
    )
    assert direct_reactivation.status_code == 409
    assert community.join("peer").status_code == 403
    released = api_client.patch(
        community.member_path("peer"),
        headers=community.headers("owner"),
        json={"state": "left"},
    )
    assert released.status_code == 200 and released.json()["state"] == "left"
    assert (
        api_client.get(
            f"/api/v1/servers/{community.server_id}", headers=community.headers("peer")
        ).status_code
        == 404
    )
    assert community.join("peer").status_code == 200


async def test_ban_is_persisted_blocks_rejoin_and_survives_races(
    api_client: TestClient, integration_settings: Settings
) -> None:
    community = _community(api_client, names=("mod", "low"))
    banned = api_client.post(
        community.member_path("low", "/ban"),
        headers=community.headers("mod"),
        json={"reason": "Raid account"},
    )
    assert banned.status_code == 204, banned.text
    again = api_client.post(
        community.member_path("low", "/ban"), headers=community.headers("mod"), json={}
    )
    assert again.status_code == 409
    assert again.json()["error"]["code"] == "member_already_banned"
    target = community.headers("low")
    assert api_client.get(f"/api/v1/servers/{community.server_id}", headers=target).status_code == (
        404
    )
    denied = community.join("low")
    assert denied.status_code == 403
    assert denied.json()["error"]["code"] == "server_join_denied"
    fresh_invite = api_client.post(
        f"/api/v1/servers/{community.server_id}/invites", headers=community.headers("mod"), json={}
    ).json()
    assert (
        api_client.post(f"/api/v1/invites/{fresh_invite['code']}/join", headers=target).status_code
        == 403
    )
    database = Database(integration_settings)
    try:
        async with database.sessions() as session:
            ban = await session.scalar(
                select(ServerBan).where(ServerBan.user_id == UUID(community.users["low"]))
            )
            assert ban is not None
            assert ban.reason == "Raid account"
            assert ban.moderator_id == UUID(community.users["mod"])
            assert ban.revoked_at is None
            assert ban.created_at.tzinfo is not None
            member = await session.get(ServerMember, UUID(community.members["low"]))
            assert member is not None and member.state is MembershipState.BANNED
            # The ban record, not only the membership state, blocks joining.
            member.state = MembershipState.LEFT
            await session.commit()
        assert community.join("low").status_code == 403
        legacy_reactivation = api_client.patch(
            community.member_path("low"),
            headers=community.headers("owner"),
            json={"state": "active"},
        )
        assert legacy_reactivation.status_code == 409
        assert legacy_reactivation.json()["error"]["code"] == "unban_requires_rejoin"
        async with database.sessions() as session:
            await session.execute(
                update(ServerMember)
                .where(ServerMember.id == UUID(community.members["low"]))
                .values(state=MembershipState.BANNED)
            )
            await session.commit()
        unbanned = api_client.patch(
            community.member_path("low"),
            headers=community.headers("owner"),
            json={"state": "left"},
        )
        assert unbanned.status_code == 200 and unbanned.json()["state"] == "left"
        assert community.join("low").status_code == 200
        async with database.sessions() as session:
            revoked = await session.scalar(
                select(ServerBan).where(ServerBan.user_id == UUID(community.users["low"]))
            )
            assert revoked is not None and revoked.revoked_at is not None
            assert revoked.revoked_by_id == UUID(community.users["owner"])
    finally:
        await database.close()
    assert "member.unbanned" in {row.action for row in await _audit(integration_settings, None)}
    assert api_client.delete(community.member_path("low"), headers=target).status_code == 204
    former = api_client.post(
        community.member_path("low", "/ban"), headers=community.headers("mod"), json={}
    )
    assert former.status_code == 204
    assert community.join("low").status_code == 403

    # A former member can be banned and a concurrent join cannot slip past the ban.
    leave = api_client.delete(community.member_path("normal"), headers=community.headers("normal"))
    assert leave.status_code == 204

    def ban_normal() -> int:
        return api_client.post(
            community.member_path("normal", "/ban"), headers=community.headers("mod"), json={}
        ).status_code

    def rejoin_normal() -> int:
        return community.join("normal").status_code

    with ThreadPoolExecutor(max_workers=2) as executor:
        ban_future = executor.submit(ban_normal)
        join_future = executor.submit(rejoin_normal)
        assert ban_future.result() == 204
        assert join_future.result() in {200, 403}
    assert (
        api_client.get(
            f"/api/v1/servers/{community.server_id}", headers=community.headers("normal")
        ).status_code
        == 404
    )
    assert community.join("normal").status_code == 403
    audit = await _audit(integration_settings, "member.banned")
    assert {row.metadata_safe.get("reason") for row in audit} == {"Raid account", None}
    assert len(audit) == 3


async def test_legacy_membership_state_changes_share_moderation_policy(
    api_client: TestClient, integration_settings: Settings
) -> None:
    community = _community(api_client, names=("mod",))
    owner = community.headers("owner")
    peer_denied = api_client.patch(
        community.member_path("owner"), headers=community.headers("mod"), json={"state": "banned"}
    )
    assert peer_denied.status_code == 403
    assert peer_denied.json()["error"]["code"] == "owner_protected"
    kicked = api_client.patch(
        community.member_path("normal"), headers=owner, json={"state": "left"}
    )
    assert kicked.status_code == 200 and kicked.json()["state"] == "left"
    unchanged = api_client.patch(
        community.member_path("normal"), headers=owner, json={"state": "left"}
    )
    assert unchanged.status_code == 200
    readded = api_client.patch(
        community.member_path("normal"), headers=owner, json={"state": "active"}
    )
    assert readded.status_code == 200 and readded.json()["state"] == "active"
    banned = api_client.patch(
        community.member_path("normal"), headers=owner, json={"state": "banned"}
    )
    assert banned.status_code == 200
    moderator_unbans_to_left = api_client.patch(
        community.member_path("normal"), headers=community.headers("mod"), json={"state": "left"}
    )
    assert moderator_unbans_to_left.status_code == 200
    assert community.join("normal").status_code == 200
    actions = [row.action for row in await _audit(integration_settings, None)]
    assert actions.count("member.kicked") == 1
    assert actions.count("member.banned") == 1
    assert actions.count("member.unbanned") == 1
    # Only the owner may lift a pre-migration banned membership without a ban record.
    database = Database(integration_settings)
    try:
        async with database.sessions() as session:
            await session.execute(
                update(ServerMember)
                .where(ServerMember.id == UUID(community.members["normal"]))
                .values(state=MembershipState.BANNED)
            )
            await session.commit()
    finally:
        await database.close()
    delegated = api_client.patch(
        community.member_path("normal"),
        headers=community.headers("mod"),
        json={"state": "left"},
    )
    assert delegated.status_code == 403
    assert delegated.json()["error"]["code"] == "role_hierarchy_denied"
    lifted = api_client.patch(
        community.member_path("normal"), headers=owner, json={"state": "left"}
    )
    assert lifted.status_code == 200 and lifted.json()["state"] == "left"
    assert community.join("normal").status_code == 200


async def test_timeout_restricts_actions_until_server_time_expiry(
    realtime_client: TestClient, integration_settings: Settings
) -> None:
    community = _community(realtime_client, names=("mod", "admin", "low"))
    client = realtime_client
    target = community.headers("normal")
    message_id = community.post_message("normal", "before timeout")
    for duration in (59, 28 * 24 * 60 * 60 + 1):
        invalid = client.put(
            community.member_path("normal", "/timeout"),
            headers=community.headers("mod"),
            json={"duration_seconds": duration},
        )
        assert invalid.status_code == 422
    manager = client.websocket_connect("/api/v1/realtime", headers=target)
    target_ws = manager.__enter__()
    try:
        _receive_type(target_ws, "connection.ready")
        before = datetime.now(UTC)
        applied = client.put(
            community.member_path("normal", "/timeout"),
            headers=community.headers("mod"),
            json={"duration_seconds": 600, "reason": "Cool down"},
        )
        assert applied.status_code == 200, applied.text
        until = datetime.fromisoformat(applied.json()["timeout_until"])
        assert before + timedelta(seconds=599) < until <= datetime.now(UTC) + timedelta(seconds=600)
        event = _receive_type(target_ws, "member.updated", fields=["timeout_until"])
        assert datetime.fromisoformat(event["data"]["timeout_until"]) == until
        target_ws.send_json({"op": "typing.start", "channel_id": community.channel_id})
        assert _receive_error(target_ws, "member_timed_out")["message"]
    finally:
        manager.__exit__(None, None, None)

    restricted = client.post(
        f"/api/v1/channels/{community.channel_id}/messages",
        headers={**target, "Idempotency-Key": "timed-out"},
        json={"content": "let me talk"},
    )
    assert restricted.status_code == 403
    assert restricted.json()["error"]["code"] == "member_timed_out"
    assert restricted.json()["error"]["details"]["timeout_until"]
    denied_requests = (
        client.post(
            f"/api/v1/messages/{message_id}/reactions", headers=target, json={"emoji": "✨"}
        ),
        client.patch(f"/api/v1/messages/{message_id}", headers=target, json={"content": "edit"}),
        client.post(
            "/api/v1/media/token",
            headers=target,
            json={
                "resource_type": "voice_channel",
                "resource_id": community.voice_id,
                "publish_sources": [],
            },
        ),
        client.post(
            "/api/v1/uploads/prepare",
            headers=target,
            json={
                "filename": "a.png",
                "content_type": "image/png",
                "size": 1,
                "checksum_sha256": "0" * 64,
                "purpose": "attachment",
                "channel_id": community.channel_id,
            },
        ),
    )
    for response in denied_requests:
        assert response.status_code == 403, response.text
        assert response.json()["error"]["code"] == "member_timed_out"
    invite = client.post(f"/api/v1/servers/{community.server_id}/invites", headers=target, json={})
    assert invite.status_code == 403
    assert client.get(
        f"/api/v1/channels/{community.channel_id}/messages", headers=target
    ).is_success
    capabilities = client.get(
        f"/api/v1/servers/{community.server_id}/capabilities", headers=target
    ).json()
    assert datetime.fromisoformat(capabilities["timeout_until"]) == until
    assert capabilities["create_invites"] is False
    # Leaving and rejoining keeps the timeout on the persistent membership row.
    assert client.delete(community.member_path("normal"), headers=target).status_code == 204
    left_timeout = client.put(
        community.member_path("normal", "/timeout"),
        headers=community.headers("mod"),
        json={"duration_seconds": 60},
    )
    assert left_timeout.status_code == 404
    assert community.join("normal").status_code == 200
    rejoined = client.post(
        f"/api/v1/channels/{community.channel_id}/messages",
        headers={**target, "Idempotency-Key": "rejoined"},
        json={"content": "fresh start?"},
    )
    assert rejoined.json()["error"]["code"] == "member_timed_out"

    # A timed-out moderator also loses moderation power; the owner remains exempt.
    admin_timeout = client.put(
        community.member_path("admin", "/timeout"),
        headers=community.headers("owner"),
        json={"duration_seconds": 60},
    )
    assert admin_timeout.status_code == 200
    stripped = client.post(
        community.member_path("low", "/kick"), headers=community.headers("admin"), json={}
    )
    assert stripped.status_code == 403
    assert stripped.json()["error"]["code"] == "permission_denied"

    # Expiry is evaluated against server time; no client clock or reconnect is involved.
    database = Database(integration_settings)
    try:
        async with database.sessions() as session:
            await session.execute(
                update(ServerMember)
                .where(ServerMember.id == UUID(community.members["normal"]))
                .values(timeout_until=datetime.now(UTC) - timedelta(microseconds=1))
            )
            await session.commit()
    finally:
        await database.close()
    restored = client.post(
        f"/api/v1/channels/{community.channel_id}/messages",
        headers={**target, "Idempotency-Key": "expired"},
        json={"content": "back again"},
    )
    assert restored.status_code == 201, restored.text
    members = client.get(f"/api/v1/servers/{community.server_id}/members", headers=target).json()[
        "items"
    ]
    assert (
        next(item for item in members if item["id"] == community.members["normal"])["timeout_until"]
        is None
    )
    removed_admin = client.delete(
        community.member_path("admin", "/timeout"), headers=community.headers("owner")
    )
    assert removed_admin.status_code == 200 and removed_admin.json()["timeout_until"] is None
    idempotent = client.delete(
        community.member_path("admin", "/timeout"), headers=community.headers("owner")
    )
    assert idempotent.status_code == 200
    expired_removal = client.delete(
        community.member_path("normal", "/timeout"), headers=community.headers("mod")
    )
    assert expired_removal.status_code == 200 and expired_removal.json()["timeout_until"] is None
    low_timeout = client.put(
        community.member_path("low", "/timeout"),
        headers=community.headers("owner"),
        json={"duration_seconds": 60},
    )
    assert low_timeout.status_code == 200
    assert (
        client.delete(community.member_path("low"), headers=community.headers("low")).status_code
        == 204
    )
    departed_removal = client.delete(
        community.member_path("low", "/timeout"), headers=community.headers("mod")
    )
    assert departed_removal.status_code == 200
    audit = await _audit(integration_settings, "member.timed_out")
    assert [row.metadata_safe.get("reason") for row in audit] == ["Cool down", None, None]
    assert audit[0].metadata_safe["duration_seconds"] == "600"
    assert len(await _audit(integration_settings, "member.timeout_removed")) == 2


async def test_timeout_removal_validates_and_records_optional_reason(
    api_client: TestClient, integration_settings: Settings
) -> None:
    community = _community(api_client, names=("mod",))
    path = community.member_path("normal", "/timeout")
    applied = api_client.put(path, headers=community.headers("mod"), json={"duration_seconds": 600})
    assert applied.status_code == 200

    invalid = api_client.request(
        "DELETE", path, headers=community.headers("mod"), json={"reason": "bad\nreason"}
    )
    assert invalid.status_code == 422
    forged = api_client.request(
        "DELETE",
        path,
        headers=community.headers("mod"),
        json={"reason": "Reviewed appeal", "actor_id": community.users["owner"]},
    )
    assert forged.status_code == 422
    removed = api_client.request(
        "DELETE", path, headers=community.headers("mod"), json={"reason": "  Appeal accepted  "}
    )
    assert removed.status_code == 200 and removed.json()["timeout_until"] is None
    audit = await _audit(integration_settings, "member.timeout_removed")
    assert len(audit) == 1
    assert audit[0].actor_id == UUID(community.users["mod"])
    assert audit[0].metadata_safe["reason"] == "Appeal accepted"

    assert api_client.delete(path, headers=community.headers("mod")).status_code == 200
    assert len(await _audit(integration_settings, "member.timeout_removed")) == 1


async def test_moderator_message_deletion_is_realtime_scoped_and_audit_safe(
    realtime_client: TestClient, integration_settings: Settings
) -> None:
    community = _community(realtime_client, names=("mod",))
    client = realtime_client
    secret = f"sensitive content {uuid7()}"
    message_id = community.post_message("normal", secret)
    reply = client.post(
        f"/api/v1/channels/{community.channel_id}/messages",
        headers={**community.headers("owner"), "Idempotency-Key": "reply"},
        json={"content": "replying", "reply_to_id": message_id},
    ).json()
    storage_id = uuid7()
    database = Database(integration_settings)
    try:
        async with database.sessions() as session:
            now = datetime.now(UTC)
            session.add(
                StorageObject(
                    id=storage_id,
                    owner_id=UUID(community.users["normal"]),
                    scope_key=f"c:{community.channel_id}",
                    bucket="orbitchat",
                    object_key=f"attachments/{storage_id}",
                    display_filename="evidence.txt",
                    claimed_content_type="text/plain",
                    detected_content_type="text/plain",
                    expected_size=4,
                    actual_size=4,
                    expected_checksum_sha256="0" * 64,
                    actual_checksum_sha256="0" * 64,
                    state=UploadState.READY,
                    purpose=UploadPurpose.ATTACHMENT,
                    created_at=now,
                    expires_at=now + timedelta(days=1),
                )
            )
            await session.flush()
            session.add(
                MessageAttachment(
                    message_id=UUID(message_id),
                    storage_object_id=storage_id,
                    file_name="evidence.txt",
                    content_type="text/plain",
                    size=4,
                    checksum_sha256="0" * 64,
                    position=0,
                )
            )
            await session.commit()
    finally:
        await database.close()

    author_manager = client.websocket_connect(
        "/api/v1/realtime", headers=community.headers("normal")
    )
    author_ws = author_manager.__enter__()
    moderator_manager = client.websocket_connect(
        "/api/v1/realtime", headers=community.headers("mod")
    )
    moderator_ws = moderator_manager.__enter__()
    try:
        _receive_type(author_ws, "connection.ready")
        _receive_type(moderator_ws, "connection.ready")
        deleted = client.post(
            f"/api/v1/messages/{message_id}/moderator-delete",
            headers=community.headers("mod"),
            json={"reason": "Doxxing"},
        )
        assert deleted.status_code == 204, deleted.text
        for websocket in (author_ws, moderator_ws):
            event = _receive_type(websocket, "message.deleted", message_id=message_id)
            assert secret not in json.dumps(event)
    finally:
        moderator_manager.__exit__(None, None, None)
        author_manager.__exit__(None, None, None)

    stored = client.get(f"/api/v1/messages/{message_id}", headers=community.headers("owner")).json()
    assert stored["content"] is None and stored["deleted_at"] and stored["attachments"] == []
    replied = client.get(f"/api/v1/messages/{reply['id']}", headers=community.headers("owner"))
    assert replied.json()["reply"]["unavailable"] is True
    search = client.get(
        "/api/v1/messages/search", params={"q": "sensitive"}, headers=community.headers("owner")
    )
    assert search.json()["items"] == []
    repeated = client.post(
        f"/api/v1/messages/{message_id}/moderator-delete",
        headers=community.headers("mod"),
        json={},
    )
    assert repeated.status_code == 204
    database = Database(integration_settings)
    try:
        async with database.sessions() as session:
            storage = await session.get(StorageObject, storage_id)
            assert storage is not None and storage.state is UploadState.DELETED
            message = await session.get(Message, UUID(message_id))
            assert message is not None and message.content is None
    finally:
        await database.close()
    audit = await _audit(integration_settings, "message.moderator_deleted")
    assert len(audit) == 1
    assert audit[0].actor_id == UUID(community.users["mod"])
    assert audit[0].target_type == "message" and audit[0].target_id == UUID(message_id)
    assert audit[0].metadata_safe == {
        "scope": f"c:{community.channel_id}",
        "server_id": community.server_id,
        "channel_id": community.channel_id,
        "attachment_count": 1,
        "author_id": community.users["normal"],
        "reason": "Doxxing",
    }
    assert secret not in json.dumps(audit[0].metadata_safe)
    assert "evidence.txt" not in json.dumps(audit[0].metadata_safe)

    # Own messages use the normal delete path; legacy moderator deletes share the hierarchy.
    own = community.post_message("mod", "mine")
    own_denied = client.post(
        f"/api/v1/messages/{own}/moderator-delete", headers=community.headers("mod"), json={}
    )
    assert own_denied.status_code == 422
    owner_message = community.post_message("owner", "owner words")
    legacy = client.delete(f"/api/v1/messages/{owner_message}", headers=community.headers("mod"))
    assert legacy.status_code == 403
    assert legacy.json()["error"]["code"] == "owner_protected"
    invalid_reason = client.post(
        f"/api/v1/messages/{owner_message}/moderator-delete",
        headers=community.headers("owner"),
        json={"reason": "\u0007"},
    )
    assert invalid_reason.status_code == 422
    # Messages of authors who already left are no longer protected by their former role.
    departed = community.post_message("normal", "leaving soon")
    assert (
        client.delete(
            community.member_path("normal"), headers=community.headers("normal")
        ).status_code
        == 204
    )
    assert (
        client.post(
            f"/api/v1/messages/{departed}/moderator-delete",
            headers=community.headers("mod"),
            json={},
        ).status_code
        == 204
    )
    # Messages whose author account was erased keep no author identifier in the audit trail.
    orphaned = community.post_message("owner", "author will be erased")
    database = Database(integration_settings)
    try:
        async with database.sessions() as session:
            await session.execute(
                update(Message).where(Message.id == UUID(orphaned)).values(author_id=None)
            )
            await session.commit()
    finally:
        await database.close()
    assert (
        client.post(
            f"/api/v1/messages/{orphaned}/moderator-delete",
            headers=community.headers("mod"),
            json={},
        ).status_code
        == 204
    )
    orphan_audit = [
        row
        for row in await _audit(integration_settings, "message.moderator_deleted")
        if row.target_id == UUID(orphaned)
    ]
    assert len(orphan_audit) == 1 and "author_id" not in orphan_audit[0].metadata_safe


def test_moderator_message_deletion_hides_foreign_and_direct_scopes(api_client: TestClient) -> None:
    community = _community(api_client, names=("mod",))
    other_token, other_id = _account(api_client, "stranger")
    other = authorization(other_token)
    server = api_client.post("/api/v1/servers", headers=other, json={"name": "Private"}).json()
    channel = api_client.post(
        f"/api/v1/servers/{server['id']}/channels",
        headers=other,
        json={"type": "text", "name": "hidden"},
    ).json()
    foreign = api_client.post(
        f"/api/v1/channels/{channel['id']}/messages",
        headers={**other, "Idempotency-Key": "foreign"},
        json={"content": "not yours"},
    ).json()
    for message_id in (foreign["id"], str(uuid7())):
        response = api_client.post(
            f"/api/v1/messages/{message_id}/moderator-delete",
            headers=community.headers("mod"),
            json={},
        )
        assert response.status_code == 404
        assert response.json()["error"]["code"] == "message_not_found"

    request = api_client.post(
        "/api/v1/friends/requests",
        headers=community.headers("mod"),
        json={"recipient_id": other_id},
    ).json()
    api_client.post(f"/api/v1/friends/requests/{request['id']}/accept", headers=other)
    conversation = api_client.post(
        "/api/v1/direct-conversations",
        headers=other,
        json={"participant_id": community.users["mod"]},
    ).json()
    direct = api_client.post(
        f"/api/v1/direct-conversations/{conversation['id']}/messages",
        headers={**other, "Idempotency-Key": "direct"},
        json={"content": "private"},
    ).json()
    denied = api_client.post(
        f"/api/v1/messages/{direct['id']}/moderator-delete",
        headers=community.headers("mod"),
        json={},
    )
    assert denied.status_code == 403
    assert denied.json()["error"]["code"] == "message_delete_denied"
    hidden = api_client.post(
        f"/api/v1/messages/{direct['id']}/moderator-delete",
        headers=community.headers("owner"),
        json={},
    )
    assert hidden.status_code == 404


async def test_voice_evictions_are_durable_and_retried_until_confirmed(
    api_client: TestClient, integration_settings: Settings, monkeypatch: pytest.MonkeyPatch
) -> None:
    removed: list[tuple[str, str]] = []
    failing: set[str] = set()

    async def remove_participant(
        self: LiveKitAdapter, *, room_name: str, participant_identity: str
    ) -> None:
        removed.append((room_name, participant_identity))
        if participant_identity in failing:
            raise ConnectionError("LiveKit temporarily unavailable")

    monkeypatch.setattr(LiveKitAdapter, "remove_participant", remove_participant)
    community = _community(api_client, names=("mod",))
    room = voice_channel_room(UUID(community.server_id), UUID(community.voice_id))
    user_id = UUID(community.users["normal"])
    database = Database(integration_settings)

    async def evictions() -> list[MediaEviction]:
        async with database.sessions() as session:
            return list(
                (
                    await session.scalars(
                        select(MediaEviction).order_by(MediaEviction.created_at, MediaEviction.id)
                    )
                ).all()
            )

    try:
        async with database.sessions() as session:
            now = datetime.now(UTC)
            session_id = await session.scalar(
                select(AuditLog.session_id).where(
                    AuditLog.actor_id == user_id, AuditLog.session_id.is_not(None)
                )
            )
            assert session_id is not None
            identities = [
                participant_identity(user_id, session_id),
                participant_identity(user_id, uuid7()),
            ]
            # The second grant is long expired: its connection may still be open.
            for identity, issued_at in zip(identities, (now, now - timedelta(days=2)), strict=True):
                session.add(
                    MediaRoomGrant(
                        user_id=user_id,
                        session_id=session_id,
                        resource_type=MediaResourceType.VOICE_CHANNEL,
                        resource_id=UUID(community.voice_id),
                        room_name=room,
                        participant_identity=identity,
                        publish_sources=["microphone"],
                        issued_at=issued_at,
                        expires_at=issued_at + timedelta(minutes=5),
                    )
                )
            await session.commit()

        failing.add(identities[0])
        timed_out = api_client.put(
            community.member_path("normal", "/timeout"),
            headers=community.headers("mod"),
            json={"duration_seconds": 60},
        )
        assert timed_out.status_code == 200
        assert sorted(removed) == sorted((room, identity) for identity in identities)
        rows = await evictions()
        pending = [row for row in rows if row.completed_at is None]
        assert len(rows) == 2 and len(pending) == 1
        assert pending[0].participant_identity == identities[0] and pending[0].attempts == 1
        assert pending[0].next_attempt_at > datetime.now(UTC)

        # A new moderation action does not duplicate the pending eviction.
        removed.clear()
        banned = api_client.post(
            community.member_path("normal", "/ban"), headers=community.headers("mod"), json={}
        )
        assert banned.status_code == 204
        assert removed == [(room, identities[1])]
        assert len([row for row in await evictions() if row.completed_at is None]) == 1

        # The background worker retries the persisted eviction once it is due.
        failing.clear()
        removed.clear()
        async with database.sessions() as session:
            await session.execute(
                update(MediaEviction)
                .where(MediaEviction.completed_at.is_(None))
                .values(next_attempt_at=datetime.now(UTC) - timedelta(seconds=1))
            )
            await session.commit()
        worker = VoiceEvictionWorker(database, LiveKitAdapter(integration_settings), poll_seconds=1)
        assert await worker.run_once() == 1
        assert removed == [(room, identities[0])]
        assert all(row.completed_at is not None for row in await evictions())
        assert await worker.run_once() == 0

        removed.clear()
        reactivated = api_client.patch(
            community.member_path("normal"),
            headers=community.headers("owner"),
            json={"state": "left"},
        )
        assert reactivated.status_code == 200
        assert community.join("normal").status_code == 200 and removed == []
        patched = api_client.patch(
            community.member_path("normal"),
            headers=community.headers("owner"),
            json={"state": "left"},
        )
        assert patched.status_code == 200 and len(removed) == 2

        # A LiveKit join by a member without voice access is evicted as well, once per target.
        removed.clear()
        failing.add(identities[0])
        for attempt in range(2):
            body, headers = _signed_webhook(
                integration_settings,
                {
                    "event": "participant_joined",
                    "id": f"EV_moderation_join_{attempt}_{uuid7().hex}",
                    "createdAt": int(datetime.now(UTC).timestamp()),
                    "room": {"name": room},
                    "participant": {"identity": identities[0]},
                },
            )
            webhook = api_client.post(
                "/api/v1/media/webhooks/livekit", content=body, headers=headers
            )
            assert webhook.status_code == 204
        assert removed == [(room, identities[0])]
        failing.clear()

        # Persistent failures are never recorded as done; they keep retrying at the capped backoff.
        failing.add(identities[1])
        async with database.sessions() as session:
            stuck = MediaEviction(
                user_id=user_id,
                room_name=room,
                participant_identity=identities[1],
                created_at=datetime.now(UTC) - timedelta(days=3),
                next_attempt_at=datetime.now(UTC) - timedelta(seconds=1),
                attempts=MAX_RECORDED_ATTEMPTS,
            )
            session.add(stuck)
            await session.commit()
            stuck_id = stuck.id
        before = datetime.now(UTC)
        assert await worker.run_once() == 0
        async with database.sessions() as session:
            still_pending = await session.get(MediaEviction, stuck_id)
            assert still_pending is not None and still_pending.completed_at is None
            assert still_pending.attempts == MAX_RECORDED_ATTEMPTS
            assert still_pending.next_attempt_at >= before + timedelta(
                seconds=MAX_EVICTION_BACKOFF_SECONDS
            )
        failing.clear()
        async with database.sessions() as session:
            await session.execute(
                update(MediaEviction)
                .where(MediaEviction.id == stuck_id)
                .values(next_attempt_at=datetime.now(UTC) - timedelta(seconds=1))
            )
            await session.commit()
        assert await worker.run_once() == 1
        async with database.sessions() as session:
            recovered = await session.get(MediaEviction, stuck_id)
            assert recovered is not None and recovered.completed_at is not None
    finally:
        await database.close()


async def test_voice_reconciliation_evicts_unauthorized_live_participants(
    api_client: TestClient, integration_settings: Settings, monkeypatch: pytest.MonkeyPatch
) -> None:
    community = _community(api_client, names=("mod",))
    server_id = UUID(community.server_id)
    room = voice_channel_room(server_id, UUID(community.voice_id))

    def identity(name: str) -> str:
        session_id = next(
            item["id"]
            for item in api_client.get(
                "/api/v1/auth/sessions", headers=community.headers(name)
            ).json()["items"]
            if item["current"]
        )
        return participant_identity(UUID(community.users[name]), UUID(session_id))

    stranger = participant_identity(uuid7(), uuid7())
    unauthorized = [
        (room, identity("normal")),
        (voice_channel_room(server_id, UUID(community.channel_id)), identity("mod")),
        (voice_channel_room(server_id, uuid7()), identity("mod")),
        (direct_call_room(uuid7()), identity("mod")),
    ]
    live = [
        *unauthorized,
        (room, stranger),
        (room, identity("mod")),
        (room, identity("owner")),
        ("oc_v1_vc_invalid", identity("mod")),
        (room, "not-an-orbitchat-identity"),
    ]
    removed: list[tuple[str, str]] = []
    failing: set[str] = set()

    async def list_room_participants(
        self: LiveKitAdapter, *, room_prefix: str
    ) -> list[tuple[str, str]]:
        assert room_prefix == "oc_v1_"
        return live

    async def remove_participant(
        self: LiveKitAdapter, *, room_name: str, participant_identity: str
    ) -> None:
        removed.append((room_name, participant_identity))
        if participant_identity in failing:
            raise ConnectionError("LiveKit temporarily unavailable")

    monkeypatch.setattr(LiveKitAdapter, "list_room_participants", list_room_participants)
    monkeypatch.setattr(LiveKitAdapter, "remove_participant", remove_participant)
    # No grant or participant row exists: the timed-out user is found only through LiveKit.
    timed_out = api_client.put(
        community.member_path("normal", "/timeout"),
        headers=community.headers("mod"),
        json={"duration_seconds": 60},
    )
    assert timed_out.status_code == 200 and removed == []
    database = Database(integration_settings)
    try:
        worker = VoiceEvictionWorker(database, LiveKitAdapter(integration_settings), poll_seconds=1)
        # A participant whose account no longer exists is removed directly on every pass.
        assert await worker.reconcile_once() == len(unauthorized) + 1
        assert removed == [(room, stranger)]
        failing.add(stranger)
        assert await worker.reconcile_once() == 1
        assert removed == [(room, stranger), (room, stranger)]
        removed.clear()
        assert await worker.run_once() == len(unauthorized)
        assert sorted(removed) == sorted(unauthorized)
        live[:] = [(room, identity("mod"))]
        assert await worker.reconcile_once() == 0
    finally:
        await database.close()


async def test_channel_scoped_message_moderation_is_advertised_and_enforced(
    api_client: TestClient,
) -> None:
    community = _community(api_client, names=("low",))
    other = api_client.post(
        f"/api/v1/servers/{community.server_id}/channels",
        headers=community.headers("owner"),
        json={"type": "text", "name": "other"},
    ).json()
    granted = api_client.put(
        f"/api/v1/channels/{community.channel_id}/permission-overrides/member/"
        f"{community.members['low']}",
        headers=community.headers("owner"),
        json={"allow_permissions": int(Permission.MANAGE_MESSAGES)},
    )
    assert granted.status_code == 200, granted.text
    capabilities = api_client.get(
        f"/api/v1/servers/{community.server_id}/capabilities", headers=community.headers("low")
    ).json()
    assert capabilities["manage_messages"] is False
    assert capabilities["manage_messages_channel_ids"] == [community.channel_id]
    target = community.post_message("normal", "moderated here")
    allowed = api_client.post(
        f"/api/v1/messages/{target}/moderator-delete", headers=community.headers("low"), json={}
    )
    assert allowed.status_code == 204
    elsewhere = api_client.post(
        f"/api/v1/channels/{other['id']}/messages",
        headers={**community.headers("normal"), "Idempotency-Key": "elsewhere"},
        json={"content": "not moderated here"},
    ).json()
    denied = api_client.post(
        f"/api/v1/messages/{elsewhere['id']}/moderator-delete",
        headers=community.headers("low"),
        json={},
    )
    assert denied.status_code == 403
    assert denied.json()["error"]["code"] == "message_delete_denied"
    timed_out = api_client.put(
        community.member_path("low", "/timeout"),
        headers=community.headers("owner"),
        json={"duration_seconds": 60},
    )
    assert timed_out.status_code == 200
    restricted = api_client.get(
        f"/api/v1/servers/{community.server_id}/capabilities", headers=community.headers("low")
    ).json()
    assert restricted["manage_messages_channel_ids"] == []


async def _audit(settings: Settings, action: str | None) -> list[AuditLog]:
    database = Database(settings)
    try:
        async with database.sessions() as session:
            statement = select(AuditLog).order_by(AuditLog.occurred_at, AuditLog.id)
            if action is not None:
                statement = statement.where(AuditLog.action == action)
            return list((await session.scalars(statement)).all())
    finally:
        await database.close()


def _receive_type(
    websocket: WebSocketTestSession, event_type: str, **expected: object
) -> dict[str, Any]:
    deadline = time.monotonic() + 10
    while time.monotonic() < deadline:
        payload = cast(dict[str, Any], websocket.receive_json())
        data = cast(dict[str, Any], payload.get("data") or {})
        if payload.get("type") == event_type and all(
            data.get(key) == value for key, value in expected.items()
        ):
            return payload
    raise AssertionError(f"did not receive {event_type}")


def _receive_error(websocket: WebSocketTestSession, code: str) -> dict[str, Any]:
    for _ in range(30):
        payload = cast(dict[str, Any], websocket.receive_json())
        if payload.get("code") == code:
            return payload
    raise AssertionError(f"did not receive error {code}")
