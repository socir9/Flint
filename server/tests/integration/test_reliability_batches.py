from __future__ import annotations

import asyncio
import time
from datetime import UTC, datetime
from uuid import UUID

import pytest
from fastapi.testclient import TestClient
from sqlalchemy import event, select, text
from sqlalchemy.exc import SQLAlchemyError
from starlette.websockets import WebSocketDisconnect

from orbitchat.adapters.redis import RedisAdapter
from orbitchat.app import create_app
from orbitchat.auth.checks import SessionCheckBatch
from orbitchat.auth.security import decode_access_token
from orbitchat.config import Settings
from orbitchat.core.errors import ApiError
from orbitchat.db.models import AccountState, DeviceSession, OutboxEvent, User
from orbitchat.db.session import Database
from orbitchat.realtime.outbox import enqueue_events
from orbitchat.realtime.publisher import OutboxPublisher
from tests.helpers import authorization, register

pytestmark = pytest.mark.integration


async def test_batched_checks_query_current_state_and_fail_closed(
    integration_settings: Settings,
) -> None:
    database = Database(integration_settings)
    checker = SessionCheckBatch(database)
    with TestClient(create_app(integration_settings)) as client:
        token, _, _ = register(client, "batch.auth")
    claims = decode_access_token(token, integration_settings)
    try:
        await database.ping()
        count = [0]
        event.listen(
            database.engine.sync_engine,
            "after_cursor_execute",
            lambda *_: count.__setitem__(0, count[0] + 1),
        )
        await asyncio.gather(*(checker.check(claims) for _ in range(100)))
        assert count[0] == 1
        async with database.sessions() as session:
            user = await session.get(User, claims.sub)
            assert user is not None
            user.state = AccountState.DISABLED
            await session.commit()
        with pytest.raises(ApiError) as error:
            await checker.check(claims)
        assert error.value.status_code == 401
        async with database.sessions() as session:
            user = await session.get(User, claims.sub)
            assert user is not None
            user.state = AccountState.ACTIVE
            device = await session.get(DeviceSession, claims.sid)
            assert device is not None
            device.revoked_at = datetime.now(UTC)
            await session.commit()
        with pytest.raises(ApiError):
            await checker.check(claims)
    finally:
        await checker.close()
        await database.close()


def test_default_websocket_revocation_latency(integration_settings: Settings) -> None:
    settings = integration_settings.model_copy(update={"realtime_session_check_seconds": 2})
    with TestClient(create_app(settings)) as client:
        token, _, _ = register(client, "batch.revoke")
        with client.websocket_connect("/api/v1/realtime", headers=authorization(token)) as ws:
            assert ws.receive_json()["type"] == "connection.ready"
            started = time.perf_counter()
            response = client.post("/api/v1/auth/logout", headers=authorization(token))
            assert response.status_code == 204
            with pytest.raises(WebSocketDisconnect) as error:
                while True:
                    ws.receive_json()
            elapsed = time.perf_counter() - started
            assert error.value.code == 4401
            assert elapsed < 2.5
            print(f"default_ws_logout_revocation_ms={elapsed * 1000:.3f}")


async def test_outbox_redis_wait_has_no_transaction_and_retry_is_ordered(
    integration_settings: Settings,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    database = Database(integration_settings)
    redis = RedisAdapter(integration_settings.redis_url)
    with TestClient(create_app(integration_settings)) as client:
        token, _, _ = register(client, "batch.outbox")
        owner = UUID(client.get("/api/v1/users/me", headers=authorization(token)).json()["id"])
    publisher = OutboxPublisher(database, redis, poll_seconds=0.1)
    try:
        async with database.sessions() as session:
            for _ in range(3):
                await enqueue_events(
                    session,
                    recipient_user_ids={owner},
                    event_type="message.created",
                    occurred_at=datetime.now(UTC),
                    data={},
                )
            await session.commit()
        original = redis.publish_batch
        entered = asyncio.Event()
        release = asyncio.Event()
        observed = []

        async def slow(channel: str, payloads: list[str]) -> None:
            observed.extend(payloads)
            entered.set()
            await release.wait()
            await original(channel, payloads)

        monkeypatch.setattr(redis, "publish_batch", slow)
        task = asyncio.create_task(publisher.publish_once())
        await asyncio.wait_for(entered.wait(), 5)
        async with database.sessions() as session:
            open_transactions = await session.scalar(
                text(
                    "SELECT count(*) FROM pg_stat_activity WHERE datname=current_database() "
                    "AND state='idle in transaction' AND query LIKE '%outbox_events%'"
                )
            )
            assert open_transactions == 0
            events = list(
                (
                    await session.scalars(
                        select(OutboxEvent).where(OutboxEvent.recipient_user_id == owner)
                    )
                ).all()
            )
            assert all(e.published_at is None for e in events)
        second = OutboxPublisher(database, redis, poll_seconds=0.1)
        assert await second.publish_once() == 0
        release.set()
        assert await task == 3
        assert await second.publish_once() == 0
        async with database.sessions() as session:
            await enqueue_events(
                session,
                recipient_user_ids={owner},
                event_type="message.created",
                occurred_at=datetime.now(UTC),
                data={},
            )
            await session.commit()

        async def fail(_channel: str, _payloads: list[str]) -> None:
            raise ConnectionError("owned Redis failure")

        monkeypatch.setattr(redis, "publish_batch", fail)
        assert await publisher.publish_once() == 0
        async with database.sessions() as session:
            event_ = await session.scalar(
                select(OutboxEvent).where(
                    OutboxEvent.sequence == 4, OutboxEvent.recipient_user_id == owner
                )
            )
            assert (
                event_ is not None and event_.published_at is None and event_.publish_attempts == 1
            )
        monkeypatch.setattr(redis, "publish_batch", original)
        assert await second.publish_once() == 1
        import json

        assert [json.loads(p)["sequence"] for p in observed] == [1, 2, 3]
    finally:
        await redis.close()
        await database.close()


async def test_outbox_postgres_disconnect_after_redis_preserves_retry(
    integration_settings: Settings,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    database = Database(integration_settings)
    redis = RedisAdapter(integration_settings.redis_url)
    with TestClient(create_app(integration_settings)) as client:
        token, _, _ = register(client, "batch.pgfailure")
        owner = UUID(client.get("/api/v1/users/me", headers=authorization(token)).json()["id"])
    publisher = OutboxPublisher(database, redis, poll_seconds=0.1)
    try:
        async with database.sessions() as session:
            await enqueue_events(
                session,
                recipient_user_ids={owner},
                event_type="message.created",
                occurred_at=datetime.now(UTC),
                data={},
            )
            await session.commit()
        original = redis.publish_batch
        entered = asyncio.Event()
        release = asyncio.Event()

        async def pause(channel: str, payloads: list[str]) -> None:
            entered.set()
            await release.wait()
            await original(channel, payloads)

        monkeypatch.setattr(redis, "publish_batch", pause)
        publishing = asyncio.create_task(publisher.publish_once())
        await asyncio.wait_for(entered.wait(), 5)
        async with database.sessions() as session:
            pid = await session.scalar(
                text(
                    "SELECT pid FROM pg_locks WHERE locktype='advisory' AND granted "
                    "AND database=(SELECT oid FROM pg_database WHERE datname=current_database()) "
                    "LIMIT 1"
                )
            )
            assert pid is not None
            assert await session.scalar(text("SELECT pg_terminate_backend(:pid)"), {"pid": pid})
            await session.commit()
        release.set()
        with pytest.raises(SQLAlchemyError):
            await publishing
        monkeypatch.setattr(redis, "publish_batch", original)
        async with database.sessions() as session:
            event_ = await session.scalar(
                select(OutboxEvent).where(OutboxEvent.recipient_user_id == owner)
            )
            assert event_ is not None and event_.published_at is None
        assert await publisher.publish_once() == 1
        async with database.sessions() as session:
            event_ = await session.scalar(
                select(OutboxEvent).where(OutboxEvent.recipient_user_id == owner)
            )
            assert (
                event_ is not None
                and event_.published_at is not None
                and event_.publish_attempts == 2
            )
    finally:
        await redis.close()
        await database.close()
