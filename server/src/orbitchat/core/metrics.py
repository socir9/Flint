from __future__ import annotations

from collections import Counter
from threading import Lock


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

    def request_started(self) -> None:
        with self._lock:
            self._in_flight += 1

    def request_finished(self, method: str, status_code: int, duration_seconds: float) -> None:
        with self._lock:
            self._in_flight = max(self._in_flight - 1, 0)
            self._requests[(method.upper(), status_code)] += 1
            self._duration_count += 1
            self._duration_sum_seconds += max(duration_seconds, 0.0)

    def render_prometheus(self) -> str:
        with self._lock:
            in_flight = self._in_flight
            requests = sorted(self._requests.items())
            duration_count = self._duration_count
            duration_sum = self._duration_sum_seconds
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
        return "\n".join(lines) + "\n"
