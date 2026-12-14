from __future__ import annotations

import asyncio
from contextlib import ExitStack
from datetime import UTC, datetime
from uuid import UUID

import pytest
from fastapi.testclient import TestClient
from sqlalchemy import select, update
from starlette.websockets import WebSocketDisconnect

from orbitchat.app import create_app
from orbitchat.config import Settings
from orbitchat.db.models import AccountState, EventSequence, OutboxEvent, User
from orbitchat.db.session import Database
from orbitchat.realtime.outbox import enqueue_event, enqueue_events
from tests.helpers import NEW_PASSWORD, PASSWORD, authorization, register
from tests.integration.test_realtime import _open_and_replay

pytestmark = pytest.mark.integration


@pytest.mark.parametrize(
    "operation", ["logout", "logout_all", "terminate", "password", "deactivate"]
)
async def test_active_websockets_revalidate_two_devices(
    integration_settings: Settings,
    operation: str,
) -> None:
    settings = integration_settings.model_copy(update={"realtime_session_check_seconds": 0.05})
    with TestClient(create_app(settings)) as client, ExitStack() as stack:
        first, _, registration = register(client, "revoke.owner")
        second_result = client.post(
            "/api/v1/auth/login",
            json={
                "username": "revoke.owner",
                "password": PASSWORD,
                "device_name": "second",
            },
        )
        assert second_result.status_code == 200
        second = second_result.json()["access_token"]
        first_manager, first_ws, _ = _open_and_replay(client, first)
        second_manager, second_ws, _ = _open_and_replay(client, second)
        stack.callback(first_manager.__exit__, None, None, None)
        stack.callback(second_manager.__exit__, None, None, None)
        first_id = registration["session"]["id"]
        if operation == "logout":
            response = client.post("/api/v1/auth/logout", headers=authorization(first))
        elif operation == "logout_all":
            response = client.post("/api/v1/auth/logout-all", headers=authorization(first))
        elif operation == "terminate":
            response = client.delete(
                f"/api/v1/auth/sessions/{first_id}", headers=authorization(second)
            )
        elif operation == "password":
            response = client.post(
                "/api/v1/auth/change-password",
                headers=authorization(second),
                json={
                    "current_password": PASSWORD,
                    "new_password": NEW_PASSWORD,
                },
            )
        else:
            db = Database(settings)
            try:
                async with db.sessions() as session:
                    await session.execute(
                        update(User)
                        .where(User.normalized_username == "revoke.owner")
                        .values(state=AccountState.DISABLED)
                    )
                    await session.commit()
            finally:
                await db.close()
            response = None
        if response is not None:
            assert response.status_code == 204, response.text
        with pytest.raises(WebSocketDisconnect) as disconnected:
            for _ in range(20):
                first_ws.receive_json()
        assert disconnected.value.code == 4401
        if operation in ("logout_all", "deactivate"):
            with pytest.raises(WebSocketDisconnect) as disconnected:
                for _ in range(20):
                    second_ws.receive_json()
            assert disconnected.value.code == 4401
        else:
            status = client.get("/api/v1/users/me", headers=authorization(second)).status_code
            if operation == "password" and status == 401:
                # The preserved current session still needs a fresh JWT if its
                # issuance second predates password_changed_at.
                with pytest.raises(WebSocketDisconnect):
                    for _ in range(20):
                        second_ws.receive_json()
            else:
                assert status == 200
                second_ws.send_json({"op": "ack", "sequence": 999999})
                for _ in range(20):
                    if second_ws.receive_json().get("code") == "invalid_ack":
                        break
                else:
                    raise AssertionError("valid second device did not handle an acknowledgement")


@pytest.mark.parametrize("category", ["login", "refresh"])
def test_ip_limit_cannot_be_bypassed_by_rotating_identifiers(
    integration_settings: Settings,
    category: str,
) -> None:
    settings = integration_settings.model_copy(update={"auth_ip_rate_limit_attempts": 2})
    with TestClient(create_app(settings)) as client:
        results = []
        for index in range(3):
            body = (
                {"username": f"missing{index}", "password": "wrong", "device_name": "test"}
                if category == "login"
                else {"refresh_token": f"unknown-token-{index}"}
            )
            if category == "refresh":
                client.cookies.set(
                    "orbitchat_refresh", f"unknown-token-{index}", path="/api/v1/auth"
                )
            results.append(client.post(f"/api/v1/auth/{category}", json=body))
        assert [result.status_code for result in results] == [401, 401, 429]
        assert results[-1].headers["retry-after"]


def test_login_account_limit_applies_across_ips(integration_settings: Settings) -> None:
    settings = integration_settings.model_copy(update={"auth_rate_limit_attempts": 2})
    results = []
    for index in range(3):
        with TestClient(create_app(settings), client=(f"192.0.2.{index + 1}", 5000)) as client:
            results.append(
                client.post(
                    "/api/v1/auth/login",
                    json={
                        "username": "same.account",
                        "password": "wrong",
                        "device_name": "test",
                    },
                )
            )
    assert [result.status_code for result in results] == [401, 401, 429]


def test_registration_global_limit_applies_across_ips(integration_settings: Settings) -> None:
    settings = integration_settings.model_copy(
        update={"registration_global_rate_limit_attempts": 2}
    )
    results = []
    for index in range(3):
        with TestClient(create_app(settings), client=(f"192.0.2.{index + 1}", 5000)) as client:
            results.append(
                client.post(
                    "/api/v1/auth/register",
                    json={
                        "username": f"global{index}",
                        "display_name": "test",
                        "password": PASSWORD,
                        "device_name": "test",
                    },
                )
            )
    assert [result.status_code for result in results] == [201, 201, 429]


async def test_bulk_outbox_mixed_allocations_are_atomic_and_concurrent(
    api_client: TestClient,
    integration_settings: Settings,
) -> None:
    token, _, _ = register(api_client, "bulk.owner")
    user_id = UUID(api_client.get("/api/v1/users/me", headers=authorization(token)).json()["id"])
    db = Database(integration_settings)

    async def allocate(index: int) -> None:
        async with db.sessions() as session:
            await enqueue_events(
                session,
                recipient_user_ids={user_id},
                event_type="bulk.test",
                occurred_at=datetime.now(UTC),
                data={"index": index},
            )
            await session.commit()

    try:
        await asyncio.gather(*(allocate(index) for index in range(12)))
        async with db.sessions() as session:
            cached = await session.get(EventSequence, user_id)
            assert cached is not None and cached.last_sequence == 12
            for expected in (13, 14):
                single = await enqueue_event(
                    session,
                    recipient_user_id=user_id,
                    event_type="server.updated",
                    occurred_at=datetime.now(UTC),
                    data={},
                )
                assert single.sequence == expected
            await enqueue_events(
                session,
                recipient_user_ids={user_id},
                event_type="bulk.test",
                occurred_at=datetime.now(UTC),
                data={},
            )
            single = await enqueue_event(
                session,
                recipient_user_id=user_id,
                event_type="single.test",
                occurred_at=datetime.now(UTC),
                data={},
            )
            assert single.sequence == 16
            await session.flush()
            await session.rollback()
        async with db.sessions() as session:
            sequences = (
                await session.scalars(
                    select(OutboxEvent.sequence)
                    .where(OutboxEvent.recipient_user_id == user_id)
                    .order_by(OutboxEvent.sequence)
                )
            ).all()
            assert list(sequences) == list(range(1, 13))
    finally:
        await db.close()


async def test_no_slowmode_sends_share_channel_lock_across_authors(
    api_client: TestClient,
    integration_settings: Settings,
) -> None:
    from orbitchat.db.models import Channel
    from tests.integration.test_realtime import _community

    owner, _, _ = register(api_client, "lock.owner")
    member, _, _ = register(api_client, "lock.member")
    _, channel, _ = _community(api_client, owner, member)
    db = Database(integration_settings)
    try:
        async with db.sessions() as blocker:
            await blocker.scalar(
                select(Channel).where(Channel.id == UUID(channel)).with_for_update(read=True)
            )

            async def send(token: str, key: str):
                return await asyncio.to_thread(
                    api_client.post,
                    f"/api/v1/channels/{channel}/messages",
                    headers={**authorization(token), "Idempotency-Key": key},
                    json={"content": key},
                )

            try:
                responses = await asyncio.wait_for(
                    asyncio.gather(send(owner, "parallel-owner"), send(member, "parallel-member")),
                    timeout=3,
                )
                assert [response.status_code for response in responses] == [201, 201]
            finally:
                await blocker.rollback()
    finally:
        await db.close()


async def test_publisher_rotates_recipients_and_backs_off_ambiguous_failure(
    api_client: TestClient,
    integration_settings: Settings,
) -> None:
    from orbitchat.adapters.redis import RedisAdapter
    from orbitchat.realtime.publisher import OutboxPublisher

    ids = []
    for name in ("fair.first", "fair.second"):
        token, _, _ = register(api_client, name)
        ids.append(
            UUID(api_client.get("/api/v1/users/me", headers=authorization(token)).json()["id"])
        )
    db = Database(integration_settings)
    redis = RedisAdapter(integration_settings.redis_url)
    try:
        async with db.sessions() as session:
            for index in range(3):
                await enqueue_events(
                    session,
                    recipient_user_ids=set(ids),
                    event_type="server.updated",
                    occurred_at=datetime.now(UTC),
                    data={"index": index},
                )
            await session.commit()
        publisher = OutboxPublisher(db, redis, poll_seconds=0.01)
        for _ in range(2):
            assert await publisher.publish_once(recipient_limit=1, event_limit_per_recipient=1) == 1
        async with db.sessions() as session:
            published = (
                await session.scalars(
                    select(OutboxEvent).where(OutboxEvent.published_at.is_not(None))
                )
            ).all()
            assert {row.recipient_user_id for row in published} == set(ids)
            assert [row.sequence for row in published] == [1, 1]
        original = redis.publish_batch

        async def interrupted(channel: str, payloads: list[str]) -> None:
            await redis.publish(channel, payloads[0])
            raise ConnectionError("ambiguous failure after first publish")

        redis.publish_batch = interrupted
        assert await publisher.publish_once() == 0
        assert await publisher.publish_once() == 0
        async with db.sessions() as session:
            pending = (
                await session.scalars(select(OutboxEvent).where(OutboxEvent.published_at.is_(None)))
            ).all()
            assert len(pending) == 4 and all(row.publish_attempts == 1 for row in pending)
        redis.publish_batch = original
        publisher._retry_after.clear()
        assert await publisher.publish_once() == 4
        async with db.sessions() as session:
            rows = (
                await session.scalars(
                    select(OutboxEvent).order_by(
                        OutboxEvent.recipient_user_id, OutboxEvent.sequence
                    )
                )
            ).all()
            for user in ids:
                assert [row.sequence for row in rows if row.recipient_user_id == user] == [1, 2, 3]
                assert all(row.published_at is not None for row in rows)
    finally:
        await redis.close()
        await db.close()
