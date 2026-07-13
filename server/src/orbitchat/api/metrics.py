from __future__ import annotations

import hmac
from typing import cast

from fastapi import APIRouter, Request
from fastapi.responses import PlainTextResponse

from orbitchat.config import Settings
from orbitchat.core.errors import ApiError
from orbitchat.core.metrics import HttpMetrics

router = APIRouter()


@router.get("/metrics", include_in_schema=False)
async def metrics(request: Request) -> PlainTextResponse:
    settings = cast(Settings, request.app.state.settings)
    supplied = request.headers.get("X-OrbitChat-Metrics-Token", "")
    expected = settings.metrics_token.get_secret_value()
    if not settings.metrics_enabled or not hmac.compare_digest(supplied, expected):
        raise ApiError(404, "not_found", "Resource not found")
    registry = cast(HttpMetrics, request.app.state.metrics)
    return PlainTextResponse(
        registry.render_prometheus(),
        media_type="text/plain; version=0.0.4",
    )
