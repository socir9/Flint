from __future__ import annotations

import asyncio
import json
import statistics
import time
from datetime import UTC, datetime, timedelta
from typing import Any, cast
from uuid import UUID

import pytest
from fastapi.testclient import TestClient
from sqlalchemy import func, select, text
from sqlalchemy.exc import DBAPIError

from orbitchat.adapters.livekit import LiveKitAdapter
from orbitchat.adapters.redis import RedisAdapter
from orbitchat.config import Settings
from orbitchat.core.ids import uuid7
from orbitchat.db.models import AccountState, MediaEviction, OutboxEvent, User
from orbitchat.db.session import Database
from orbitchat.moderation.evictions import attempt_evictions, schedule_participant_eviction
from orbitchat.presence.service import presence_registry_key, presence_session_key
from orbitchat.realtime.outbox import enqueue_events
from tests.helpers import authorization
from tests.integration.test_uploads_api import _account, _community

pytestmark = pytest.mark.integration


async def test_presence_registry_cost_and_expiry(integration_settings: Settings) -> None:
    redis = RedisAdapter(integration_settings.redis_url)
    user, device = uuid7(), uuid7()
    registry = presence_registry_key(user)
    first = presence_session_key(user, device, uuid7())
    second = presence_session_key(user, device, uuid7())
    try:
        await redis.set_presence(first, '{"status":"online"}', 30, registry_key=registry)
        await redis.set_presence(second, '{"status":"idle"}', 30, registry_key=registry)
        await redis.client.mset({f"remediation:foreign:{i}": "synthetic" for i in range(10000)})
        stats = await redis.client.info("commandstats")
        before = int(stats.get("cmdstat_scan", {}).get("calls", 0))
        old_times = []
        for _ in range(3):
            started = time.perf_counter()
            old = await redis.values_for_pattern(f"orbitchat:presence:{user}:*")
            old_times.append((time.perf_counter() - started) * 1000)
        stats = await redis.client.info("commandstats")
        middle = int(stats["cmdstat_scan"]["calls"])
        new_times = []
        for _ in range(3):
            started = time.perf_counter()
            new = await redis.presence_values(registry)
            new_times.append((time.perf_counter() - started) * 1000)
        stats = await redis.client.info("commandstats")
        after = int(stats["cmdstat_scan"]["calls"])
        assert sorted(old) == sorted(new) and len(new) == 2
        assert middle > before and after == middle
        print(
            json.dumps(
                {
                    "measurement": "OC-13",
                    "foreign_keys": 10000,
                    "samples": 3,
                    "scan_commands_before": middle - before,
                    "scan_commands_after": after - middle,
                    "median_ms_before": round(statistics.median(old_times), 3),
                    "median_ms_after": round(statistics.median(new_times), 3),
                }
            )
        )
        # An expired/missing connection never keeps another socket online.
        await redis.client.pexpire(first, 1)
        await asyncio.sleep(0.01)
        assert await redis.presence_values(registry) == ['{"status":"idle"}']
        await redis.delete(second, registry_key=registry)
        assert await redis.presence_values(registry) == []
    finally:
        await redis.close()


@pytest.mark.parametrize("reclaimed", [False, True])
async def test_sfu_io_does_not_hold_eviction_row_lock(
    api_client: TestClient,
    integration_settings: Settings,
    reclaimed: bool,
) -> None:
    _, user = _account(api_client, "owner")
    database = Database(integration_settings)
    entered, release = asyncio.Event(), asyncio.Event()

    class SFU:
        async def remove_participant(self, **kwargs: str) -> None:
            entered.set()
            await release.wait()

    try:
        async with database.sessions() as session:
            eviction_id = await schedule_participant_eviction(
                session,
                user_id=UUID(user),
                room_name="synthetic-room",
                participant_identity="synthetic-identity",
                now=datetime.now(UTC),
            )
            await session.commit()

        async def attempt() -> int:
            async with database.sessions() as session:
                return await attempt_evictions(session, cast(LiveKitAdapter, SFU()), limit=1)

        task = asyncio.create_task(attempt())
        error: DBAPIError | None = None
        try:
            await asyncio.wait_for(entered.wait(), 2)
            async with database.sessions() as session:
                try:
                    row = await session.scalar(
                        select(MediaEviction)
                        .where(MediaEviction.id == eviction_id)
                        .with_for_update(nowait=True)
                    )
                    assert row is not None
                    if reclaimed:
                        row.next_attempt_at = datetime.now(UTC) + timedelta(seconds=45)
                        await session.commit()
                except DBAPIError as exc:
                    error = exc
        finally:
            release.set()
            assert await asyncio.wait_for(task, 2) == (0 if reclaimed else 1)
        assert error is None, "SFU call retained the SQL row lock"
        print(json.dumps({"measurement": "OC-16", "row_lock_during_sfu_io": "available"}))
    finally:
        await database.close()


async def test_small_outbox_and_authenticated_cost_sample(
    api_client: TestClient,
    integration_settings: Settings,
) -> None:
    owner, owner_id = _account(api_client, "owner")
    member, _ = _account(api_client, "member")
    _, channel = _community(api_client, owner, member)
    database = Database(integration_settings)
    now = datetime.now(UTC)
    try:
        async with database.sessions() as session:
            for i in range(8):
                session.add(
                    User(
                        username=f"measure{i}",
                        normalized_username=f"measure{i}",
                        display_name="Synthetic",
                        password_hash="unusable-test-only",
                        state=AccountState.ACTIVE,
                        created_at=now,
                        updated_at=now,
                    )
                )
            await session.commit()
            users = list(await session.scalars(select(User.id).order_by(User.id)))
            assert len(users) == 10
        for recipients in (2, 10):
            # Same bounded synthetic reaction snapshot, persisted by the real allocator.
            data: dict[str, Any] = {
                "content": "x" * 4096,
                "reactions": [
                    {"user_id": str(u), "emoji": "ok", "created_at": now.isoformat()} for u in users
                ],
            }
            started = time.perf_counter()
            serialized = json.dumps(data)
            serialization_us = (time.perf_counter() - started) * 1000000
            async with database.sessions() as session:
                before = await session.scalar(text("SELECT pg_current_wal_insert_lsn()"))
                started = time.perf_counter()
                await enqueue_events(
                    session,
                    recipient_user_ids=set(users[:recipients]),
                    event_type="measurement.snapshot",
                    occurred_at=now,
                    data=data,
                )
                await session.flush()
                elapsed = (time.perf_counter() - started) * 1000
                wal = await session.scalar(
                    text(
                        "SELECT pg_wal_lsn_diff(pg_current_wal_insert_lsn(), "
                        "CAST(:before AS pg_lsn))"
                    ),
                    {"before": before},
                )
                rows = await session.scalar(
                    select(func.count())
                    .select_from(OutboxEvent)
                    .where(OutboxEvent.event_type == "measurement.snapshot")
                )
                payload_bytes = int(
                    await session.scalar(
                        text(
                            "SELECT COALESCE(sum(octet_length(data::text)),0) "
                            "FROM outbox_events WHERE event_type='measurement.snapshot'"
                        )
                    )
                    or 0
                )
                print(
                    json.dumps(
                        {
                            "measurement": "OC-14",
                            "recipients": recipients,
                            "reaction_items": 10,
                            "snapshot_bytes": len(serialized.encode()),
                            "persisted_rows": rows,
                            "duplicated_json_bytes": payload_bytes,
                            "wal_insert_bytes": int(wal or 0),
                            "enqueue_ms": round(elapsed, 3),
                            "json_serialization_us": round(serialization_us, 3),
                        }
                    )
                )
                await session.rollback()
        async with database.sessions() as first, database.sessions() as second:
            await enqueue_events(
                first,
                recipient_user_ids={UUID(owner_id)},
                event_type="measurement.lock",
                occurred_at=now,
                data={},
            )

            async def wait_same_stream() -> float:
                started = time.perf_counter()
                await enqueue_events(
                    second,
                    recipient_user_ids={UUID(owner_id)},
                    event_type="measurement.lock",
                    occurred_at=now,
                    data={},
                )
                return (time.perf_counter() - started) * 1000

            waiting = asyncio.create_task(wait_same_stream())
            await asyncio.sleep(0.05)
            assert not waiting.done()
            await first.rollback()
            wait_ms = await asyncio.wait_for(waiting, 2)
            await second.rollback()
            print(
                json.dumps(
                    {
                        "measurement": "OC-14",
                        "same_stream_wait_ms": round(wait_ms, 3),
                        "controlled_hold_ms": 50,
                    }
                )
            )
        async with database.sessions() as session:
            before_count = await session.scalar(
                select(func.count())
                .select_from(OutboxEvent)
                .where(OutboxEvent.event_type == "message.created")
            )
        started = time.perf_counter()
        for i in range(20):
            response = api_client.post(
                f"/api/v1/channels/{channel}/messages",
                headers={**authorization(owner), "Idempotency-Key": f"cost-{i}"},
                json={"content": "synthetic cost sample"},
            )
            assert response.status_code == 201, response.text
        async with database.sessions() as session:
            after_count = await session.scalar(
                select(func.count())
                .select_from(OutboxEvent)
                .where(OutboxEvent.event_type == "message.created")
            )
        print(
            json.dumps(
                {
                    "measurement": "OC-17",
                    "requests": 20,
                    "status_201": 20,
                    "elapsed_ms": round((time.perf_counter() - started) * 1000, 3),
                    "new_outbox_rows": int(after_count or 0) - int(before_count or 0),
                    "production_dos_threshold": "not measured",
                }
            )
        )
    finally:
        await database.close()
