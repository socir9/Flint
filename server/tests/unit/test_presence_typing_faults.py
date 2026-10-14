from __future__ import annotations

from types import SimpleNamespace
from typing import Any, cast
from unittest.mock import AsyncMock

from orbitchat.auth.service import AuthContext
from orbitchat.config import Settings
from orbitchat.core.ids import uuid7
from orbitchat.presence.service import PresenceService
from orbitchat.realtime.schemas import PresenceStatus
from orbitchat.typing.service import TypingService, TypingTarget


class EphemeralRedis:
    def __init__(self) -> None:
        self.existing: str | None = None
        self.payloads: list[str] = []
        self.published: list[tuple[str, str]] = []

    async def get(self, _key: str) -> str | None:
        return self.existing

    async def values_for_pattern(self, _pattern: str) -> list[str]:
        return self.payloads

    async def set_if_absent(self, key: str, value: str, _ttl: int) -> bool:
        self.published.append((key, value))
        return False


def context() -> AuthContext:
    return cast(
        AuthContext,
        SimpleNamespace(
            user=SimpleNamespace(id=uuid7()),
            session=SimpleNamespace(id=uuid7()),
        ),
    )


async def test_presence_heartbeat_recovers_malformed_and_missing_device_state() -> None:
    redis = EphemeralRedis()
    service = PresenceService(cast(Any, None), cast(Any, redis), Settings(environment="test"))
    replacement = AsyncMock(return_value=PresenceStatus.ONLINE)
    service.set = replacement  # type: ignore[method-assign]
    auth = context()

    redis.existing = "not-json"
    assert await service.heartbeat(auth) is PresenceStatus.ONLINE
    redis.existing = None
    assert await service.heartbeat(auth) is PresenceStatus.ONLINE

    assert replacement.await_count == 2
    assert all(call.args == (auth, PresenceStatus.ONLINE) for call in replacement.await_args_list)


async def test_presence_aggregate_ignores_malformed_devices_and_uses_priority() -> None:
    redis = EphemeralRedis()
    service = PresenceService(cast(Any, None), cast(Any, redis), Settings(environment="test"))
    user_id = uuid7()
    redis.payloads = ["not-json", '{"status":"unsupported"}', '{"other":"missing"}']
    assert await service.aggregate(user_id) is PresenceStatus.OFFLINE

    redis.payloads = ['{"status":"idle"}', '{"status":"dnd"}', '{"status":"online"}']
    assert await service.aggregate(user_id) is PresenceStatus.ONLINE


async def test_typing_target_validation_and_throttle_suppress_duplicate_event() -> None:
    redis = EphemeralRedis()
    service = TypingService(cast(Any, None), cast(Any, redis), Settings(environment="test"))
    auth = context()

    for channel_id, conversation_id in ((None, None), (uuid7(), uuid7())):
        try:
            await service.target(auth, channel_id=channel_id, conversation_id=conversation_id)
        except ValueError as exc:
            assert str(exc) == "exactly one typing target is required"
        else:
            raise AssertionError("an ambiguous typing target must be rejected")

    target = TypingTarget(
        key=f"c:{uuid7()}",
        channel_id=uuid7(),
        conversation_id=None,
        recipients=frozenset({uuid7()}),
    )
    assert await service.start(auth, target) is False
    assert len(redis.published) == 1
    assert redis.published[0][0].startswith("orbitchat:typing-throttle:")


async def test_heartbeat_refreshes_device_ttl_without_republishing_current_status() -> None:
    import json
    from datetime import UTC, datetime, timedelta

    auth = context()
    now = datetime.now(UTC)
    redis = AsyncMock()
    redis.values_for_pattern.return_value = ['{"status":"invisible"}']
    redis.get.side_effect = [
        '{"status":"invisible"}',
        json.dumps({"status": "invisible", "emitted_at": now.isoformat()}),
    ]
    service = PresenceService(cast(Any, None), redis, Settings(environment="test"))
    service._publish = AsyncMock()  # type: ignore[method-assign]
    assert await service.heartbeat(auth) is PresenceStatus.INVISIBLE
    redis.set_presence.assert_awaited_once()
    service._publish.assert_not_awaited()
    redis.get.side_effect = [
        '{"status":"invisible"}',
        json.dumps(
            {"status": "invisible", "emitted_at": (now - timedelta(seconds=46)).isoformat()}
        ),
    ]
    assert await service.heartbeat(auth) is PresenceStatus.INVISIBLE
    service._publish.assert_awaited_once()
    # A different device's status has priority and causes an immediate transition.
    service._publish.reset_mock()
    redis.values_for_pattern.return_value = ['{"status":"invisible"}', '{"status":"online"}']
    redis.get.side_effect = [
        '{"status":"invisible"}',
        json.dumps({"status": "invisible", "emitted_at": now.isoformat()}),
    ]
    assert await service.heartbeat(auth) is PresenceStatus.ONLINE
    service._publish.assert_awaited_once()
