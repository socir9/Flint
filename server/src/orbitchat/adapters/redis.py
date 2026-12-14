from __future__ import annotations

import asyncio
from collections.abc import AsyncIterator
from math import ceil
from typing import Any, cast

from redis.asyncio import Redis
from redis.asyncio.client import PubSub


class RedisAdapter:
    def __init__(self, url: str) -> None:
        self.client: Redis = Redis.from_url(url, decode_responses=True, protocol=2)

    async def ping(self) -> None:
        if not await self.client.ping():
            raise ConnectionError("Redis ping returned false")

    async def close(self) -> None:
        await self.client.aclose()

    async def publish(self, channel: str, payload: str) -> int:
        return int(await self.client.publish(channel, payload))

    async def publish_batch(self, channel: str, payloads: list[str]) -> None:
        # One round trip; commands retain their order on this Redis connection.
        # An ambiguous transport failure is retried by the durable outbox.
        async with self.client.pipeline(transaction=False) as pipeline:
            for payload in payloads:
                pipeline.publish(channel, payload)
            await pipeline.execute()

    async def subscribe(
        self, channel: str, *, ready: asyncio.Event | None = None
    ) -> AsyncIterator[dict[str, Any]]:
        pubsub: PubSub = self.client.pubsub()
        try:
            await pubsub.subscribe(channel)
            if ready is not None:
                ready.set()
            while True:
                raw_message = cast(
                    object,
                    await pubsub.get_message(ignore_subscribe_messages=True, timeout=1.0),
                )
                if raw_message is not None:
                    yield cast(dict[str, Any], raw_message)
        finally:
            await pubsub.unsubscribe(channel)
            await pubsub.aclose()

    async def rate_limit(self, key: str, limit: int, window_seconds: int) -> tuple[bool, int]:
        async with self.client.pipeline(transaction=True) as pipeline:
            pipeline.incr(key)
            pipeline.expire(key, window_seconds, nx=True)
            pipeline.pttl(key)
            count, _, ttl_ms = await pipeline.execute()
        return int(count) <= limit, max(ceil(int(ttl_ms) / 1000), 0)

    async def set_presence(
        self, session_key: str, payload: str, ttl_seconds: int, *, registry_key: str | None = None
    ) -> None:
        if registry_key is None:
            await self.client.set(session_key, payload, ex=ttl_seconds)
            return
        await self.client.eval(
            """local now = redis.call('TIME')
            local expires = tonumber(now[1]) + tonumber(now[2]) / 1000000 + tonumber(ARGV[2])
            redis.call('SET', KEYS[1], ARGV[1], 'EX', ARGV[2])
            redis.call('ZADD', KEYS[2], expires, KEYS[1])
            redis.call('EXPIRE', KEYS[2], ARGV[2])
            return 1""",
            2,
            session_key,
            registry_key,
            payload,
            ttl_seconds,
        )

    async def delete(self, key: str, *, registry_key: str | None = None) -> None:
        if registry_key is None:
            await self.client.delete(key)
            return
        await self.client.eval(
            "redis.call('DEL', KEYS[1]); return redis.call('ZREM', KEYS[2], KEYS[1])",
            2,
            key,
            registry_key,
        )

    async def presence_values(self, registry_key: str) -> list[str]:
        values = await self.client.eval(
            """local now = redis.call('TIME')
            local seconds = tonumber(now[1]) + tonumber(now[2]) / 1000000
            redis.call('ZREMRANGEBYSCORE', KEYS[1], '-inf', seconds)
            local keys = redis.call('ZRANGE', KEYS[1], 0, -1)
            local values = {}
            for _, key in ipairs(keys) do
                local value = redis.call('GET', key)
                if value then table.insert(values, value) else redis.call('ZREM', KEYS[1], key) end
            end
            return values""",
            1,
            registry_key,
        )
        return [str(value) for value in cast(list[Any], values)]

    async def set_if_absent(self, key: str, value: str, ttl_seconds: int) -> bool:
        return bool(await self.client.set(key, value, ex=ttl_seconds, nx=True))

    async def get(self, key: str) -> str | None:
        value = await self.client.get(key)
        return str(value) if value is not None else None

    async def values_for_pattern(self, pattern: str) -> list[str]:
        iterator = cast(AsyncIterator[str], self.client.scan_iter(match=pattern, count=100))
        keys = [key async for key in iterator]
        if not keys:
            return []
        values = await self.client.mget(keys)
        return [str(value) for value in values if value is not None]
