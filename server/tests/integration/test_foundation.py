from __future__ import annotations

from datetime import UTC, datetime

import pytest
from anyio import CancelScope
from fastapi.testclient import TestClient
from sqlalchemy import text
from sqlalchemy.exc import IntegrityError
from sqlalchemy.ext.asyncio import AsyncSession

from orbitchat.app import create_app
from orbitchat.config import Settings
from orbitchat.core.ids import uuid7
from orbitchat.db.models import Friendship, User
from orbitchat.db.session import Database

pytestmark = pytest.mark.integration


async def test_migration_is_at_expected_revision(integration_settings: Settings) -> None:
    database = Database(integration_settings)
    try:
        assert await database.migration_revision() == "20260713_0003"
    finally:
        await database.close()


def test_readiness_checks_real_dependencies(integration_settings: Settings) -> None:
    with TestClient(create_app(integration_settings)) as client:
        response = client.get("/api/v1/health/ready")
    assert response.status_code == 200
    assert response.json() == {
        "status": "ready",
        "components": {
            "database": {"status": "ready", "detail": None},
            "livekit": {"status": "ready", "detail": None},
            "redis": {"status": "ready", "detail": None},
            "scanner": {"status": "ready", "detail": None},
            "storage": {"status": "ready", "detail": None},
        },
    }


async def test_normalized_username_is_unique(database_session: AsyncSession) -> None:
    now = datetime.now(UTC)
    database_session.add_all(
        [
            User(
                id=uuid7(),
                username="Alice",
                normalized_username="alice",
                display_name="Alice",
                password_hash="not-a-real-hash",
                created_at=now,
                updated_at=now,
            ),
            User(
                id=uuid7(),
                username="ALICE",
                normalized_username="alice",
                display_name="Alice Two",
                password_hash="not-a-real-hash",
                created_at=now,
                updated_at=now,
            ),
        ]
    )
    with pytest.raises(IntegrityError):
        await database_session.flush()


async def test_friendship_requires_canonical_order(database_session: AsyncSession) -> None:
    now = datetime.now(UTC)
    low = uuid7()
    high = uuid7()
    database_session.add_all(
        [
            User(
                id=low,
                username="first",
                normalized_username="first",
                display_name="First",
                password_hash="not-a-real-hash",
                created_at=now,
                updated_at=now,
            ),
            User(
                id=high,
                username="second",
                normalized_username="second",
                display_name="Second",
                password_hash="not-a-real-hash",
                created_at=now,
                updated_at=now,
            ),
        ]
    )
    await database_session.flush()
    database_session.add(Friendship(user_low_id=high, user_high_id=low, created_at=now))
    with pytest.raises(IntegrityError):
        await database_session.flush()


async def test_anyio_cancelled_database_scope_returns_checked_out_connection(
    integration_settings: Settings,
) -> None:
    database = Database(integration_settings)
    try:
        with CancelScope() as scope:
            async with database.sessions() as session:
                await session.execute(text("SELECT 1"))
                scope.cancel()
        assert database.engine.sync_engine.pool.checkedout() == 0
    finally:
        await database.close()
