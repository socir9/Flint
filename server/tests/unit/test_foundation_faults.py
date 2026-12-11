from __future__ import annotations

import json
import logging
from collections.abc import AsyncGenerator
from types import SimpleNamespace
from typing import Any, cast

import pytest
from fastapi import Request, Response
from redis.asyncio import Redis
from sqlalchemy.ext.asyncio import AsyncEngine
from starlette.types import ASGIApp, Message, Receive, Scope, Send

from orbitchat.adapters.redis import RedisAdapter
from orbitchat.adapters.storage import StorageAdapter
from orbitchat.api.health import EXPECTED_MIGRATION_HEADS, ready
from orbitchat.config import Settings
from orbitchat.core.errors import internal_error_handler
from orbitchat.core.metrics import HttpMetrics
from orbitchat.core.middleware import RequestContextMiddleware
from orbitchat.db.session import Database
from orbitchat.resources import ApplicationResources


class StubPubSub:
    def __init__(self) -> None:
        self.messages: list[dict[str, Any] | None] = [None, {"type": "message", "data": "event"}]
        self.subscribed: list[str] = []
        self.unsubscribed: list[str] = []
        self.closed = False

    async def subscribe(self, channel: str) -> None:
        self.subscribed.append(channel)

    async def get_message(self, **options: object) -> dict[str, Any] | None:
        assert options == {"ignore_subscribe_messages": True, "timeout": 1.0}
        return self.messages.pop(0)

    async def unsubscribe(self, channel: str) -> None:
        self.unsubscribed.append(channel)

    async def aclose(self) -> None:
        self.closed = True


class StubRedisClient:
    def __init__(self, pubsub: StubPubSub | None = None) -> None:
        self.stub_pubsub = pubsub

    async def ping(self) -> bool:
        return False

    def pubsub(self) -> StubPubSub:
        assert self.stub_pubsub is not None
        return self.stub_pubsub


async def test_redis_false_ping_and_subscription_without_ready_event_clean_up() -> None:
    adapter = RedisAdapter.__new__(RedisAdapter)
    adapter.client = cast(Redis, StubRedisClient())
    with pytest.raises(ConnectionError, match="ping returned false"):
        await adapter.ping()

    pubsub = StubPubSub()
    adapter.client = cast(Redis, StubRedisClient(pubsub))
    iterator = cast(
        AsyncGenerator[dict[str, Any], None], adapter.subscribe("user-events", ready=None)
    )
    assert await anext(iterator) == {"type": "message", "data": "event"}
    await iterator.aclose()
    assert pubsub.subscribed == ["user-events"]
    assert pubsub.unsubscribed == ["user-events"]
    assert pubsub.closed is True


async def test_storage_ping_rejects_a_missing_configured_bucket(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    storage = StorageAdapter.__new__(StorageAdapter)
    storage.bucket = "missing-bucket"
    monkeypatch.setattr(storage, "_bucket_exists", lambda: False)
    with pytest.raises(ConnectionError, match=r"missing-bucket.*does not exist"):
        await storage.ping()


class ReadyDatabase:
    async def ping(self) -> None:
        return None

    async def migration_heads(self) -> frozenset[str]:
        return frozenset({"outdated-revision"})


class FailingRedis:
    async def ping(self) -> None:
        raise ConnectionError("redis unavailable")


class ReadyDependency:
    async def ping(self) -> None:
        return None


async def test_readiness_reports_migration_and_dependency_failures_without_leaking_details() -> (
    None
):
    resources = cast(
        ApplicationResources,
        SimpleNamespace(
            database=ReadyDatabase(),
            redis=FailingRedis(),
            storage=ReadyDependency(),
            scanner=ReadyDependency(),
            livekit=ReadyDependency(),
        ),
    )
    request = cast(
        Request,
        SimpleNamespace(
            app=SimpleNamespace(
                state=SimpleNamespace(
                    resources=resources,
                    settings=Settings(
                        environment="test",
                        dependency_timeout_seconds=0.1,
                        malware_scanner_mode="development_allow",
                    ),
                )
            )
        ),
    )
    response = Response()
    result = await ready(request, response)

    assert response.status_code == 503
    assert result.status == "degraded"
    assert result.components is not None
    expected = ", ".join(sorted(EXPECTED_MIGRATION_HEADS))
    assert result.components["database"].model_dump() == {
        "status": "migration_required",
        "detail": f"expected {expected}, found outdated-revision",
    }
    assert result.components["redis"].model_dump() == {
        "status": "unavailable",
        "detail": "ConnectionError",
    }
    assert all(
        result.components[name].status == "ready" for name in ("storage", "scanner", "livekit")
    )


async def test_internal_error_response_is_generic_and_correlated(
    caplog: pytest.LogCaptureFixture,
) -> None:
    request = Request(
        cast(
            Scope,
            {
                "type": "http",
                "method": "GET",
                "path": "/failure",
                "headers": [],
            },
        )
    )
    request.state.request_id = "request-correlation-id"
    with caplog.at_level(logging.ERROR, logger="orbitchat.core.errors"):
        response = await internal_error_handler(request, RuntimeError("database exploded"))

    assert response.status_code == 500
    assert json.loads(response.body) == {
        "error": {
            "code": "internal_error",
            "message": "An unexpected error occurred",
            "request_id": "request-correlation-id",
        }
    }
    assert "request-correlation-id" in caplog.text


async def _unused_asgi_app(scope: Scope, receive: Receive, send: Send) -> None:
    del scope, receive, send
    raise AssertionError("the downstream ASGI app must not be invoked directly")


async def test_malformed_content_length_is_ignored_but_the_real_body_is_still_bounded() -> None:
    sent = False

    async def receive() -> Message:
        nonlocal sent
        if not sent:
            sent = True
            return {"type": "http.request", "body": b"safe-body", "more_body": False}
        return {"type": "http.disconnect"}

    request = Request(
        cast(
            Scope,
            {
                "type": "http",
                "http_version": "1.1",
                "method": "POST",
                "scheme": "http",
                "path": "/api/v1/auth/login",
                "raw_path": b"/api/v1/auth/login",
                "query_string": b"",
                "headers": [(b"content-length", b"not-a-number")],
                "client": ("127.0.0.1", 1),
                "server": ("testserver", 80),
                "root_path": "",
            },
        ),
        receive,
    )
    middleware = RequestContextMiddleware(
        cast(ASGIApp, _unused_asgi_app),
        max_body_bytes=64 * 1024,
        production=False,
        metrics=HttpMetrics(),
    )

    assert await middleware._body_within_limit(request) is True  # pyright: ignore[reportPrivateUsage]
    assert await request.body() == b"safe-body"


class MissingRevisionConnection:
    def __init__(self) -> None:
        self.statements: list[str] = []

    async def scalar(self, statement: object) -> bool:
        self.statements.append(str(statement))
        return False


class ConnectionContext:
    def __init__(self, connection: MissingRevisionConnection) -> None:
        self.connection = connection

    async def __aenter__(self) -> MissingRevisionConnection:
        return self.connection

    async def __aexit__(self, exc_type: object, exc: object, traceback: object) -> None:
        del exc_type, exc, traceback


class MissingRevisionEngine:
    def __init__(self, connection: MissingRevisionConnection) -> None:
        self.connection = connection

    def connect(self) -> ConnectionContext:
        return ConnectionContext(self.connection)


async def test_migration_heads_is_empty_when_version_table_does_not_exist() -> None:
    connection = MissingRevisionConnection()
    database = Database.__new__(Database)
    database.engine = cast(AsyncEngine, MissingRevisionEngine(connection))

    assert await database.migration_heads() == frozenset()
    assert len(connection.statements) == 1
    assert "to_regclass('public.alembic_version')" in connection.statements[0]


async def test_body_limit_reuses_single_chunk_and_rejects_stream_without_extra_reads() -> None:
    body = b"x" * (64 * 1024)
    messages = [{"type": "http.request", "body": body, "more_body": False}]

    async def receive() -> Message:
        return cast(Message, messages.pop(0))

    scope = cast(
        Scope,
        {
            "type": "http",
            "method": "POST",
            "path": "/",
            "headers": [],
            "query_string": b"",
            "scheme": "http",
            "server": ("testserver", 80),
        },
    )
    middleware = RequestContextMiddleware(
        _unused_asgi_app, max_body_bytes=len(body), production=False, metrics=HttpMetrics()
    )
    request = Request(scope, receive)
    assert await middleware._body_within_limit(request)
    assert await request.body() is body
    messages = [
        {"type": "http.request", "body": body, "more_body": True},
        {"type": "http.request", "body": b"x", "more_body": True},
        {"type": "http.request", "body": b"unread", "more_body": False},
    ]
    assert not await middleware._body_within_limit(Request(scope, receive))
    assert len(messages) == 1
