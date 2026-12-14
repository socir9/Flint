from __future__ import annotations

import os
from collections.abc import AsyncIterator, Iterator

import pytest
import pytest_asyncio
from fastapi.testclient import TestClient
from sqlalchemy import text
from sqlalchemy.ext.asyncio import AsyncSession

from orbitchat.adapters.redis import RedisAdapter
from orbitchat.app import create_app
from orbitchat.config import Settings
from orbitchat.db.base import Base
from orbitchat.db.session import Database


@pytest.fixture
def integration_settings() -> Settings:
    if os.environ.get("ORBITCHAT_RUN_INTEGRATION") != "1":
        pytest.skip("set ORBITCHAT_RUN_INTEGRATION=1 inside the backend test container")
    return Settings(
        environment="test",
        # Existing scanner fault/concurrency tests intentionally exercise the opt-in policy.
        malware_scanner_mode="development_allow",
        auth_rate_limit_attempts=50,
        realtime_publisher_enabled=False,
        voice_eviction_worker_enabled=False,
        multipart_worker_enabled=False,
        minio_public_endpoint="minio:9000",
    )


@pytest.fixture
def api_client(integration_settings: Settings) -> Iterator[TestClient]:
    with TestClient(create_app(integration_settings)) as client:
        yield client


@pytest_asyncio.fixture(autouse=True)
async def clean_integration_state(request: pytest.FixtureRequest) -> AsyncIterator[None]:
    if request.node.get_closest_marker("integration") is None:
        yield
        return
    if os.environ.get("ORBITCHAT_RUN_INTEGRATION") != "1":
        yield
        return
    settings = Settings(
        environment="test",
        auth_rate_limit_attempts=50,
        realtime_publisher_enabled=False,
        minio_public_endpoint="minio:9000",
    )
    database = Database(settings)
    table_names = ", ".join(f'"{table.name}"' for table in Base.metadata.sorted_tables)
    async with database.engine.begin() as connection:
        await connection.execute(text(f"TRUNCATE TABLE {table_names} CASCADE"))
    await database.close()
    redis = RedisAdapter(settings.redis_url)
    await redis.client.flushdb()
    await redis.close()
    yield


@pytest_asyncio.fixture
async def database_session(integration_settings: Settings) -> AsyncIterator[AsyncSession]:
    database = Database(integration_settings)
    async with database.engine.connect() as connection:
        transaction = await connection.begin()
        session = AsyncSession(bind=connection, expire_on_commit=False)
        try:
            yield session
        finally:
            await session.close()
            if transaction.is_active:
                await transaction.rollback()
    await database.close()
