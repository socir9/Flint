from __future__ import annotations

from collections.abc import Iterator
from datetime import UTC, datetime

import pytest
from anyio import CancelScope
from fastapi.testclient import TestClient
from pydantic import SecretStr
from sqlalchemy import text
from sqlalchemy.exc import IntegrityError
from sqlalchemy.ext.asyncio import AsyncSession

from orbitchat.api.health import EXPECTED_MIGRATION_HEADS
from orbitchat.app import create_app
from orbitchat.config import Settings
from orbitchat.core.ids import uuid7
from orbitchat.db.models import Friendship, User
from orbitchat.db.session import Database

pytestmark = pytest.mark.integration


async def test_migration_is_at_expected_revision(integration_settings: Settings) -> None:
    database = Database(integration_settings)
    try:
        assert await database.migration_heads() == EXPECTED_MIGRATION_HEADS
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


async def test_readiness_rejects_an_unexpected_additional_head(
    integration_settings: Settings,
) -> None:
    db = Database(integration_settings)
    try:
        try:
            async with db.sessions.begin() as session:
                await session.execute(
                    text("INSERT INTO public.alembic_version (version_num) VALUES (:head)"),
                    {"head": "readiness_extra_test_head"},
                )
            with TestClient(create_app(integration_settings)) as client:
                response = client.get("/api/v1/health/ready")
            assert response.status_code == 503
            assert response.json()["components"]["database"]["status"] == "migration_required"
        finally:
            async with db.sessions.begin() as session:
                await session.execute(
                    text("DELETE FROM public.alembic_version WHERE version_num = :head"),
                    {"head": "readiness_extra_test_head"},
                )
    finally:
        await db.close()


def test_request_size_security_headers_and_authenticated_metrics(
    integration_settings: Settings,
) -> None:
    metrics_token = "test-metrics-token-with-at-least-32-characters"
    settings = integration_settings.model_copy(
        update={
            "max_request_body_bytes": 64 * 1024,
            "metrics_enabled": True,
            "metrics_token": SecretStr(metrics_token),
        }
    )

    def oversized_chunks() -> Iterator[bytes]:
        yield b"x" * 40_000
        yield b"y" * 40_000

    with TestClient(create_app(settings)) as client:
        hidden = client.get("/api/v1/metrics")
        assert hidden.status_code == 404
        content_length_rejected = client.post(
            "/api/v1/auth/login",
            content=b"x" * (64 * 1024 + 1),
            headers={"Content-Type": "application/json", "X-Request-ID": "oversized-request"},
        )
        assert content_length_rejected.status_code == 413
        assert content_length_rejected.json()["error"] == {
            "code": "request_too_large",
            "message": "Request body is too large",
            "request_id": "oversized-request",
        }
        streamed_rejected = client.post(
            "/api/v1/auth/login",
            content=oversized_chunks(),
            headers={"Content-Type": "application/json"},
        )
        assert streamed_rejected.status_code == 413
        assert streamed_rejected.headers["connection"] == "close"
        assert streamed_rejected.headers["cache-control"] == "no-store"
        assert streamed_rejected.headers["content-security-policy"] == (
            "default-src 'none'; frame-ancestors 'none'"
        )
        assert streamed_rejected.headers["permissions-policy"] == (
            "camera=(), microphone=(), display-capture=()"
        )

        metrics = client.get(
            "/api/v1/metrics", headers={"X-OrbitChat-Metrics-Token": metrics_token}
        )
        assert metrics.status_code == 200
        assert 'method="GET",status="404"} 1' in metrics.text
        assert 'method="POST",status="413"} 2' in metrics.text
        assert "path=" not in metrics.text


def test_production_responses_enable_hsts_and_disable_interactive_docs() -> None:
    settings = Settings(
        environment="production",
        jwt_secret="secure-jwt-value-with-at-least-32-characters",
        privacy_hmac_secret="secure-privacy-value-with-at-least-32-characters",
        minio_secret_key="secure-minio-value-with-at-least-32-characters",
        minio_secure=True,
        minio_public_secure=True,
        malware_scanner_mode="clamav",
        livekit_url="https://livekit.internal",
        livekit_public_url="wss://ghostdrive.zapto.org:9447",
        livekit_api_secret="secure-livekit-value-with-at-least-32-characters",
        allowed_hosts=["ghostdrive.zapto.org"],
        allowed_origins=["orbitchat://app"],
        realtime_publisher_enabled=False,
        voice_eviction_worker_enabled=False,
    )
    with TestClient(
        create_app(settings),
        base_url="https://ghostdrive.zapto.org",
    ) as client:
        response = client.get("/api/v1/health/live")
        assert response.status_code == 200
        assert response.headers["strict-transport-security"] == (
            "max-age=31536000; includeSubDomains"
        )
        assert client.get("/api/docs").status_code == 404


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
