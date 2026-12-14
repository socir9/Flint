from __future__ import annotations

import asyncio
from collections.abc import Awaitable
from typing import Literal, cast

from alembic.config import Config
from alembic.script import ScriptDirectory
from asyncpg import (
    CannotConnectNowError,
    InvalidAuthorizationSpecificationError,
    InvalidCatalogNameError,
    PostgresConnectionError,
    TooManyConnectionsError,
)
from fastapi import APIRouter, Request, Response, status
from minio.error import InvalidResponseError, S3Error, ServerError
from pydantic import BaseModel, Field
from redis.exceptions import ConnectionError as RedisConnectionError
from redis.exceptions import TimeoutError as RedisTimeoutError
from sqlalchemy.exc import InterfaceError, OperationalError
from sqlalchemy.exc import TimeoutError as DatabasePoolTimeoutError
from urllib3.exceptions import MaxRetryError, ProtocolError, ReadTimeoutError

from orbitchat.config import Settings
from orbitchat.resources import ApplicationResources

EXPECTED_MIGRATION_HEADS = frozenset(ScriptDirectory.from_config(Config("alembic.ini")).get_heads())
if not EXPECTED_MIGRATION_HEADS:
    raise RuntimeError("backend migration head is missing")


class ComponentHealth(BaseModel):
    status: Literal["ready", "unavailable", "migration_required"]
    detail: str | None = None


class HealthResponse(BaseModel):
    status: Literal["live", "ready", "degraded"]
    components: dict[str, ComponentHealth] | None = Field(default=None)


router = APIRouter(prefix="/health", tags=["health"])


def _resources(request: Request) -> ApplicationResources:
    return cast(ApplicationResources, request.app.state.resources)


def _settings(request: Request) -> Settings:
    return cast(Settings, request.app.state.settings)


@router.get("/live", response_model=HealthResponse, operation_id="healthLive")
async def live() -> HealthResponse:
    return HealthResponse(status="live")


async def _check_database(resources: ApplicationResources) -> ComponentHealth:
    await resources.database.ping()
    revisions = await resources.database.migration_heads()
    if revisions != EXPECTED_MIGRATION_HEADS:
        expected = ", ".join(sorted(EXPECTED_MIGRATION_HEADS))
        actual = ", ".join(sorted(revisions)) or "none"
        return ComponentHealth(
            status="migration_required",
            detail=f"expected {expected}, found {actual}",
        )
    return ComponentHealth(status="ready")


async def _check_redis(resources: ApplicationResources) -> ComponentHealth:
    await resources.redis.ping()
    return ComponentHealth(status="ready")


async def _check_storage(resources: ApplicationResources) -> ComponentHealth:
    await resources.storage.ping()
    return ComponentHealth(status="ready")


async def _check_scanner(resources: ApplicationResources) -> ComponentHealth:
    await resources.scanner.ping()
    return ComponentHealth(status="ready")


async def _check_livekit(resources: ApplicationResources) -> ComponentHealth:
    await resources.livekit.ping()
    return ComponentHealth(status="ready")


async def _bounded_check(
    name: str, check: Awaitable[ComponentHealth], timeout_seconds: float
) -> tuple[str, ComponentHealth]:
    try:
        async with asyncio.timeout(timeout_seconds):
            result = await check
        return name, result
    except (
        OSError,
        RedisConnectionError,
        RedisTimeoutError,
        DatabasePoolTimeoutError,
        PostgresConnectionError,
        InvalidAuthorizationSpecificationError,
        InvalidCatalogNameError,
        CannotConnectNowError,
        TooManyConnectionsError,
        InterfaceError,
        OperationalError,
        InvalidResponseError,
        S3Error,
        ServerError,
        MaxRetryError,
        ProtocolError,
        ReadTimeoutError,
    ) as exc:
        return name, ComponentHealth(status="unavailable", detail=type(exc).__name__)


@router.get(
    "/ready",
    response_model=HealthResponse,
    responses={503: {"model": HealthResponse, "description": "A dependency is unavailable"}},
    operation_id="healthReady",
)
async def ready(request: Request, response: Response) -> HealthResponse:
    resources = _resources(request)
    settings = _settings(request)
    timeout_seconds = settings.dependency_timeout_seconds
    dependencies = [
        _bounded_check("database", _check_database(resources), timeout_seconds),
        _bounded_check("redis", _check_redis(resources), timeout_seconds),
        _bounded_check("storage", _check_storage(resources), timeout_seconds),
        _bounded_check("livekit", _check_livekit(resources), timeout_seconds),
    ]
    if settings.malware_scanner_mode != "disabled":
        dependencies.append(_bounded_check("scanner", _check_scanner(resources), timeout_seconds))
    checks = await asyncio.gather(*dependencies)
    components = dict(checks)
    overall: Literal["ready", "degraded"] = (
        "ready" if all(item.status == "ready" for item in components.values()) else "degraded"
    )
    if overall == "degraded":
        response.status_code = status.HTTP_503_SERVICE_UNAVAILABLE
    return HealthResponse(status=overall, components=components)
