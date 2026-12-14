import asyncio
import json
import os
import statistics
import time
from collections import Counter
from contextlib import suppress
from datetime import UTC, datetime, timedelta
from math import ceil
from uuid import UUID, uuid4

import asyncpg
import httpx2
from probe_identity import API_HOST, API_PORT, api_target

from orbitchat.config import Settings

API = f"http://{API_HOST}:{API_PORT}"
ROOT = "/api/v1"
ROWS = int(os.getenv("ORBITCHAT_AUDIT_SEED_ROWS", "30000"))
SAMPLES = int(os.getenv("ORBITCHAT_AUDIT_OPERATIONS", "120"))
REPEATS = int(os.getenv("ORBITCHAT_AUDIT_REPEATS", "3"))
RUN_ID = os.getenv("ORBITCHAT_AUDIT_RUN_ID")
RUN = uuid4().hex[:8]


def emit(kind, **fields):
    print(
        json.dumps(
            {"kind": kind, "run_id": RUN_ID, "utc": datetime.now(UTC).isoformat(), **fields},
            default=str,
        ),
        flush=True,
    )


async def json_request(client, method, path, status, **kwargs):
    response = await client.request(method, ROOT + path, **kwargs)
    if response.status_code != status:
        raise RuntimeError(f"{method} returned {response.status_code}")
    return response.json()


async def setup(client, db):
    headers = []
    for name in ("owner", "member"):
        body = {
            "username": f"audit.{name}.{RUN}",
            "display_name": name,
            "password": "fixture used once inside disposable network",
            "device_name": RUN,
        }
        token = (await json_request(client, "POST", "/auth/register", 201, json=body))[
            "access_token"
        ]
        headers.append({"Authorization": f"Bearer {token}"})
    owner, member = headers
    user = await json_request(client, "GET", "/users/me", 200, headers=owner)
    server = await json_request(
        client, "POST", "/servers", 201, headers=owner, json={"name": "Audit"}
    )
    channel = await json_request(
        client,
        "POST",
        f"/servers/{server['id']}/channels",
        201,
        headers=owner,
        json={"type": "text", "name": "audit"},
    )
    invite = await json_request(
        client, "POST", f"/servers/{server['id']}/invites", 201, headers=owner, json={}
    )
    await json_request(client, "POST", f"/invites/{invite['code']}/join", 200, headers=member)
    channel_uuid = UUID(channel["id"])
    scope = f"c:{channel_uuid}"
    await db.execute(
        """
        INSERT INTO messages (
            id, author_id, channel_id, scope_key, content, created_at, idempotency_key
        )
        SELECT gen_random_uuid(), $1, $2, $3,
               CASE WHEN n % 997 = 0 THEN 'uniquefixtureword ' ELSE 'ordinary fixture ' END || n,
               NOW() - (1 + n) * INTERVAL '1 second', 'audit-seed-' || n
        FROM generate_series(1, $4::int) AS n
        """,
        UUID(user["id"]),
        channel_uuid,
        scope,
        ROWS,
    )
    await db.execute("ANALYZE messages")
    return owner, member, str(channel_uuid), scope


async def activity(db, stop, samples):
    while not stop.is_set():
        row = await db.fetchrow("""
            SELECT count(*) FILTER (WHERE backend_type='client backend') AS connections,
                   count(*) FILTER (WHERE state='active') AS active,
                   count(*) FILTER (WHERE wait_event_type='Lock') AS lock_waiters,
                   count(*) FILTER (WHERE state='idle in transaction') AS idle_in_transaction
            FROM pg_stat_activity WHERE datname=current_database() AND pid<>pg_backend_pid()
        """)
        samples.append(dict(row))
        with suppress(TimeoutError):
            await asyncio.wait_for(stop.wait(), 0.125)


async def stage(client, db, path, headers, method, concurrency, trial):
    samples = []
    done = asyncio.Event()
    sampler = asyncio.create_task(activity(db, done, samples))
    count_by_status = Counter()
    jobs = iter(range(SAMPLES))
    phase_start = datetime.now(UTC)
    durations = []

    async def worker():
        for i in jobs:
            start = time.perf_counter()
            if method == "POST":
                response = await client.post(
                    ROOT + path,
                    headers={
                        **headers,
                        "Idempotency-Key": f"audit-{RUN}-{concurrency}-{trial}-{i}",
                    },
                    json={"content": f"audit fixture message {i} " + "x" * 180},
                )
            else:
                response = await client.get(ROOT + path, headers=headers, params={"limit": 50})
            durations.append((time.perf_counter() - start) * 1000)
            count_by_status[response.status_code] += 1

    t0 = time.perf_counter()
    try:
        await asyncio.gather(*(worker() for _ in range(concurrency)))
        elapsed = time.perf_counter() - t0
    finally:
        done.set()
        await sampler
    phase_end = datetime.now(UTC)
    emit(
        "http",
        method=method,
        concurrency=concurrency,
        trial=trial,
        counts=count_by_status,
        elapsed_s=elapsed,
        req_s=len(durations) / elapsed,
        median_ms=statistics.median(durations),
        p95_ms=sorted(durations)[ceil(0.95 * len(durations)) - 1],
        ms=durations,
        pg_activity=samples,
    )
    expected = 201 if method == "POST" else 200
    if count_by_status != {expected: SAMPLES}:
        raise RuntimeError(f"Unexpected statuses in {method}")
    if method == "POST":
        for _ in range(150):
            rows = await db.fetch(
                """
                SELECT EXTRACT(EPOCH FROM (published_at-occurred_at))::float8 * 1000 AS ms
                FROM outbox_events
                WHERE event_type='message.created' AND occurred_at BETWEEN $1 AND $2
                """,
                phase_start,
                phase_end + timedelta(milliseconds=10),
            )
            if len(rows) == SAMPLES * 2 and all(r["ms"] is not None for r in rows):
                break
            await asyncio.sleep(0.1)
        lags = sorted(r["ms"] for r in rows if r["ms"] is not None)
        emit(
            "outbox",
            concurrency=concurrency,
            trial=trial,
            rows=len(rows),
            published=len(lags),
            pending=sum(r["ms"] is None for r in rows),
            median_ms=statistics.median(lags) if lags else None,
            p95_ms=lags[ceil(0.95 * len(lags)) - 1] if lags else None,
            ms=lags,
        )
        if len(lags) != SAMPLES * 2:
            raise RuntimeError("Unexpected outbox cardinality or undrained batch")
    await asyncio.sleep(0.2)


async def plan(db, label, query, *args):
    for trial in range(1, 4):
        result = await db.fetchval("EXPLAIN (ANALYZE, BUFFERS, FORMAT JSON) " + query, *args)
        emit("explain", name=label, trial=trial, plan=json.loads(result)[0])


async def main():
    target = api_target()
    dsn = Settings().database_url.replace("postgresql+asyncpg", "postgresql")
    db = await asyncpg.connect(dsn)
    monitor = await asyncpg.connect(dsn)
    try:
        async with httpx2.AsyncClient(
            base_url=API,
            timeout=15,
            trust_env=False,
            headers={"Host": "localhost"},
            limits=httpx2.Limits(max_connections=12),
        ) as client:
            owner, member, channel, scope = await setup(client, db)
            path = f"/channels/{channel}/messages"
            emit(
                "fixture",
                api_target=target,
                seeded_rows=ROWS,
                channel_members=2,
                requests=SAMPLES,
                repeats=REPEATS,
                concurrency=[1, 8],
                limit=50,
                warmup=8,
                deep_cursor_offset=ROWS * 5 // 6,
                explain_repeats=3,
            )
            for _ in range(8):
                first = await json_request(client, "GET", path + "?limit=50", 200, headers=member)
            assert first["next_cursor"]
            for method in ("GET", "POST"):
                for concurrency in (1, 8):
                    for trial in range(1, REPEATS + 1):
                        await stage(
                            client,
                            monitor,
                            path,
                            owner if method == "POST" else member,
                            method,
                            concurrency,
                            trial,
                        )
            await db.execute("ANALYZE messages")
            row = await db.fetchrow(
                """
                SELECT created_at, id FROM messages WHERE scope_key=$1
                ORDER BY created_at DESC, id DESC OFFSET $2 LIMIT 1
                """,
                scope,
                ROWS * 5 // 6,
            )
            prefix = "SELECT * FROM messages WHERE scope_key=$1 "
            tail = " ORDER BY created_at DESC, id DESC LIMIT 51"
            await plan(db, "history-first", prefix + tail, scope)
            await plan(
                db,
                "history-deep-disjunction",
                prefix + "AND (created_at < $2 OR (created_at = $2 AND id < $3))" + tail,
                scope,
                row["created_at"],
                row["id"],
            )
            await plan(
                db,
                "history-deep-tuple-hypothesis",
                prefix + "AND (created_at, id) < ($2, $3)" + tail,
                scope,
                row["created_at"],
                row["id"],
            )
            await plan(
                db,
                "search-selective",
                prefix + "AND deleted_at IS NULL AND content ILIKE $2" + tail,
                scope,
                "%uniquefixtureword%",
            )
            await plan(
                db,
                "outbox-discovery",
                """
                SELECT DISTINCT recipient_user_id FROM outbox_events WHERE published_at IS NULL
                ORDER BY recipient_user_id LIMIT 50""",
            )
            emit(
                "complete",
                total_messages=await db.fetchval(
                    "SELECT count(*) FROM messages WHERE scope_key=$1", scope
                ),
            )
    finally:
        await monitor.close()
        await db.close()


if __name__ == "__main__":
    asyncio.run(main())
