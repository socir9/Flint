from __future__ import annotations

import os
from collections.abc import AsyncIterator

import pytest
import pytest_asyncio
from sqlalchemy.ext.asyncio import AsyncSession

from orbitchat.config import Settings
from orbitchat.db.session import Database


@pytest.fixture
def integration_settings() -> Settings:
    if os.environ.get("ORBITCHAT_RUN_INTEGRATION") != "1":
        pytest.skip("set ORBITCHAT_RUN_INTEGRATION=1 inside the backend test container")
    return Settings(environment="test")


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
