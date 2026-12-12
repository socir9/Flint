from __future__ import annotations

import logging
import re
import time
from collections.abc import Awaitable, Callable

from fastapi import Request, Response
from starlette.middleware.base import BaseHTTPMiddleware
from starlette.types import ASGIApp

from orbitchat.core.errors import error_response
from orbitchat.core.ids import uuid7
from orbitchat.core.metrics import HttpMetrics

RequestHandler = Callable[[Request], Awaitable[Response]]
_REQUEST_ID_PATTERN = re.compile(r"^[A-Za-z0-9._:-]{8,64}$")
logger = logging.getLogger("orbitchat.http")


class RequestContextMiddleware(BaseHTTPMiddleware):
    def __init__(
        self,
        app: ASGIApp,
        *,
        max_body_bytes: int,
        production: bool,
        metrics: HttpMetrics,
    ) -> None:
        super().__init__(app)
        self.max_body_bytes = max_body_bytes
        self.production = production
        self.metrics = metrics

    async def _body_within_limit(self, request: Request) -> bool:
        content_length = request.headers.get("content-length")
        if content_length is not None:
            try:
                if int(content_length) > self.max_body_bytes:
                    return False
            except ValueError:
                pass
        chunks: list[bytes] = []
        size = 0
        async for chunk in request.stream():
            size += len(chunk)
            if size > self.max_body_bytes:
                return False
            if chunk:
                chunks.append(chunk)
        # A single ASGI chunk is reused directly by bytes.join. Multi-chunk bodies
        # need one final copy; no growing bytearray or oversized chunk is copied.
        request._body = b"".join(chunks)  # pyright: ignore[reportPrivateUsage]
        return True

    async def dispatch(self, request: Request, call_next: RequestHandler) -> Response:
        supplied = request.headers.get("X-Request-ID", "")
        request_id = supplied if _REQUEST_ID_PATTERN.fullmatch(supplied) else str(uuid7())
        request.state.request_id = request_id
        started = time.perf_counter()
        status_code = 500
        self.metrics.request_started()
        try:
            if await self._body_within_limit(request):
                response = await call_next(request)
            else:
                response = error_response(
                    request,
                    413,
                    "request_too_large",
                    "Request body is too large",
                    headers={"Connection": "close"},
                )
            status_code = response.status_code
            response.headers["X-Request-ID"] = request_id
            response.headers["X-Content-Type-Options"] = "nosniff"
            response.headers["Referrer-Policy"] = "no-referrer"
            response.headers["Permissions-Policy"] = "camera=(), microphone=(), display-capture=()"
            if request.url.path.startswith("/api/v1"):
                response.headers.setdefault("Cache-Control", "no-store")
                response.headers.setdefault(
                    "Content-Security-Policy", "default-src 'none'; frame-ancestors 'none'"
                )
            if self.production:
                response.headers["Strict-Transport-Security"] = (
                    "max-age=31536000; includeSubDomains"
                )
            return response
        finally:
            elapsed_seconds = time.perf_counter() - started
            elapsed_ms = round(elapsed_seconds * 1000, 2)
            route = request.scope.get("route")
            route_path = str(getattr(route, "path", "<unmatched>"))
            self.metrics.request_finished(
                request.method, status_code, elapsed_seconds, route=route_path
            )
            error_code = getattr(request.state, "error_code", "none")
            if not isinstance(error_code, str) or not re.fullmatch(r"[a-z0-9_]{1,80}", error_code):
                error_code = "unknown"
            operation_phase = getattr(request.state, "operation_phase", "http")
            publish_source_count = getattr(request.state, "publish_source_count", 0)
            logger.info(
                "request_completed method=%s route=%s status=%s latency_ms=%s request_id=%s "
                "error_code=%s phase=%s publish_source_count=%s",
                request.method,
                route_path,
                status_code,
                elapsed_ms,
                request_id,
                error_code,
                operation_phase,
                publish_source_count,
                extra={
                    "request_id": request_id,
                    "http_method": request.method,
                    "http_route": route_path,
                    "http_status": status_code,
                    "latency_ms": elapsed_ms,
                    "error_class": f"{status_code // 100}xx",
                    "error_code": error_code,
                    "operation_phase": operation_phase,
                    "publish_source_count": publish_source_count,
                },
            )
