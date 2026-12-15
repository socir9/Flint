from __future__ import annotations

from concurrent.futures import ThreadPoolExecutor
from datetime import UTC, datetime
from unittest.mock import AsyncMock
from uuid import UUID, uuid4

import pytest
from fastapi.testclient import TestClient
from redis.exceptions import ConnectionError as RedisConnectionError
from sqlalchemy import func, select, update

from orbitchat.app import create_app
from orbitchat.config import Settings
from orbitchat.core.pagination import encode_cursor
from orbitchat.db.models import AuditLog, Message, OutboxEvent, Permission, ReadState
from orbitchat.db.session import Database
from tests.helpers import PASSWORD, authorization, register

pytestmark = pytest.mark.integration


def _account(client: TestClient, username: str) -> tuple[str, str]:
    token, _, _ = register(client, username)
    user_id = client.get("/api/v1/users/me", headers=authorization(token)).json()["id"]
    return token, user_id


def _community_with_member(
    client: TestClient, owner_token: str, member_token: str
) -> tuple[str, str, str]:
    owner_headers = authorization(owner_token)
    server = client.post("/api/v1/servers", headers=owner_headers, json={"name": "Messages"}).json()
    channel = client.post(
        f"/api/v1/servers/{server['id']}/channels",
        headers=owner_headers,
        json={"type": "text", "name": "general"},
    ).json()
    invite = client.post(
        f"/api/v1/servers/{server['id']}/invites", headers=owner_headers, json={}
    ).json()
    joined = client.post(
        f"/api/v1/invites/{invite['code']}/join", headers=authorization(member_token)
    ).json()
    return str(server["id"]), str(channel["id"]), str(joined["member"]["id"])


def _message(
    client: TestClient,
    channel_id: str,
    token: str,
    content: str,
    key: str,
    *,
    reply_to_id: str | None = None,
    client_nonce: str | None = None,
):
    payload: dict[str, str] = {"content": content}
    if reply_to_id is not None:
        payload["reply_to_id"] = reply_to_id
    if client_nonce is not None:
        payload["client_nonce"] = client_nonce
    return client.post(
        f"/api/v1/channels/{channel_id}/messages",
        headers={**authorization(token), "Idempotency-Key": key},
        json=payload,
    )


def test_channel_slowmode_serializes_concurrent_sends(api_client: TestClient) -> None:
    owner_token, _ = _account(api_client, "slowowner")
    member_token, _ = _account(api_client, "slowmember")
    _, channel_id, _ = _community_with_member(api_client, owner_token, member_token)

    setting = api_client.patch(
        f"/api/v1/channels/{channel_id}",
        headers=authorization(owner_token),
        json={"slowmode_seconds": 30},
    )
    assert setting.status_code == 200
    assert setting.json()["slowmode_seconds"] == 30

    def send(index: int):
        return _message(
            api_client, channel_id, member_token, f"Concurrent {index}", f"slow-{index}"
        )

    with ThreadPoolExecutor(max_workers=2) as executor:
        responses = list(executor.map(send, range(2)))
    assert sorted(response.status_code for response in responses) == [201, 429]
    blocked = next(response for response in responses if response.status_code == 429)
    assert blocked.json()["error"]["code"] == "channel_slowmode"

    accepted = next(response for response in responses if response.status_code == 201)
    accepted_index = responses.index(accepted)
    assert (
        _message(
            api_client,
            channel_id,
            member_token,
            f"Concurrent {accepted_index}",
            f"slow-{accepted_index}",
        ).status_code
        == 200
    )
    assert _message(api_client, channel_id, owner_token, "Owner one", "owner-1").status_code == 201
    assert _message(api_client, channel_id, owner_token, "Owner two", "owner-2").status_code == 201


def test_channel_slowmode_bypass_requires_manage_messages_and_survives_reconnect(
    api_client: TestClient,
) -> None:
    owner_token, _ = _account(api_client, "rateowner")
    member_token, _ = _account(api_client, "ratemember")
    server_id, channel_id, member_id = _community_with_member(api_client, owner_token, member_token)
    owner = authorization(owner_token)
    channel_path = f"/api/v1/channels/{channel_id}"
    assert (
        api_client.patch(
            channel_path, headers=authorization(member_token), json={"slowmode_seconds": 30}
        ).status_code
        == 403
    )
    assert (
        api_client.patch(channel_path, headers=owner, json={"slowmode_seconds": 30}).status_code
        == 200
    )

    assert _message(api_client, channel_id, member_token, "First", "rate-first").status_code == 201
    login = api_client.post(
        "/api/v1/auth/login",
        json={"username": "ratemember", "password": PASSWORD, "device_name": "new session"},
    )
    assert login.status_code == 200
    fresh_token = login.json()["access_token"]
    blocked = _message(api_client, channel_id, fresh_token, "Second", "rate-second")
    assert blocked.status_code == 429
    assert blocked.json()["error"]["code"] == "channel_slowmode"
    details = blocked.json()["error"]["details"]
    assert 1 <= details["retry_after_seconds"] <= 30
    assert int(blocked.headers["Retry-After"]) == details["retry_after_seconds"]
    assert datetime.fromisoformat(details["retry_at"]) > datetime.fromisoformat(
        details["server_time"]
    )
    forged = api_client.post(
        f"/api/v1/channels/{channel_id}/messages",
        headers={**authorization(fresh_token), "Idempotency-Key": "rate-forged"},
        json={"content": "Clock spoof", "created_at": "2099-01-01T00:00:00Z"},
    )
    assert forged.status_code == 422

    managed = api_client.post(
        f"/api/v1/servers/{server_id}/roles",
        headers=owner,
        json={
            "name": "Channel manager",
            "permissions": int(
                Permission.VIEW_CHANNEL | Permission.SEND_MESSAGES | Permission.MANAGE_CHANNELS
            ),
        },
    )
    assert managed.status_code == 201
    role_id = managed.json()["id"]
    assert (
        api_client.put(
            f"/api/v1/servers/{server_id}/members/{member_id}/roles/{role_id}", headers=owner
        ).status_code
        == 204
    )
    assert (
        api_client.patch(
            channel_path, headers=authorization(fresh_token), json={"slowmode_seconds": 15}
        ).status_code
        == 200
    )
    assert (
        _message(api_client, channel_id, fresh_token, "Still limited", "rate-third").status_code
        == 429
    )

    elevated = api_client.patch(
        f"/api/v1/roles/{role_id}",
        headers=owner,
        json={
            "permissions": int(
                Permission.VIEW_CHANNEL
                | Permission.SEND_MESSAGES
                | Permission.MANAGE_CHANNELS
                | Permission.MANAGE_MESSAGES
            )
        },
    )
    assert elevated.status_code == 200
    for index in range(2):
        assert (
            _message(
                api_client, channel_id, fresh_token, f"Bypass {index}", f"rate-bypass-{index}"
            ).status_code
            == 201
        )

    admin_token, _ = _account(api_client, "rateadmin")
    invite = api_client.post(f"/api/v1/servers/{server_id}/invites", headers=owner, json={})
    assert invite.status_code == 201
    joined = api_client.post(
        f"/api/v1/invites/{invite.json()['code']}/join", headers=authorization(admin_token)
    )
    assert joined.status_code == 200
    admin_role = api_client.post(
        f"/api/v1/servers/{server_id}/roles",
        headers=owner,
        json={"name": "Admin", "permissions": int(Permission.ADMINISTRATOR)},
    )
    assert admin_role.status_code == 201
    assert (
        api_client.put(
            f"/api/v1/servers/{server_id}/members/{joined.json()['member']['id']}/roles/{admin_role.json()['id']}",
            headers=owner,
        ).status_code
        == 204
    )
    for index in range(2):
        assert (
            _message(
                api_client, channel_id, admin_token, f"Admin {index}", f"rate-admin-{index}"
            ).status_code
            == 201
        )

    restricted = api_client.patch(
        f"/api/v1/roles/{role_id}",
        headers=owner,
        json={
            "permissions": int(
                Permission.VIEW_CHANNEL | Permission.SEND_MESSAGES | Permission.MANAGE_CHANNELS
            )
        },
    )
    assert restricted.status_code == 200
    assert (
        _message(api_client, channel_id, member_token, "No bypass", "rate-nobypass").status_code
        == 429
    )
    assert (
        api_client.patch(channel_path, headers=owner, json={"slowmode_seconds": 0}).status_code
        == 200
    )
    assert (
        _message(api_client, channel_id, member_token, "Limit off", "rate-off").status_code == 201
    )
    assert (
        api_client.patch(channel_path, headers=owner, json={"slowmode_seconds": 30}).status_code
        == 200
    )
    assert (
        _message(api_client, channel_id, member_token, "Limit back", "rate-on").status_code == 429
    )


async def test_concurrent_idempotency_pagination_replies_and_outbox_order(
    api_client: TestClient, integration_settings: Settings
) -> None:
    owner_token, owner_id = _account(api_client, "owner")
    bob_token, _ = _account(api_client, "bob")
    _, channel_id, _ = _community_with_member(api_client, owner_token, bob_token)

    def duplicate_send() -> tuple[int, dict[str, object]]:
        response = _message(
            api_client,
            channel_id,
            owner_token,
            "Concurrent hello",
            "same-retry-key",
            client_nonce="desktop-42",
        )
        return response.status_code, response.json()

    with ThreadPoolExecutor(max_workers=2) as executor:
        results = list(executor.map(lambda _: duplicate_send(), range(2)))
    assert sorted(status for status, _ in results) == [200, 201]
    assert len({str(payload["id"]) for _, payload in results}) == 1
    first_message_id = str(results[0][1]["id"])

    mismatch = _message(
        api_client,
        channel_id,
        owner_token,
        "Different content",
        "same-retry-key",
        client_nonce="desktop-42",
    )
    assert mismatch.status_code == 409
    assert mismatch.json()["error"]["code"] == "idempotency_conflict"

    second = _message(api_client, channel_id, bob_token, "Second", "bob-second")
    third = _message(
        api_client,
        channel_id,
        owner_token,
        "Reply",
        "owner-reply",
        reply_to_id=second.json()["id"],
    )
    assert second.status_code == 201
    assert third.status_code == 201
    first_page = api_client.get(
        f"/api/v1/channels/{channel_id}/messages",
        headers=authorization(owner_token),
        params={"limit": 2},
    )
    assert first_page.status_code == 200
    assert len(first_page.json()["items"]) == 2
    assert first_page.json()["next_cursor"]
    second_page = api_client.get(
        f"/api/v1/channels/{channel_id}/messages",
        headers=authorization(owner_token),
        params={"limit": 2, "cursor": first_page.json()["next_cursor"]},
    )
    assert [item["id"] for item in second_page.json()["items"]] == [first_message_id]
    assert second_page.json()["next_cursor"] is None
    bad_cursor = api_client.get(
        f"/api/v1/channels/{channel_id}/messages",
        headers=authorization(owner_token),
        params={"cursor": "tampered"},
    )
    assert bad_cursor.status_code == 400

    database = Database(integration_settings)
    try:
        async with database.sessions() as session:
            message_count = await session.scalar(
                select(func.count(Message.id)).where(Message.idempotency_key == "same-retry-key")
            )
            assert message_count == 1
            events = list(
                (
                    await session.scalars(
                        select(OutboxEvent)
                        .where(
                            OutboxEvent.recipient_user_id == owner_id,
                            OutboxEvent.event_type == "message.created",
                        )
                        .order_by(OutboxEvent.sequence)
                    )
                ).all()
            )
            assert len(events) == 3
            assert [event.sequence for event in events] == sorted(
                {event.sequence for event in events}
            )
    finally:
        await database.close()


def test_edit_delete_reactions_and_monotonic_read_state(api_client: TestClient) -> None:
    owner_token, _ = _account(api_client, "owner")
    bob_token, _ = _account(api_client, "bob")
    _, channel_id, _ = _community_with_member(api_client, owner_token, bob_token)
    older = _message(api_client, channel_id, owner_token, "Older", "older").json()
    newer = _message(api_client, channel_id, bob_token, "Newer", "newer").json()

    assert (
        api_client.patch(
            f"/api/v1/messages/{older['id']}",
            headers=authorization(bob_token),
            json={"content": "Not mine"},
        ).status_code
        == 403
    )
    edited = api_client.patch(
        f"/api/v1/messages/{older['id']}",
        headers=authorization(owner_token),
        json={"content": "  Edited safely  "},
    )
    assert edited.status_code == 200
    assert edited.json()["content"] == "Edited safely"
    assert edited.json()["edited_at"] is not None

    reaction = api_client.post(
        f"/api/v1/messages/{older['id']}/reactions",
        headers=authorization(bob_token),
        json={"emoji": " 🚀 "},
    )
    assert reaction.status_code == 201
    assert reaction.json()["emoji"] == "🚀"
    duplicate = api_client.post(
        f"/api/v1/messages/{older['id']}/reactions",
        headers=authorization(bob_token),
        json={"emoji": "🚀"},
    )
    assert duplicate.status_code == 201
    fetched = api_client.get(f"/api/v1/messages/{older['id']}", headers=authorization(owner_token))
    assert len(fetched.json()["reactions"]) == 1
    assert (
        api_client.delete(
            f"/api/v1/messages/{older['id']}/reactions/%F0%9F%9A%80",
            headers=authorization(bob_token),
        ).status_code
        == 204
    )
    assert (
        api_client.delete(
            f"/api/v1/messages/{older['id']}/reactions/%F0%9F%9A%80",
            headers=authorization(bob_token),
        ).status_code
        == 404
    )

    latest_state = api_client.put(
        f"/api/v1/channels/{channel_id}/read-state",
        headers=authorization(owner_token),
        json={"last_read_message_id": newer["id"]},
    )
    assert latest_state.status_code == 200
    older_state = api_client.put(
        f"/api/v1/channels/{channel_id}/read-state",
        headers=authorization(owner_token),
        json={"last_read_message_id": older["id"]},
    )
    assert older_state.status_code == 200
    assert older_state.json()["last_read_message_id"] == newer["id"]

    # Owners have every permission and may moderate another member's message.
    assert (
        api_client.delete(
            f"/api/v1/messages/{newer['id']}", headers=authorization(owner_token)
        ).status_code
        == 204
    )
    tombstone = api_client.get(
        f"/api/v1/messages/{newer['id']}", headers=authorization(bob_token)
    ).json()
    assert tombstone["content"] is None
    assert tombstone["deleted_at"] is not None
    assert (
        api_client.delete(
            f"/api/v1/messages/{newer['id']}", headers=authorization(owner_token)
        ).status_code
        == 204
    )
    assert (
        api_client.patch(
            f"/api/v1/messages/{newer['id']}",
            headers=authorization(bob_token),
            json={"content": "Cannot revive"},
        ).status_code
        == 409
    )


def test_reply_scope_input_and_horizontal_authorization(api_client: TestClient) -> None:
    owner_token, _ = _account(api_client, "owner")
    bob_token, _ = _account(api_client, "bob")
    outsider_token, _ = _account(api_client, "outsider")
    server_id, first_channel_id, _ = _community_with_member(api_client, owner_token, bob_token)
    second_channel = api_client.post(
        f"/api/v1/servers/{server_id}/channels",
        headers=authorization(owner_token),
        json={"type": "text", "name": "other"},
    ).json()
    other = _message(
        api_client, second_channel["id"], owner_token, "Other scope", "other-scope"
    ).json()
    cross_reply = _message(
        api_client,
        first_channel_id,
        owner_token,
        "Bad reply",
        "bad-reply",
        reply_to_id=other["id"],
    )
    assert cross_reply.status_code == 422
    assert cross_reply.json()["error"]["code"] == "invalid_reply_target"
    assert _message(api_client, first_channel_id, owner_token, "Missing key", "").status_code == 422
    assert (
        api_client.post(
            f"/api/v1/channels/{first_channel_id}/messages",
            headers=authorization(owner_token),
            json={"content": "No idempotency header"},
        ).status_code
        == 422
    )
    assert (
        _message(api_client, first_channel_id, owner_token, "   ", "blank-content").status_code
        == 422
    )
    assert (
        api_client.get(
            f"/api/v1/messages/{other['id']}", headers=authorization(outsider_token)
        ).status_code
        == 404
    )
    assert api_client.get(f"/api/v1/channels/{first_channel_id}/messages").status_code == 401


async def test_message_target_failures_permissions_cursor_and_read_state_transitions(
    api_client: TestClient, integration_settings: Settings
) -> None:
    owner_token, _ = _account(api_client, "owner")
    bob_token, _ = _account(api_client, "bob")
    owner_headers = authorization(owner_token)
    bob_headers = authorization(bob_token)
    server_id, channel_id, bob_member_id = _community_with_member(
        api_client, owner_token, bob_token
    )
    missing_id = str(uuid4())

    missing_requests = [
        api_client.get(f"/api/v1/channels/{missing_id}/messages", headers=owner_headers),
        api_client.post(
            f"/api/v1/channels/{missing_id}/messages",
            headers={**owner_headers, "Idempotency-Key": "missing-channel"},
            json={"content": "No target"},
        ),
        api_client.get(
            f"/api/v1/direct-conversations/{missing_id}/messages", headers=owner_headers
        ),
        api_client.post(
            f"/api/v1/direct-conversations/{missing_id}/messages",
            headers={**owner_headers, "Idempotency-Key": "missing-direct"},
            json={"content": "No target"},
        ),
    ]
    assert [
        (response.status_code, response.json()["error"]["code"]) for response in missing_requests
    ] == [
        (404, "channel_not_found"),
        (404, "channel_not_found"),
        (404, "conversation_not_found"),
        (404, "conversation_not_found"),
    ]

    first = _message(api_client, channel_id, owner_token, "First", "first-state")
    second = _message(api_client, channel_id, owner_token, "Second", "second-state")
    assert first.status_code == second.status_code == 201

    missing_message_requests = [
        api_client.get(f"/api/v1/messages/{missing_id}", headers=owner_headers),
        api_client.patch(
            f"/api/v1/messages/{missing_id}",
            headers=owner_headers,
            json={"content": "Still absent"},
        ),
        api_client.delete(f"/api/v1/messages/{missing_id}", headers=owner_headers),
        api_client.post(
            f"/api/v1/messages/{missing_id}/reactions",
            headers=owner_headers,
            json={"emoji": "👍"},
        ),
    ]
    assert [
        (response.status_code, response.json()["error"]["code"])
        for response in missing_message_requests
    ] == [(404, "message_not_found")] * 4

    denied_delete = api_client.delete(f"/api/v1/messages/{first.json()['id']}", headers=bob_headers)
    assert denied_delete.status_code == 403
    assert denied_delete.json()["error"]["code"] == "message_delete_denied"
    preserved = api_client.get(
        f"/api/v1/messages/{first.json()['id']}", headers=owner_headers
    ).json()
    assert preserved["content"] == "First"
    assert preserved["deleted_at"] is None

    first_state = api_client.put(
        f"/api/v1/channels/{channel_id}/read-state",
        headers=bob_headers,
        json={"last_read_message_id": first.json()["id"]},
    )
    forward_state = api_client.put(
        f"/api/v1/channels/{channel_id}/read-state",
        headers=bob_headers,
        json={"last_read_message_id": second.json()["id"]},
    )
    assert first_state.status_code == forward_state.status_code == 200
    assert forward_state.json()["last_read_message_id"] == second.json()["id"]

    other_channel = api_client.post(
        f"/api/v1/servers/{server_id}/channels",
        headers=owner_headers,
        json={"type": "text", "name": "other-state"},
    ).json()
    other_message = _message(
        api_client, other_channel["id"], owner_token, "Other", "other-state"
    ).json()
    wrong_scope = api_client.put(
        f"/api/v1/channels/{channel_id}/read-state",
        headers=bob_headers,
        json={"last_read_message_id": other_message["id"]},
    )
    assert wrong_scope.status_code == 422
    assert wrong_scope.json()["error"]["code"] == "invalid_read_state"

    database = Database(integration_settings)
    try:
        async with database.sessions() as session:
            state = await session.scalar(
                select(ReadState).where(ReadState.id == first_state.json()["id"])
            )
            assert state is not None
            state.last_read_message_id = None
            await session.commit()
        restored_state = api_client.put(
            f"/api/v1/channels/{channel_id}/read-state",
            headers=bob_headers,
            json={"last_read_message_id": second.json()["id"]},
        )
        assert restored_state.status_code == 200
        assert restored_state.json()["last_read_message_id"] == second.json()["id"]
    finally:
        await database.close()

    read_only = api_client.put(
        f"/api/v1/channels/{channel_id}/permission-overrides/member/{bob_member_id}",
        headers=owner_headers,
        json={"deny_permissions": int(Permission.SEND_MESSAGES)},
    )
    assert read_only.status_code == 200
    assert (
        api_client.get(f"/api/v1/channels/{channel_id}/messages", headers=bob_headers).status_code
        == 200
    )
    denied_send = _message(api_client, channel_id, bob_token, "Denied", "denied-send")
    assert denied_send.status_code == 403
    assert denied_send.json()["error"]["code"] == "permission_denied"

    hidden = api_client.put(
        f"/api/v1/channels/{channel_id}/permission-overrides/member/{bob_member_id}",
        headers=owner_headers,
        json={"deny_permissions": int(Permission.VIEW_CHANNEL)},
    )
    assert hidden.status_code == 200
    hidden_history = api_client.get(f"/api/v1/channels/{channel_id}/messages", headers=bob_headers)
    assert hidden_history.status_code == 404
    assert hidden_history.json()["error"]["code"] == "channel_not_found"

    naive_cursor = encode_cursor(
        {"created_at": "2026-01-01T00:00:00", "id": str(uuid4())}, integration_settings
    )
    invalid_cursor = api_client.get(
        f"/api/v1/channels/{channel_id}/messages",
        headers=owner_headers,
        params={"cursor": naive_cursor},
    )
    assert invalid_cursor.status_code == 400
    assert invalid_cursor.json()["error"]["code"] == "invalid_cursor"

    author_delete = api_client.delete(
        f"/api/v1/messages/{first.json()['id']}", headers=owner_headers
    )
    assert author_delete.status_code == 204
    deleted = api_client.get(f"/api/v1/messages/{first.json()['id']}", headers=owner_headers).json()
    assert deleted["content"] is None
    assert deleted["deleted_at"] is not None


async def test_direct_messages_respect_blocks_and_membership(
    api_client: TestClient, integration_settings: Settings
) -> None:
    alice_token, alice_id = _account(api_client, "alice")
    bob_token, bob_id = _account(api_client, "bob")
    outsider_token, _ = _account(api_client, "outsider")
    alice_headers = authorization(alice_token)
    bob_headers = authorization(bob_token)
    friend_request = api_client.post(
        "/api/v1/friends/requests",
        headers=alice_headers,
        json={"recipient_id": bob_id},
    ).json()
    assert (
        api_client.post(
            f"/api/v1/friends/requests/{friend_request['id']}/accept", headers=bob_headers
        ).status_code
        == 200
    )
    conversation = api_client.post(
        "/api/v1/direct-conversations",
        headers=alice_headers,
        json={"participant_id": bob_id},
    ).json()
    conversation_id = conversation["id"]
    first = api_client.post(
        f"/api/v1/direct-conversations/{conversation_id}/messages",
        headers={**alice_headers, "Idempotency-Key": "dm-one"},
        json={"content": "Private hello", "client_nonce": "alice-1"},
    )
    assert first.status_code == 201, first.text
    path = f"/api/v1/messages/{first.json()['id']}"
    assert api_client.delete(path, headers=authorization(outsider_token)).status_code == 404
    edit = api_client.patch(path, headers=bob_headers, json={"content": "not mine"})
    assert edit.status_code == 403
    assert edit.json()["error"]["code"] == "message_edit_denied"
    assert (
        api_client.get(f"/api/v1/messages/{first.json()['id']}", headers=alice_headers).json()[
            "content"
        ]
        == "Private hello"
    )
    assert (
        api_client.get(
            f"/api/v1/direct-conversations/{conversation_id}/messages",
            headers=bob_headers,
        ).status_code
        == 200
    )
    assert (
        api_client.get(
            f"/api/v1/messages/{first.json()['id']}", headers=authorization(outsider_token)
        ).status_code
        == 404
    )
    read = api_client.put(
        f"/api/v1/direct-conversations/{conversation_id}/read-state",
        headers=bob_headers,
        json={"last_read_message_id": first.json()["id"]},
    )
    assert read.status_code == 200
    assert read.json()["direct_conversation_id"] == conversation_id

    # A recipient's retry must not duplicate events or audit records.
    for _ in range(2):
        assert api_client.delete(path, headers=bob_headers).status_code == 204
    for headers in (alice_headers, bob_headers):
        deleted = api_client.get(path, headers=headers).json()
        assert deleted["deleted_at"] is not None
        assert deleted["content"] is None
        assert deleted["author_id"] == alice_id

    database = Database(integration_settings)
    try:
        async with database.sessions() as session:
            events = list(
                await session.scalars(
                    select(OutboxEvent).where(OutboxEvent.event_type == "message.deleted")
                )
            )
            assert len(events) == 2
            assert {str(event.recipient_user_id) for event in events} == {alice_id, bob_id}
            assert all(event.data["message_id"] == first.json()["id"] for event in events)
            audit = (
                await session.scalars(
                    select(AuditLog).where(
                        AuditLog.action == "message.deleted",
                        AuditLog.target_id == UUID(first.json()["id"]),
                    )
                )
            ).one()
            assert str(audit.actor_id) == bob_id
            assert audit.server_id is None
    finally:
        await database.close()

    assert api_client.post(f"/api/v1/blocks/{alice_id}", headers=bob_headers).status_code == 204
    blocked = api_client.post(
        f"/api/v1/direct-conversations/{conversation_id}/messages",
        headers={**alice_headers, "Idempotency-Key": "blocked-send"},
        json={"content": "Should fail"},
    )
    assert blocked.status_code == 403
    assert blocked.json()["error"]["code"] == "relationship_blocked"
    assert (
        api_client.post(
            f"/api/v1/messages/{first.json()['id']}/reactions",
            headers=alice_headers,
            json={"emoji": "👋"},
        ).status_code
        == 403
    )
    # Existing history remains available to both original participants.
    assert (
        api_client.get(
            f"/api/v1/direct-conversations/{conversation_id}/messages", headers=alice_headers
        ).status_code
        == 200
    )


async def test_history_cursor_keeps_tied_timestamps_and_deleted_rows(
    api_client: TestClient, integration_settings: Settings
) -> None:
    owner, _ = _account(api_client, "tied.owner")
    member, _ = _account(api_client, "tied.reader")
    server_id, channel, _ = _community_with_member(api_client, owner, member)
    headers = authorization(owner)
    other = api_client.post(
        f"/api/v1/servers/{server_id}/channels",
        headers=headers,
        json={"type": "text", "name": "other"},
    ).json()["id"]
    ids = [
        _message(api_client, channel, owner, str(i), f"history-{i}").json()["id"] for i in range(5)
    ]
    elsewhere = _message(api_client, other, owner, "different scope", "different").json()["id"]
    assert api_client.delete(f"/api/v1/messages/{ids[2]}", headers=headers).status_code == 204
    database = Database(integration_settings)
    try:
        async with database.sessions() as session:
            await session.execute(
                update(Message)
                .where(Message.id.in_([UUID(message_id) for message_id in [*ids, elsewhere]]))
                .values(created_at=datetime(2026, 12, 1, tzinfo=UTC))
            )
            await session.commit()
    finally:
        await database.close()

    url = f"/api/v1/channels/{channel}/messages"
    all_items: list[str] = []
    cursor = None
    for _ in range(3):
        params = {"limit": "2"}
        if cursor:
            params["cursor"] = cursor
        page = api_client.get(url, headers=authorization(member), params=params)
        assert page.status_code == 200, page.text
        body = page.json()
        all_items.extend(item["id"] for item in body["items"])
        cursor = body["next_cursor"]
    assert all_items == sorted(ids, reverse=True)
    assert elsewhere not in all_items
    assert cursor is None


@pytest.mark.parametrize(("mode", "expected"), [("observe", 201), ("enforce", 429)])
def test_mutation_budget_is_shared_by_devices_and_exact_retry_is_free(
    integration_settings: Settings, mode: str, expected: int
) -> None:
    settings = integration_settings.model_copy(
        update={"message_budget_mode": mode, "message_budget_attempts": 1}
    )
    with TestClient(create_app(settings)) as client:
        owner, _ = _account(client, "budget.owner")
        member, _ = _account(client, "budget.peer")
        _, channel, _ = _community_with_member(client, owner, member)
        login = client.post(
            "/api/v1/auth/login",
            json={
                "username": "budget.owner",
                "password": PASSWORD,
                "device_name": "other device",
            },
        )
        assert login.status_code == 200, login.text
        second_device = login.json()["access_token"]
        first = _message(client, channel, owner, "first", "first")
        assert first.status_code == 201
        second = _message(client, channel, second_device, "second", "second")
        assert second.status_code == expected
        if mode == "enforce":
            assert second.json()["error"]["code"] == "message_budget_exceeded"
            assert int(second.headers["retry-after"]) >= 1
            message_path = f"/api/v1/messages/{first.json()['id']}"
            assert (
                client.patch(
                    message_path, headers=authorization(owner), json={"content": "changed"}
                ).status_code
                == 429
            )
            assert (
                client.post(
                    message_path + "/reactions", headers=authorization(owner), json={"emoji": "👍"}
                ).status_code
                == 429
            )
            assert client.delete(message_path, headers=authorization(owner)).status_code == 429
        exact = _message(client, channel, second_device, "first", "first")
        assert exact.status_code == 200
        assert exact.json()["id"] == first.json()["id"]
        independent = _message(client, channel, member, "other account", "other")
        assert independent.status_code == 201


@pytest.mark.parametrize("mode", ["observe", "enforce"])
def test_message_budget_is_independent_of_redis_transport(
    integration_settings: Settings, mode: str, monkeypatch: pytest.MonkeyPatch
) -> None:
    settings = integration_settings.model_copy(
        update={"message_budget_mode": mode, "message_budget_attempts": 1}
    )
    app = create_app(settings)
    with TestClient(app) as client:
        owner, _ = _account(client, "budget.failure.owner")
        member, _ = _account(client, "budget.failure.peer")
        _, channel, _ = _community_with_member(client, owner, member)
        monkeypatch.setattr(
            app.state.resources.redis,
            "rate_limit",
            AsyncMock(side_effect=RedisConnectionError("fixture outage")),
        )
        result = _message(client, channel, owner, "new", "new")
        assert result.status_code == 201
        second = _message(client, channel, owner, "second", "second")
        assert second.status_code == (429 if mode == "enforce" else 201)
        app.state.resources.redis.rate_limit.assert_not_awaited()


def test_message_budget_reservation_rolls_back_with_mutation(
    integration_settings: Settings, monkeypatch: pytest.MonkeyPatch
) -> None:
    settings = integration_settings.model_copy(
        update={"message_budget_mode": "enforce", "message_budget_attempts": 1}
    )
    from orbitchat.messages import service

    with TestClient(create_app(settings), raise_server_exceptions=False) as client:
        owner, _ = _account(client, "budget.rollback.owner")
        member, _ = _account(client, "budget.rollback.peer")
        _, channel, _ = _community_with_member(client, owner, member)

        with monkeypatch.context() as patch:
            patch.setattr(
                service, "enqueue_events", AsyncMock(side_effect=RuntimeError("test rollback"))
            )
            failed = _message(client, channel, owner, "new", "one")
        assert failed.status_code == 500

        retried = _message(client, channel, owner, "new", "one")
        assert retried.status_code == 201
        rejected = _message(client, channel, owner, "extra", "two")
        assert rejected.status_code == 429
