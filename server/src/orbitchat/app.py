from __future__ import annotations

from collections.abc import AsyncGenerator
from contextlib import asynccontextmanager

from fastapi import FastAPI
from fastapi.middleware.cors import CORSMiddleware
from starlette.middleware.trustedhost import TrustedHostMiddleware

from orbitchat.api.auth import router as auth_router
from orbitchat.api.communities import router as communities_router
from orbitchat.api.health import router as health_router
from orbitchat.api.media import router as media_router
from orbitchat.api.messages import router as messages_router
from orbitchat.api.metrics import router as metrics_router
from orbitchat.api.relationships import router as relationships_router
from orbitchat.api.uploads import router as uploads_router
from orbitchat.api.users import router as users_router
from orbitchat.config import Settings, get_settings
from orbitchat.core.errors import install_error_handlers
from orbitchat.core.logging import configure_logging
from orbitchat.core.metrics import HttpMetrics
from orbitchat.core.middleware import RequestContextMiddleware
from orbitchat.realtime.gateway import router as realtime_router
from orbitchat.resources import ApplicationResources


def create_app(settings: Settings | None = None) -> FastAPI:
    resolved = settings or get_settings()
    configure_logging(resolved)
    metrics = HttpMetrics()

    @asynccontextmanager
    async def lifespan(application: FastAPI) -> AsyncGenerator[None]:
        resources = ApplicationResources.create(resolved, metrics)
        application.state.resources = resources
        try:
            await resources.start(
                realtime=resolved.realtime_publisher_enabled,
                voice_evictions=resolved.voice_eviction_worker_enabled,
            )
            yield
        finally:
            await resources.close()

    application = FastAPI(
        title=resolved.app_name,
        version="0.7.0",
        openapi_url="/api/v1/openapi.json",
        docs_url="/api/docs" if resolved.environment != "production" else None,
        redoc_url=None,
        lifespan=lifespan,
    )
    application.state.settings = resolved
    application.state.metrics = metrics
    application.add_middleware(
        RequestContextMiddleware,
        max_body_bytes=resolved.max_request_body_bytes,
        production=resolved.environment == "production",
        metrics=metrics,
    )
    application.add_middleware(TrustedHostMiddleware, allowed_hosts=resolved.allowed_hosts)
    if resolved.allowed_origins:
        application.add_middleware(
            CORSMiddleware,
            allow_origins=resolved.allowed_origins,
            allow_credentials=True,
            allow_methods=["GET", "POST", "PUT", "PATCH", "DELETE"],
            allow_headers=["Authorization", "Content-Type", "Idempotency-Key", "X-Request-ID"],
        )
    install_error_handlers(application)
    application.include_router(health_router, prefix="/api/v1")
    application.include_router(auth_router, prefix="/api/v1")
    application.include_router(users_router, prefix="/api/v1")
    application.include_router(relationships_router, prefix="/api/v1")
    application.include_router(communities_router, prefix="/api/v1")
    application.include_router(messages_router, prefix="/api/v1")
    application.include_router(uploads_router, prefix="/api/v1")
    application.include_router(media_router, prefix="/api/v1")
    application.include_router(metrics_router, prefix="/api/v1")
    application.include_router(realtime_router, prefix="/api/v1")
    # Compatibility aliases keep the bootstrap-owned Compose health check functional.
    application.include_router(health_router, include_in_schema=False)
    return application


app = create_app()
