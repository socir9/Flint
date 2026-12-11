"""Synthetic REST-to-WebSocket live and resume measurements."""

from __future__ import annotations

import asyncio
import json
import os
import time
from contextlib import AsyncExitStack
from uuid import uuid4

import httpx2
from benchmark import API, emit, json_request
from probe_identity import API_HOST, API_PORT, api_target
from summarize_benchmark import latency_summary
from websockets.asyncio.client import connect

RUN = uuid4().hex[:8]
WS = f"ws://localhost:{API_PORT}/api/v1/realtime"
OPERATIONS = int(os.getenv("ORBITCHAT_AUDIT_OPERATIONS", "30"))
REPEATS = int(os.getenv("ORBITCHAT_AUDIT_REPEATS", "3"))
SUBSCRIBERS = int(os.getenv("ORBITCHAT_AUDIT_SUBSCRIBERS", "1"))


async def next_event(socket, event_type, message_id=None):
    async with asyncio.timeout(7):
        while True:
            event = json.loads(await socket.recv())
            if event["type"] != event_type:
                continue
            if message_id and event["data"].get("message", {}).get("id") != message_id:
                continue
            return event


async def main():
    target = api_target()
    async with httpx2.AsyncClient(
        base_url=API, timeout=7, trust_env=False, headers={"Host": "localhost"}
    ) as client:
        headers = []
        for index in range(SUBSCRIBERS + 1):
            principal = await json_request(
                client,
                "POST",
                "/auth/register",
                201,
                json={
                    "username": f"ws.u{index}.{RUN}",
                    "display_name": f"Fixture {index}",
                    "password": "fixture used once inside disposable network",
                    "device_name": RUN,
                },
            )
            headers.append({"Authorization": f"Bearer {principal['access_token']}"})
        owner, *members = headers
        server = await json_request(
            client, "POST", "/servers", 201, headers=owner, json={"name": "Audit realtime"}
        )
        channel = await json_request(
            client,
            "POST",
            f"/servers/{server['id']}/channels",
            201,
            headers=owner,
            json={"type": "text", "name": "realtime"},
        )
        invite = await json_request(
            client, "POST", f"/servers/{server['id']}/invites", 201, headers=owner, json={}
        )
        for member in members:
            await json_request(
                client, "POST", f"/invites/{invite['code']}/join", 200, headers=member
            )
        path = f"/channels/{channel['id']}/messages"

        async def send(key):
            return await json_request(
                client,
                "POST",
                path,
                201,
                headers={**owner, "Idempotency-Key": key},
                json={"content": "Audyt dostarczenia zdarzenia"},
            )

        options = [dict(host=API_HOST, additional_headers=member, proxy=None) for member in members]
        async with AsyncExitStack() as stack:
            sockets = [await stack.enter_async_context(connect(WS, **option)) for option in options]
            await asyncio.gather(*(next_event(socket, "connection.ready") for socket in sockets))
            emit(
                "fixture",
                api_target=target,
                subscribers=SUBSCRIBERS,
                channel_members=SUBSCRIBERS + 1,
                writes_per_trial=OPERATIONS,
                repeats=REPEATS,
                write_concurrency=1,
                replay_writes=10,
            )

            async def receive_live(socket, message_id, start):
                event = await next_event(socket, "message.created", message_id)
                return event["sequence"], (time.perf_counter() - start) * 1000

            for trial in range(1, REPEATS + 1):
                durations = []

                for index in range(OPERATIONS):
                    start = time.perf_counter()
                    msg = await send(f"ws-{RUN}-{trial}-{index}")
                    delivered = await asyncio.gather(
                        *(receive_live(socket, msg["id"], start) for socket in sockets)
                    )
                    after = delivered[0][0]
                    durations.extend(latency for _, latency in delivered)
                emit(
                    "ws_live",
                    trial=trial,
                    subscribers=SUBSCRIBERS,
                    ms=durations,
                    **latency_summary(durations),
                )

        messages = [await send(f"ws-offline-{RUN}-{i}") for i in range(10)]
        before = time.perf_counter()
        async with connect(WS + f"?after={after}", **options[0]) as socket:
            await next_event(socket, "connection.ready")
            for number, msg in enumerate(messages, 1):
                event = await next_event(socket, "message.created", msg["id"])
                assert event["sequence"] == after + number
        emit(
            "ws_replay",
            events=len(messages),
            connect_to_replay_complete_ms=(time.perf_counter() - before) * 1000,
        )
        emit("complete", live_writes=OPERATIONS * REPEATS, replay_events=len(messages))


if __name__ == "__main__":
    asyncio.run(main())
