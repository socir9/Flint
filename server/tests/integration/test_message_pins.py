from __future__ import annotations

from concurrent.futures import ThreadPoolExecutor
from typing import Any
from uuid import UUID

import pytest
from fastapi.testclient import TestClient
from sqlalchemy import select

from orbitchat.config import Settings
from orbitchat.db.models import MessagePin, OutboxEvent, Permission
from orbitchat.db.session import Database
from tests.helpers import authorization
from tests.integration.test_media_api import _direct_conversation
from tests.integration.test_messages_api import _account, _community_with_member, _message

pytestmark = pytest.mark.integration


def _direct_message(
    client: TestClient, conversation_id: str, token: str, content: str, key: str
) -> dict[str, Any]:
    response = client.post(
        f"/api/v1/direct-conversations/{conversation_id}/messages",
        headers={**authorization(token), "Idempotency-Key": key},
        json={"content": content},
    )
    assert response.status_code == 201, response.text
    return response.json()


async def test_channel_pins_enforce_permissions_page_safely_and_publish_realtime(
    api_client: TestClient,
    integration_settings: Settings,
) -> None:
    owner, owner_id = _account(api_client, "pin_owner")
    member, member_id = _account(api_client, "pin_member")
    outsider, outsider_id = _account(api_client, "pin_outsider")
    server_id, channel_id, _member_record_id = _community_with_member(api_client, owner, member)
    first = _message(api_client, channel_id, member, "Pinned message one", "pin-one").json()
    second = _message(api_client, channel_id, owner, "Pinned message two", "pin-two").json()

    denied = api_client.put(f"/api/v1/messages/{first['id']}/pin", headers=authorization(member))
    assert denied.status_code == 403
    first_pin = api_client.put(f"/api/v1/messages/{first['id']}/pin", headers=authorization(owner))
    assert first_pin.status_code == 200, first_pin.text
    assert first_pin.json()["is_pinned"] is True
    replay = api_client.put(f"/api/v1/messages/{first['id']}/pin", headers=authorization(owner))
    assert replay.status_code == 200
    assert replay.json()["pinned_at"] == first_pin.json()["pinned_at"]
    second_pin = api_client.put(
        f"/api/v1/messages/{second['id']}/pin", headers=authorization(owner)
    )
    assert second_pin.status_code == 200

    page = api_client.get(
        f"/api/v1/channels/{channel_id}/pins",
        headers=authorization(member),
        params={"limit": 1},
    )
    assert page.status_code == 200, page.text
    assert len(page.json()["items"]) == 1
    assert page.json()["next_cursor"]
    next_page = api_client.get(
        f"/api/v1/channels/{channel_id}/pins",
        headers=authorization(member),
        params={"limit": 1, "cursor": page.json()["next_cursor"]},
    )
    assert next_page.status_code == 200
    assert next_page.json()["items"][0]["message_id"] != page.json()["items"][0]["message_id"]
    assert next_page.json()["next_cursor"] is None
    visible = api_client.get(
        f"/api/v1/channels/{channel_id}/pins", headers=authorization(member)
    ).json()["items"]
    assert {item["message_id"] for item in visible} == {first["id"], second["id"]}
    assert all(item["scope_name"] == "general" for item in visible)
    assert all(item["server_id"] == server_id for item in visible)
    assert {item["author"]["username"] for item in visible} == {"pin_member", "pin_owner"}
    assert (
        api_client.get(
            f"/api/v1/direct-conversations/{_direct_conversation(api_client, owner, member)}/pins",
            headers=authorization(member),
            params={"cursor": page.json()["next_cursor"]},
        ).status_code
        == 400
    )
    assert (
        api_client.get(
            f"/api/v1/channels/{channel_id}/pins", headers=authorization(outsider)
        ).status_code
        == 404
    )
    assert (
        api_client.put(
            f"/api/v1/messages/{first['id']}/pin", headers=authorization(outsider)
        ).status_code
        == 404
    )

    messages = api_client.get(
        f"/api/v1/channels/{channel_id}/messages", headers=authorization(member)
    ).json()["items"]
    assert next(item for item in messages if item["id"] == first["id"])["is_pinned"] is True
    assert (
        api_client.delete(
            f"/api/v1/messages/{second['id']}", headers=authorization(owner)
        ).status_code
        == 204
    )
    tombstone = next(
        item
        for item in api_client.get(
            f"/api/v1/channels/{channel_id}/pins", headers=authorization(member)
        ).json()["items"]
        if item["message_id"] == second["id"]
    )
    assert tombstone["content"] is None
    assert tombstone["author"] is None
    assert tombstone["author_id"] is None
    assert tombstone["deleted_at"] is not None

    assert (
        api_client.delete(
            f"/api/v1/messages/{first['id']}/pin", headers=authorization(member)
        ).status_code
        == 403
    )
    assert (
        api_client.delete(
            f"/api/v1/messages/{first['id']}/pin", headers=authorization(owner)
        ).status_code
        == 204
    )
    assert (
        api_client.delete(
            f"/api/v1/messages/{second['id']}/pin", headers=authorization(owner)
        ).status_code
        == 204
    )
    assert (
        api_client.delete(
            f"/api/v1/messages/{first['id']}/pin", headers=authorization(owner)
        ).status_code
        == 204
    )

    database = Database(integration_settings)
    try:
        async with database.sessions() as session:
            pins = list((await session.scalars(select(MessagePin))).all())
            events = list(
                (
                    await session.scalars(
                        select(OutboxEvent).where(OutboxEvent.event_type == "message.pin_updated")
                    )
                ).all()
            )
    finally:
        await database.close()
    assert pins == []
    relevant = [
        event for event in events if event.data.get("message_id") in {first["id"], second["id"]}
    ]
    assert len(relevant) == 8
    assert {event.recipient_user_id for event in relevant} == {UUID(owner_id), UUID(member_id)}
    assert not any(event.recipient_user_id == UUID(outsider_id) for event in relevant)


async def test_channel_pin_permission_is_rechecked_after_member_role_removal(
    api_client: TestClient,
) -> None:
    owner, _ = _account(api_client, "pin_revoke_owner")
    member, _ = _account(api_client, "pin_revoke_member")
    server_id, channel_id, member_id = _community_with_member(api_client, owner, member)
    role = api_client.post(
        f"/api/v1/servers/{server_id}/roles",
        headers=authorization(owner),
        json={
            "name": "Pin manager",
            "permissions": int(
                Permission.VIEW_CHANNEL | Permission.SEND_MESSAGES | Permission.MANAGE_MESSAGES
            ),
        },
    )
    assert role.status_code == 201, role.text
    role_id = role.json()["id"]
    assigned = api_client.put(
        f"/api/v1/servers/{server_id}/members/{member_id}/roles/{role_id}",
        headers=authorization(owner),
    )
    assert assigned.status_code == 204

    first = _message(api_client, channel_id, member, "Pin before revoke", "pin-revoke-first")
    second = _message(api_client, channel_id, member, "Pin after revoke", "pin-revoke-second")
    assert first.status_code == second.status_code == 201
    first_id = first.json()["id"]
    second_id = second.json()["id"]
    pinned = api_client.put(f"/api/v1/messages/{first_id}/pin", headers=authorization(member))
    assert pinned.status_code == 200, pinned.text

    removed = api_client.delete(
        f"/api/v1/servers/{server_id}/members/{member_id}/roles/{role_id}",
        headers=authorization(owner),
    )
    assert removed.status_code == 204
    denied_pin = api_client.put(f"/api/v1/messages/{second_id}/pin", headers=authorization(member))
    assert denied_pin.status_code == 403
    denied_unpin = api_client.delete(
        f"/api/v1/messages/{first_id}/pin", headers=authorization(member)
    )
    assert denied_unpin.status_code == 403
    remaining = api_client.get(f"/api/v1/channels/{channel_id}/pins", headers=authorization(member))
    assert remaining.status_code == 200, remaining.text
    assert [item["message_id"] for item in remaining.json()["items"]] == [first_id]


async def test_channel_pin_message_ids_are_isolated_between_servers(api_client: TestClient) -> None:
    primary_owner, _ = _account(api_client, "pin_scope_primary_owner")
    scoped_member, _ = _account(api_client, "pin_scope_member")
    foreign_owner, _ = _account(api_client, "pin_scope_foreign_owner")
    _community_with_member(api_client, primary_owner, scoped_member)
    _foreign_server_id, foreign_channel_id, _foreign_member_id = _community_with_member(
        api_client, foreign_owner, primary_owner
    )
    foreign_message = _message(
        api_client, foreign_channel_id, foreign_owner, "Foreign scope pin target", "pin-foreign"
    )
    assert foreign_message.status_code == 201, foreign_message.text
    foreign_message_id = foreign_message.json()["id"]

    denied_pin = api_client.put(
        f"/api/v1/messages/{foreign_message_id}/pin", headers=authorization(scoped_member)
    )
    assert denied_pin.status_code == 404
    denied_list = api_client.get(
        f"/api/v1/channels/{foreign_channel_id}/pins", headers=authorization(scoped_member)
    )
    assert denied_list.status_code == 404


async def test_concurrent_channel_pins_create_one_pin_and_outbox_transition(
    api_client: TestClient,
    integration_settings: Settings,
) -> None:
    owner, owner_id = _account(api_client, "pin_concurrent_owner")
    member, member_id = _account(api_client, "pin_concurrent_member")
    _server_id, channel_id, _member_record_id = _community_with_member(api_client, owner, member)
    message = _message(api_client, channel_id, member, "Concurrent pin target", "pin-concurrent")
    assert message.status_code == 201, message.text
    message_id = UUID(message.json()["id"])

    def pin_message(_index: int):
        return api_client.put(f"/api/v1/messages/{message_id}/pin", headers=authorization(owner))

    with ThreadPoolExecutor(max_workers=2) as executor:
        responses = list(executor.map(pin_message, range(2)))
    assert [response.status_code for response in responses] == [200, 200]
    payloads = [response.json() for response in responses]
    assert all(payload["is_pinned"] is True for payload in payloads)
    assert len({payload["pinned_at"] for payload in payloads}) == 1

    database = Database(integration_settings)
    try:
        async with database.sessions() as session:
            pins = list(
                (
                    await session.scalars(
                        select(MessagePin).where(MessagePin.message_id == message_id)
                    )
                ).all()
            )
            events = list(
                (
                    await session.scalars(
                        select(OutboxEvent).where(OutboxEvent.event_type == "message.pin_updated")
                    )
                ).all()
            )
    finally:
        await database.close()
    assert len(pins) == 1
    relevant = [event for event in events if event.data.get("message_id") == str(message_id)]
    assert len(relevant) == 2
    assert {event.recipient_user_id for event in relevant} == {UUID(owner_id), UUID(member_id)}


async def test_direct_conversation_participants_can_pin_but_other_accounts_cannot(
    api_client: TestClient,
) -> None:
    owner, _ = _account(api_client, "dm_pin_owner")
    member, _ = _account(api_client, "dm_pin_member")
    outsider, _ = _account(api_client, "dm_pin_outsider")
    conversation_id = _direct_conversation(api_client, owner, member)
    message = _direct_message(
        api_client, conversation_id, owner, "A useful direct message", "dm-pin-one"
    )

    pinned = api_client.put(f"/api/v1/messages/{message['id']}/pin", headers=authorization(member))
    assert pinned.status_code == 200, pinned.text
    listed = api_client.get(
        f"/api/v1/direct-conversations/{conversation_id}/pins",
        headers=authorization(member),
    )
    assert listed.status_code == 200, listed.text
    assert listed.json()["items"][0]["content"] == "A useful direct message"
    assert listed.json()["items"][0]["scope_kind"] == "conversation"
    assert (
        api_client.get(
            f"/api/v1/direct-conversations/{conversation_id}/pins",
            headers=authorization(outsider),
        ).status_code
        == 404
    )


async def test_direct_pin_hides_author_who_blocked_the_viewer(api_client: TestClient) -> None:
    author, _ = _account(api_client, "pin_blocking_author")
    viewer, viewer_id = _account(api_client, "pin_blocked_viewer")
    conversation_id = _direct_conversation(api_client, author, viewer)
    message = _direct_message(api_client, conversation_id, author, "Private pin", "pin-blocked")
    pinned = api_client.put(f"/api/v1/messages/{message['id']}/pin", headers=authorization(author))
    assert pinned.status_code == 200, pinned.text
    assert (
        api_client.post(f"/api/v1/blocks/{viewer_id}", headers=authorization(author)).status_code
        == 204
    )

    listed = api_client.get(
        f"/api/v1/direct-conversations/{conversation_id}/pins",
        headers=authorization(viewer),
    )
    assert listed.status_code == 200, listed.text
    item = listed.json()["items"][0]
    assert item["message_id"] == message["id"]
    assert item["author"] is None
    assert item["author_id"] is None
