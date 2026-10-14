from __future__ import annotations

from collections import Counter
from threading import Lock

_BACKEND_METRICS = {
    "multipart_active_uploads": "gauge",
    "multipart_parts_observed_total": "counter",
    "multipart_part_urls_total": "counter",
    "multipart_part_retries_reported_total": "counter",
    "multipart_part_errors_reported_total": "counter",
    "multipart_storage_errors_total": "counter",
    "multipart_verification_retries_total": "counter",
    "multipart_bytes_verified_total": "counter",
    "multipart_verification_seconds_sum": "counter",
    "multipart_finalization_seconds_sum": "counter",
    "multipart_abandoned_total": "counter",
    "sql_queries_total": "counter",
    "sql_query_errors_total": "counter",
    "sql_query_duration_seconds_sum": "counter",
    "database_pool_connections_in_use": "gauge",
    "database_pool_timeouts_total": "counter",
    "outbox_pending_events": "gauge",
    "outbox_publish_attempts_total": "counter",
    "outbox_publish_retries_total": "counter",
    "outbox_published_total": "counter",
    "outbox_publish_lag_seconds_sum": "counter",
    "websocket_connections": "gauge",
    "websocket_slow_consumers_total": "counter",
    "websocket_resync_total": "counter",
    "upload_spool_active": "gauge",
    "upload_spool_reserved_bytes": "gauge",
    "upload_spool_rejections_total": "counter",
    "upload_spool_free_bytes": "gauge",
    "storage_operations_total": "counter",
    "storage_operation_errors_total": "counter",
    "storage_operation_duration_seconds_sum": "counter",
}


class HttpMetrics:
    """Small, dependency-free, process-local HTTP metrics registry.

    Labels are deliberately limited to method and numeric status so user IDs, invite codes,
    message content, and unbounded paths can never enter the metrics stream.
    """

    def __init__(self) -> None:
        self._lock = Lock()
        self._in_flight = 0
        self._requests: Counter[tuple[str, int]] = Counter()
        self._duration_count = 0
        self._duration_sum_seconds = 0.0
        self._backend = dict.fromkeys(_BACKEND_METRICS, 0.0)

    def increment(self, name: str, value: float = 1.0) -> None:
        if name not in _BACKEND_METRICS:
            raise ValueError("metric name must be allowlisted")
        with self._lock:
            self._backend[name] = max(0.0, self._backend[name] + value)

    def gauge(self, name: str, value: float) -> None:
        if _BACKEND_METRICS.get(name) != "gauge":
            raise ValueError("metric name must be an allowlisted gauge")
        with self._lock:
            self._backend[name] = max(0.0, value)

    def request_started(self) -> None:
        with self._lock:
            self._in_flight += 1

    def request_finished(self, method: str, status_code: int, duration_seconds: float) -> None:
        method = method.upper()
        if method not in {
            "GET",
            "POST",
            "PUT",
            "PATCH",
            "DELETE",
            "HEAD",
            "OPTIONS",
            "CONNECT",
            "TRACE",
        }:
            method = "OTHER"
        with self._lock:
            self._in_flight = max(self._in_flight - 1, 0)
            self._requests[(method, status_code)] += 1
            self._duration_count += 1
            self._duration_sum_seconds += max(duration_seconds, 0.0)

    def render_prometheus(self) -> str:
        with self._lock:
            in_flight = self._in_flight
            requests = sorted(self._requests.items())
            duration_count = self._duration_count
            duration_sum = self._duration_sum_seconds
            backend = dict(self._backend)
        lines = [
            "# HELP orbitchat_http_requests_total Completed HTTP requests.",
            "# TYPE orbitchat_http_requests_total counter",
        ]
        lines.extend(
            f'orbitchat_http_requests_total{{method="{method}",status="{status}"}} {count}'
            for (method, status), count in requests
        )
        lines.extend(
            [
                "# HELP orbitchat_http_requests_in_flight Requests currently being processed.",
                "# TYPE orbitchat_http_requests_in_flight gauge",
                f"orbitchat_http_requests_in_flight {in_flight}",
                "# HELP orbitchat_http_request_duration_seconds Request duration summary.",
                "# TYPE orbitchat_http_request_duration_seconds summary",
                f"orbitchat_http_request_duration_seconds_count {duration_count}",
                f"orbitchat_http_request_duration_seconds_sum {duration_sum:.6f}",
            ]
        )
        for name, value in backend.items():
            lines.extend(
                [
                    f"# TYPE orbitchat_{name} {_BACKEND_METRICS[name]}",
                    f"orbitchat_{name} {value:.6f}",
                ]
            )
        return "\n".join(lines) + "\n"
