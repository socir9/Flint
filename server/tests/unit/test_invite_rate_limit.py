from __future__ import annotations

from unittest.mock import AsyncMock

import pytest
from redis.exceptions import RedisError

from orbitchat.communities.invite_service import InviteService
from orbitchat.config import Settings
from orbitchat.core.errors import ApiError
from orbitchat.core.ids import uuid7


async def test_invite_rate_limit_fails_closed_and_returns_retry_hint() -> None:
    redis = AsyncMock()
    redis.rate_limit.side_effect = RedisError("offline")
    settings = Settings(environment="test")

    with pytest.raises(ApiError) as unavailable:
        await InviteService._rate_limit(redis, settings, action="join", user_id=uuid7())
    assert unavailable.value.status_code == 503
    assert unavailable.value.code == "invite_rate_limiter_unavailable"

    redis.rate_limit.side_effect = None
    redis.rate_limit.return_value = (False, 0)
    with pytest.raises(ApiError) as limited:
        await InviteService._rate_limit(redis, settings, action="preview", user_id=uuid7())
    assert limited.value.status_code == 429
    assert limited.value.headers == {"Retry-After": "1"}
