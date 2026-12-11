from types import SimpleNamespace
from unittest.mock import AsyncMock

import pytest
from aiohttp import ClientConnectionError
from asyncpg import InvalidPasswordError, PostgresSyntaxError
from fastapi import Response
from fastapi.testclient import TestClient
from minio.error import S3Error
from redis.exceptions import ConnectionError as RedisConnectionError
from sqlalchemy.exc import OperationalError

from orbitchat.adapters.livekit import LiveKitAdapter
from orbitchat.api.auth import _clear_refresh_cookie, _set_refresh_cookie
from orbitchat.api.dependencies import get_redis, get_session
from orbitchat.api.health import EXPECTED_MIGRATION_HEADS
from orbitchat.app import create_app
from orbitchat.config import Settings


def test_live_health() -> None:
    app = create_app(Settings(environment="test"))
    response = TestClient(app).get("/api/v1/health/live")
    assert response.status_code == 200
    assert response.json() == {"status": "live", "components": None}


def test_unversioned_live_alias_for_container_healthcheck() -> None:
    app = create_app(Settings(environment="test"))
    response = TestClient(app).get("/health/live")
    assert response.status_code == 200


def test_configured_origin_receives_only_the_explicit_cors_policy() -> None:
    app = create_app(
        Settings(environment="test", allowed_origins=["https://desktop.orbitchat.example"])
    )
    response = TestClient(app).options(
        "/api/v1/health/live",
        headers={
            "Origin": "https://desktop.orbitchat.example",
            "Access-Control-Request-Method": "GET",
            "Access-Control-Request-Headers": "Authorization,X-Request-ID",
        },
    )

    assert response.status_code == 200
    assert response.headers["access-control-allow-origin"] == ("https://desktop.orbitchat.example")
    assert response.headers["access-control-allow-credentials"] == "true"
    assert "GET" in response.headers["access-control-allow-methods"]


def _production_settings() -> Settings:
    return Settings(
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
    )


def _production_auth_client() -> TestClient:
    application = create_app(_production_settings())
    application.dependency_overrides[get_session] = lambda: object()
    application.dependency_overrides[get_redis] = lambda: object()
    return TestClient(application, base_url="https://ghostdrive.zapto.org")


def test_production_cors_allows_only_the_packaged_renderer_origin() -> None:
    client = _production_auth_client()
    headers = {
        "Access-Control-Request-Method": "POST",
        "Access-Control-Request-Headers": "content-type",
    }

    packaged = client.options(
        "/api/v1/auth/refresh",
        headers={**headers, "Origin": "orbitchat://app"},
    )
    hostile = client.options(
        "/api/v1/auth/refresh",
        headers={**headers, "Origin": "https://attacker.example"},
    )

    assert packaged.status_code == 200
    assert packaged.headers["access-control-allow-origin"] == "orbitchat://app"
    assert packaged.headers["access-control-allow-credentials"] == "true"
    assert hostile.status_code == 400
    assert "access-control-allow-origin" not in hostile.headers


def test_production_trusted_host_accepts_only_the_canonical_hostname() -> None:
    client = _production_auth_client()

    canonical = client.get(
        "/api/v1/health/live",
        headers={"Host": "ghostdrive.zapto.org"},
    )
    hostile = client.get(
        "/api/v1/health/live",
        headers={"Host": "attacker.example"},
    )

    assert canonical.status_code == 200
    assert hostile.status_code == 400


def test_development_and_test_trusted_hosts_remain_available() -> None:
    development = TestClient(create_app(Settings(environment="development")))
    test = TestClient(create_app(Settings(environment="test")))

    assert development.get("/api/v1/health/live", headers={"Host": "localhost"}).status_code == 200
    assert test.get("/api/v1/health/live").status_code == 200


def test_production_auth_routes_reject_missing_or_hostile_origin() -> None:
    client = _production_auth_client()

    packaged = client.post("/api/v1/auth/refresh", headers={"Origin": "orbitchat://app"})
    hostile = client.post(
        "/api/v1/auth/refresh",
        headers={"Origin": "https://attacker.example"},
    )
    missing = client.post("/api/v1/auth/refresh")

    assert packaged.status_code == 401
    assert packaged.json()["error"]["code"] == "invalid_refresh_token"
    for response in (hostile, missing):
        assert response.status_code == 403
        assert response.json()["error"]["code"] == "origin_not_allowed"


def test_production_refresh_cookie_uses_secure_cross_site_attributes() -> None:
    settings = _production_settings()
    response = Response()
    _set_refresh_cookie(response, "cookie-probe", settings)
    cookie = response.headers["set-cookie"].casefold()

    assert "__host-orbitchat_refresh=cookie-probe" in cookie
    assert "samesite=none" in cookie
    assert "secure" in cookie
    assert "httponly" in cookie
    assert "path=/" in cookie
    assert "domain=" not in cookie

    cleared = Response()
    _clear_refresh_cookie(cleared, settings)
    assert "samesite=none" in cleared.headers["set-cookie"].casefold()


def test_development_cors_keeps_the_loopback_origin_only_in_development() -> None:
    dev_app = create_app(
        Settings(
            environment="development",
            allowed_origins=["http://127.0.0.1:5173"],
        )
    )
    dev = TestClient(dev_app).options(
        "/api/v1/health/live",
        headers={
            "Origin": "http://127.0.0.1:5173",
            "Access-Control-Request-Method": "GET",
        },
    )
    prod = _production_auth_client().options(
        "/api/v1/health/live",
        headers={
            "Origin": "http://127.0.0.1:5173",
            "Access-Control-Request-Method": "GET",
        },
    )

    assert dev.status_code == 200
    assert dev.headers["access-control-allow-origin"] == "http://127.0.0.1:5173"
    assert prod.status_code == 400
    assert "access-control-allow-origin" not in prod.headers


@pytest.mark.parametrize(
    ("target", "failure", "http_status"),
    [
        ("redis", RedisConnectionError("private connection detail"), 503),
        ("database", OperationalError(None, None, OSError("private connection detail")), 503),
        ("database", InvalidPasswordError("private connection detail"), 503),
        ("database", PostgresSyntaxError("private connection detail"), 500),
        (
            "storage",
            S3Error("InternalError", "private connection detail", None, None, None, None),
            503,
        ),
        ("storage", TimeoutError("private connection detail"), 503),
        ("storage", RuntimeError("private connection detail"), 500),
    ],
)
def test_readiness_distinguishes_dependency_failures_from_programming_errors(
    target: str, failure: Exception, http_status: int
) -> None:
    def ping(name: str) -> AsyncMock:
        return AsyncMock(side_effect=failure if target == name else None)

    app = create_app(Settings(environment="test"))
    app.state.resources = SimpleNamespace(
        database=SimpleNamespace(
            ping=ping("database"),
            migration_heads=AsyncMock(return_value=EXPECTED_MIGRATION_HEADS),
        ),
        redis=SimpleNamespace(ping=ping("redis")),
        storage=SimpleNamespace(ping=ping("storage")),
        livekit=SimpleNamespace(ping=ping("livekit")),
    )
    response = TestClient(app, raise_server_exceptions=False).get("/api/v1/health/ready")
    assert response.status_code == http_status
    assert "private connection detail" not in response.text

    if http_status == 503:
        body = response.json()
        assert body["status"] == "degraded"
        assert set(body["components"]) == {"database", "redis", "storage", "livekit"}
        assert body["components"][target] == {
            "status": "unavailable",
            "detail": type(failure).__name__,
        }
        assert all(
            item["status"] == "ready" for key, item in body["components"].items() if key != target
        )


async def test_livekit_health_propagates_unexpected_adapter_failures(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    list_rooms = AsyncMock(side_effect=RuntimeError("an unexpected invariant failed"))
    closed = AsyncMock()
    api = SimpleNamespace(room=SimpleNamespace(list_rooms=list_rooms), aclose=closed)
    monkeypatch.setattr("orbitchat.adapters.livekit.api.LiveKitAPI", lambda *_: api)
    adapter = LiveKitAdapter(Settings(environment="test"))
    with pytest.raises(RuntimeError, match="unexpected invariant"):
        await adapter.ping()
    closed.assert_awaited_once()

    list_rooms.side_effect = ClientConnectionError("transport unavailable")
    with pytest.raises(ConnectionError, match="LiveKit server is unavailable"):
        await adapter.ping()
    assert closed.await_count == 2
