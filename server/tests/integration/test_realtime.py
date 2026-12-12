from __future__ import annotations

import asyncio
import json
from collections.abc import Iterator
from typing import Any, cast
from uuid import UUID

import pytest
from fastapi.testclient import TestClient
from sqlalchemy import delete, select
from starlette.testclient import WebSocketTestSession
from starlette.websockets import WebSocketDisconnect

from orbitchat.adapters.redis import RedisAdapter
from orbitchat.app import create_app
from orbitchat.config import Settings
from orbitchat.db.models import EventSequence, OutboxEvent
from orbitchat.db.session import Database
from orbitchat.presence.service import PresenceService
from orbitchat.realtime.gateway import load_replay
from orbitchat.realtime.publisher import OutboxPublisher, user_event_channel
from orbitchat.resources import ApplicationResources
from tests.helpers import PASSWORD, authorization, register

pytestmark = pytest.mark.integration


@pytest.fixture
def realtime_client(integration_settings: Settings) -> Iterator[TestClient]:
    settings = integration_settings.model_copy(
        update={
            "realtime_publisher_enabled": True,
            "realtime_outbox_poll_seconds": 0.02,
            "realtime_heartbeat_seconds": 5,
            "typing_throttle_seconds": 1,
            "typing_timeout_seconds": 3,
        }
    )
    with TestClient(create_app(settings)) as client:
        yield client


def _account(client: TestClient, username: str) -> tuple[str, str]:
    token, _, _ = register(client, username)
    user_id = client.get("/api/v1/users/me", headers=authorization(token)).json()["id"]
    return token, user_id


def _community(client: TestClient, owner_token: str, member_token: str) -> tuple[str, str, str]:
    owner_headers = authorization(owner_token)
    server = client.post("/api/v1/servers", headers=owner_headers, json={"name": "Realtime"}).json()
    channel = client.post(
        f"/api/v1/servers/{server['id']}/channels",
        headers=owner_headers,
        json={"type": "text", "name": "events"},
    ).json()
    invite = client.post(
        f"/api/v1/servers/{server['id']}/invites", headers=owner_headers, json={}
    ).json()
    joined = client.post(
        f"/api/v1/invites/{invite['code']}/join", headers=authorization(member_token)
    ).json()
    return str(server["id"]), str(channel["id"]), str(joined["member"]["id"])


def _open_and_replay(
    client: TestClient, token: str, *, after: int = 0
) -> tuple[Any, WebSocketTestSession, int]:
    manager = client.websocket_connect(
        f"/api/v1/realtime?after={after}", headers=authorization(token)
    )
    websocket = manager.__enter__()
    ready = websocket.receive_json()
    assert ready["type"] == "connection.ready"
    current = int(ready["data"]["current_sequence"])
    last = after
    while last < current:
        event = websocket.receive_json()
        if int(event.get("sequence", 0)) > 0:
            assert int(event["sequence"]) == last + 1
            last = int(event["sequence"])
    return manager, websocket, current


def _receive_type(websocket: WebSocketTestSession, event_type: str) -> dict[str, Any]:
    for _ in range(30):
        payload = cast(dict[str, Any], websocket.receive_json())
        if payload.get("type") == event_type:
            return payload
    raise AssertionError(f"did not receive {event_type}")


def _receive_error(websocket: WebSocketTestSession, code: str) -> dict[str, Any]:
    for _ in range(30):
        payload = cast(dict[str, Any], websocket.receive_json())
        if payload.get("code") == code:
            return payload
    raise AssertionError(f"did not receive error {code}")


def _receive_presence(websocket: WebSocketTestSession, user_id: str, status: str) -> dict[str, Any]:
    for _ in range(30):
        payload = cast(dict[str, Any], websocket.receive_json())
        if (
            payload.get("type") == "presence.changed"
            and cast(dict[str, Any], payload["data"]).get("user_id") == user_id
            and cast(dict[str, Any], payload["data"]).get("status") == status
        ):
            return payload
    raise AssertionError(f"did not receive {user_id} presence {status}")


def test_websocket_authentication_message_events_replay_and_ack(
    realtime_client: TestClient,
) -> None:
    owner_token, _ = _account(realtime_client, "owner")
    bob_token, _ = _account(realtime_client, "bob")
    _, channel_id, _ = _community(realtime_client, owner_token, bob_token)

    manager, websocket, initial_sequence = _open_and_replay(realtime_client, bob_token)
    try:
        created = realtime_client.post(
            f"/api/v1/channels/{channel_id}/messages",
            headers={**authorization(owner_token), "Idempotency-Key": "ws-created"},
            json={"content": "Realtime hello", "client_nonce": "owner-ws-1"},
        )
        assert created.status_code == 201
        created_event = _receive_type(websocket, "message.created")
        assert created_event["data"]["message"]["id"] == created.json()["id"]
        assert int(created_event["sequence"]) == initial_sequence + 1

        edited = realtime_client.patch(
            f"/api/v1/messages/{created.json()['id']}",
            headers=authorization(owner_token),
            json={"content": "Realtime edited"},
        )
        assert edited.status_code == 200
        edited_event = _receive_type(websocket, "message.updated")
        assert int(edited_event["sequence"]) == int(created_event["sequence"]) + 1

        reaction = realtime_client.post(
            f"/api/v1/messages/{created.json()['id']}/reactions",
            headers=authorization(bob_token),
            json={"emoji": "✨"},
        )
        assert reaction.status_code == 201
        reaction_event = _receive_type(websocket, "reaction.added")
        assert int(reaction_event["sequence"]) == int(edited_event["sequence"]) + 1

        websocket.send_json({"op": "ack", "sequence": reaction_event["sequence"]})
        websocket.send_json({"op": "ack", "sequence": int(reaction_event["sequence"]) + 999})
        assert _receive_error(websocket, "invalid_ack")["version"] == 1
        websocket.send_json({"op": "not-a-command"})
        assert _receive_error(websocket, "invalid_command")["request_id"]
        last_sequence = int(reaction_event["sequence"])
    finally:
        manager.__exit__(None, None, None)

    for index in range(2):
        response = realtime_client.post(
            f"/api/v1/channels/{channel_id}/messages",
            headers={
                **authorization(owner_token),
                "Idempotency-Key": f"missed-{index}",
            },
            json={"content": f"Missed {index}"},
        )
        assert response.status_code == 201

    reconnect, _, current = _open_and_replay(realtime_client, bob_token, after=last_sequence)
    try:
        assert current == last_sequence + 2
    finally:
        reconnect.__exit__(None, None, None)


def test_typing_authorization_throttle_timeout_presence_and_heartbeat(
    realtime_client: TestClient,
) -> None:
    owner_token, owner_id = _account(realtime_client, "owner")
    bob_token, _ = _account(realtime_client, "bob")
    outsider_token, _ = _account(realtime_client, "outsider")
    _, channel_id, _ = _community(realtime_client, owner_token, bob_token)
    owner_manager, owner_ws, _ = _open_and_replay(realtime_client, owner_token)
    bob_manager, bob_ws, _ = _open_and_replay(realtime_client, bob_token)
    outsider_manager, outsider_ws, _ = _open_and_replay(realtime_client, outsider_token)
    try:
        owner_ws.send_json({"op": "typing.start", "channel_id": channel_id})
        started = _receive_type(bob_ws, "typing.started")
        assert started["sequence"] == 0
        assert started["data"]["channel_id"] == channel_id
        owner_ws.send_json({"op": "typing.stop", "channel_id": channel_id})
        assert _receive_type(bob_ws, "typing.stopped")["data"]["channel_id"] == channel_id

        outsider_ws.send_json({"op": "typing.start", "channel_id": channel_id})
        assert _receive_error(outsider_ws, "server_not_found")["message"]

        # The throttle window elapses, then the server emits an automatic stop at the timeout.
        import time

        time.sleep(1.1)
        owner_ws.send_json({"op": "typing.start", "channel_id": channel_id})
        _receive_type(bob_ws, "typing.started")
        assert _receive_type(bob_ws, "typing.stopped")["sequence"] == 0

        owner_ws.send_json({"op": "presence.update", "status": "invisible"})
        own_presence = _receive_presence(owner_ws, owner_id, "invisible")
        assert own_presence["sequence"] == 0
        assert own_presence["data"]["expires_at"]
        external_presence = _receive_presence(bob_ws, owner_id, "offline")
        assert external_presence["sequence"] == 0
        assert external_presence["data"]["expires_at"] is None
        owner_ws.send_json({"op": "presence.update", "status": "offline"})
        assert _receive_error(owner_ws, "invalid_presence")["message"]
        owner_ws.send_json({"op": "heartbeat"})
        heartbeat = _receive_type(owner_ws, "connection.heartbeat")
        assert heartbeat["sequence"] == 0
    finally:
        outsider_manager.__exit__(None, None, None)
        bob_manager.__exit__(None, None, None)
        owner_manager.__exit__(None, None, None)


def test_websocket_rejects_invalid_auth_cursor_and_requests_resync(
    realtime_client: TestClient,
) -> None:
    token, _ = _account(realtime_client, "alice")
    with (
        pytest.raises(WebSocketDisconnect) as missing,
        realtime_client.websocket_connect("/api/v1/realtime"),
    ):
        pass
    assert missing.value.code == 4401
    with (
        pytest.raises(WebSocketDisconnect) as invalid,
        realtime_client.websocket_connect("/api/v1/realtime", headers=authorization("not-a-token")),
    ):
        pass
    assert invalid.value.code == 4401
    with realtime_client.websocket_connect(
        "/api/v1/realtime?after=0",
        subprotocols=["orbitchat.v1", f"orbitchat.token.{token}"],
    ) as browser_socket:
        assert browser_socket.accepted_subprotocol == "orbitchat.v1"
        assert browser_socket.receive_json()["type"] == "connection.ready"
        browser_socket.send_text("{")
        _receive_error(browser_socket, "invalid_json")
        browser_socket.send_json({"op": "unknown", "request_id": "unknown-command"})
        error = _receive_error(browser_socket, "invalid_command")
        assert error["request_id"] == "unknown-command"
        browser_socket.send_json({"op": "unknown", "request_id": 5})
        uncorrelated = _receive_error(browser_socket, "invalid_command")
        assert isinstance(uncorrelated["request_id"], str)
        assert uncorrelated["request_id"] != "5"
        browser_socket.send_json([])
        non_object = _receive_error(browser_socket, "invalid_command")
        assert isinstance(non_object["request_id"], str)
    with (
        pytest.raises(WebSocketDisconnect) as protocol,
        realtime_client.websocket_connect(
            "/api/v1/realtime",
            subprotocols=["orbitchat.v2", f"orbitchat.token.{token}"],
        ),
    ):
        pass
    assert protocol.value.code == 4406
    with (
        pytest.raises(WebSocketDisconnect) as cursor,
        realtime_client.websocket_connect(
            "/api/v1/realtime?after=-1", headers=authorization(token)
        ),
    ):
        pass
    assert cursor.value.code == 4400
    with realtime_client.websocket_connect(
        "/api/v1/realtime?after=999999", headers=authorization(token)
    ) as websocket:
        resync = websocket.receive_json()
        assert resync["type"] == "connection.resync_required"
        assert resync["data"]["reason"] == "cursor_ahead_of_stream"
        with pytest.raises(WebSocketDisconnect) as closed:
            websocket.receive_json()
        assert closed.value.code == 4409


def test_multidevice_presence_direct_typing_disconnect_and_idle_timeout(
    realtime_client: TestClient,
    integration_settings: Settings,
) -> None:
    alice_token, alice_id = _account(realtime_client, "alice")
    bob_token, bob_id = _account(realtime_client, "bob")
    request = realtime_client.post(
        "/api/v1/friends/requests",
        headers=authorization(alice_token),
        json={"recipient_id": bob_id},
    ).json()
    assert (
        realtime_client.post(
            f"/api/v1/friends/requests/{request['id']}/accept",
            headers=authorization(bob_token),
        ).status_code
        == 200
    )
    conversation = realtime_client.post(
        "/api/v1/direct-conversations",
        headers=authorization(alice_token),
        json={"participant_id": bob_id},
    ).json()
    second_login = realtime_client.post(
        "/api/v1/auth/login",
        json={
            "username": "alice",
            "password": PASSWORD,
            "device_name": "second device",
        },
    )
    assert second_login.status_code == 200
    second_token = str(second_login.json()["access_token"])

    bob_manager, bob_ws, _ = _open_and_replay(realtime_client, bob_token)
    try:
        first_manager, first_ws, _ = _open_and_replay(realtime_client, alice_token)
        try:
            _receive_presence(bob_ws, alice_id, "online")
            first_ws.send_json({"op": "presence.update", "status": "dnd"})
            _receive_presence(bob_ws, alice_id, "dnd")

            second_manager, second_ws, _ = _open_and_replay(realtime_client, second_token)
            try:
                _receive_presence(bob_ws, alice_id, "online")
                second_ws.send_json({"op": "typing.start", "conversation_id": conversation["id"]})
                typing = _receive_type(bob_ws, "typing.started")
                assert typing["data"]["conversation_id"] == conversation["id"]
            finally:
                second_manager.__exit__(None, None, None)
            _receive_presence(bob_ws, alice_id, "dnd")
        finally:
            first_manager.__exit__(None, None, None)
        _receive_presence(bob_ws, alice_id, "offline")
    finally:
        bob_manager.__exit__(None, None, None)

    idle_settings = integration_settings.model_copy(
        update={
            "realtime_idle_timeout_seconds": 0.1,
            "realtime_heartbeat_seconds": 5,
        }
    )
    with TestClient(create_app(idle_settings)) as idle_client:
        idle_token, _ = _account(idle_client, "idleuser")
        with idle_client.websocket_connect(
            "/api/v1/realtime", headers=authorization(idle_token)
        ) as websocket:
            assert websocket.receive_json()["type"] == "connection.ready"
            for _ in range(5):
                try:
                    websocket.receive_json()
                except WebSocketDisconnect as closed:
                    assert closed.code == 4408
                    break
            else:
                raise AssertionError("idle realtime connection did not close")


async def test_cross_instance_outbox_publisher_is_ordered_and_idempotent(
    api_client: TestClient, integration_settings: Settings
) -> None:
    owner_token, owner_id = _account(api_client, "owner")
    owner_headers = authorization(owner_token)
    server = api_client.post(
        "/api/v1/servers", headers=owner_headers, json={"name": "Publisher"}
    ).json()
    for name in ("one", "two"):
        assert (
            api_client.post(
                f"/api/v1/servers/{server['id']}/channels",
                headers=owner_headers,
                json={"type": "text", "name": name},
            ).status_code
            == 201
        )

    database_a = Database(integration_settings)
    database_b = Database(integration_settings)
    redis_a = RedisAdapter(integration_settings.redis_url)
    redis_b = RedisAdapter(integration_settings.redis_url)
    subscriber = RedisAdapter(integration_settings.redis_url)
    ready = asyncio.Event()
    stream = subscriber.subscribe(user_event_channel(owner_id), ready=ready)

    async def collect_messages() -> list[dict[str, Any]]:
        messages: list[dict[str, Any]] = []
        async for message in stream:
            messages.append(message)
            if len(messages) == 3:
                return messages
        return messages

    receive_task = asyncio.create_task(collect_messages())
    await asyncio.wait_for(ready.wait(), timeout=3)
    try:
        publisher_a = OutboxPublisher(database_a, redis_a, poll_seconds=0.01)
        publisher_b = OutboxPublisher(database_b, redis_b, poll_seconds=0.01)
        counts = await asyncio.gather(publisher_a.publish_once(), publisher_b.publish_once())
        assert sum(counts) == 3
        raw_messages = await asyncio.wait_for(receive_task, timeout=5)
        events = [json.loads(str(message["data"])) for message in raw_messages]
        assert [event["sequence"] for event in events] == sorted(
            event["sequence"] for event in events
        )
        assert len({event["event_id"] for event in events}) == 3
        assert await publisher_a.publish_once() == 0
        async with database_a.sessions() as session:
            pending = await session.scalar(
                select(OutboxEvent.id).where(OutboxEvent.published_at.is_(None))
            )
            assert pending is None
    finally:
        receive_task.cancel()
        await asyncio.gather(receive_task, return_exceptions=True)
        await stream.aclose()
        await subscriber.close()
        await redis_a.close()
        await redis_b.close()
        await database_a.close()
        await database_b.close()


async def test_outbox_publish_failure_is_retryable_and_preserves_attempt_state(
    api_client: TestClient, integration_settings: Settings
) -> None:
    token, owner_id = _account(api_client, "owner")
    created = api_client.post(
        "/api/v1/servers", headers=authorization(token), json={"name": "Retry publisher"}
    )
    assert created.status_code == 201

    class FailingRedis:
        async def publish(self, _channel: str, _message: str) -> None:
            raise ConnectionError("deterministic Redis publish failure")

    database = Database(integration_settings)
    redis = RedisAdapter(integration_settings.redis_url)
    try:
        failing = OutboxPublisher(database, cast(Any, FailingRedis()), poll_seconds=0.01)
        assert await failing.publish_once() == 0
        async with database.sessions() as session:
            pending = await session.scalar(
                select(OutboxEvent).where(
                    OutboxEvent.recipient_user_id == owner_id,
                    OutboxEvent.published_at.is_(None),
                )
            )
            assert pending is not None
            assert pending.publish_attempts == 1
            assert pending.published_at is None

        retrying = OutboxPublisher(database, redis, poll_seconds=0.01)
        assert await retrying.publish_once() == 1
        async with database.sessions() as session:
            published = await session.get(OutboxEvent, pending.id)
            assert published is not None
            assert published.publish_attempts == 2
            assert published.published_at is not None
    finally:
        await redis.close()
        await database.close()


async def test_presence_recipient_preferences_are_privacy_scoped(
    api_client: TestClient, integration_settings: Settings
) -> None:
    alice_token, alice_id = _account(api_client, "alice")
    bob_token, bob_id = _account(api_client, "bob")
    carol_token, carol_id = _account(api_client, "carol")
    alice_headers = authorization(alice_token)
    friend_request = api_client.post(
        "/api/v1/friends/requests", headers=alice_headers, json={"recipient_id": bob_id}
    ).json()
    accepted = api_client.post(
        f"/api/v1/friends/requests/{friend_request['id']}/accept",
        headers=authorization(bob_token),
    )
    assert accepted.status_code == 200
    server_id, _, _ = _community(api_client, alice_token, carol_token)
    assert server_id

    database = Database(integration_settings)
    redis = RedisAdapter(integration_settings.redis_url)

    async def recipients(preference: str) -> tuple[set[str], str]:
        updated = api_client.patch(
            "/api/v1/users/me",
            headers=alice_headers,
            json={"presence_preference": preference},
        )
        assert updated.status_code == 200
        async with database.sessions() as session:
            user_ids, actual = await PresenceService(
                session, redis, integration_settings
            ).recipients(UUID(alice_id))
        return {str(user_id) for user_id in user_ids}, actual.value

    try:
        hidden_ids, hidden = await recipients("hidden")
        assert hidden == "hidden"
        assert hidden_ids == {alice_id}

        friend_ids, friends = await recipients("friends")
        assert friends == "friends"
        assert friend_ids == {alice_id, bob_id}

        everyone_ids, everyone = await recipients("everyone")
        assert everyone == "everyone"
        assert everyone_ids == {alice_id, bob_id, carol_id}
    finally:
        await redis.close()
        await database.close()


async def test_replay_gap_and_retention_detection(
    api_client: TestClient, integration_settings: Settings
) -> None:
    token, user_id = _account(api_client, "owner")
    server = api_client.post(
        "/api/v1/servers", headers=authorization(token), json={"name": "Replay"}
    )
    assert server.status_code == 201
    resources = ApplicationResources.create(integration_settings)
    try:
        complete = await load_replay(resources, user_id, after=0, limit=10)
        assert complete.resync_reason is None
        assert len(complete.events) == 1
        limited = await load_replay(resources, user_id, after=0, limit=0)
        assert limited.resync_reason == "replay_limit_exceeded"
        ahead = await load_replay(resources, user_id, after=1000, limit=10)
        assert ahead.resync_reason == "cursor_ahead_of_stream"
        async with resources.database.sessions() as session:
            await session.execute(
                delete(OutboxEvent).where(OutboxEvent.recipient_user_id == user_id)
            )
            await session.commit()
        expired = await load_replay(resources, user_id, after=0, limit=10)
        assert expired.resync_reason == "events_no_longer_retained"
        async with resources.database.sessions() as session:
            sequence = await session.get(EventSequence, user_id)
            assert sequence is not None and sequence.last_sequence == 1
    finally:
        await resources.close()


def test_direct_typing_and_receipt_events(realtime_client: TestClient) -> None:
    from tests.integration.test_media_api import _direct_conversation

    sender, sender_id = _account(realtime_client, "sender")
    peer, peer_id = _account(realtime_client, "reader")
    conversation = _direct_conversation(realtime_client, sender, peer)
    path = f"/api/v1/direct-conversations/{conversation}"
    left, first, _ = _open_and_replay(realtime_client, sender)
    right, second, _ = _open_and_replay(realtime_client, peer)
    try:
        first.send_json({"op": "typing.start", "conversation_id": conversation})
        started = _receive_type(second, "typing.started")
        assert started["data"]["user_id"] == sender_id
        assert started["data"]["conversation_id"] == conversation
        assert started["data"]["expires_at"] and started["sequence"] == 0
        first.send_json({"op": "typing.stop", "conversation_id": conversation})
        assert _receive_type(second, "typing.stopped")["data"]["user_id"] == sender_id
        message = realtime_client.post(
            path + "/messages",
            headers={**authorization(sender), "Idempotency-Key": "receipt-typing"},
            json={"content": "Test", "client_nonce": "typing-1"},
        ).json()
        received = _receive_type(second, "message.created")
        assert received["data"]["message"]["id"] == message["id"]
        result = realtime_client.put(
            path + "/read-state",
            headers=authorization(peer),
            json={"last_read_message_id": message["id"]},
        )
        assert result.is_success
        event = _receive_type(first, "read_state.updated")["data"]
        assert event["user_id"] == peer_id and event["scope"] == f"d:{conversation}"
        assert event["last_read_message_id"] == message["id"]
        assert event["last_read_at"] and event["created_at"]
    finally:
        right.__exit__(None, None, None)
        left.__exit__(None, None, None)
