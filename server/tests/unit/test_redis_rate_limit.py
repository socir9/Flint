from types import SimpleNamespace
from unittest.mock import AsyncMock, MagicMock

import pytest

from orbitchat.adapters.redis import RedisAdapter


@pytest.mark.asyncio
async def test_rate_limit_reports_ttl_from_same_counter_transaction() -> None:
    limiter = RedisAdapter.__new__(RedisAdapter)
    pipeline = MagicMock()
    pipeline.__aenter__.return_value = pipeline
    pipeline.execute = AsyncMock(return_value=[2, False, 1201])
    separate_ttl = AsyncMock(return_value=60)
    limiter.client = SimpleNamespace(  # type: ignore[assignment]
        pipeline=MagicMock(return_value=pipeline), ttl=separate_ttl
    )
    assert await limiter.rate_limit("test:counter", 1, 60) == (False, 2)
    pipeline.pttl.assert_called_once_with("test:counter")
    separate_ttl.assert_not_awaited()
