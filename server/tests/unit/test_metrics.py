from __future__ import annotations

from orbitchat.core.metrics import HttpMetrics


def test_http_metrics_are_bounded_and_process_local() -> None:
    metrics = HttpMetrics()
    metrics.request_started()
    metrics.request_started()
    metrics.request_finished("get", 200, 0.125)
    metrics.request_finished("POST", 413, -1)

    rendered = metrics.render_prometheus()
    assert 'method="GET",status="200"} 1' in rendered
    assert 'method="POST",status="413"} 1' in rendered
    assert "orbitchat_http_requests_in_flight 0" in rendered
    assert "orbitchat_http_request_duration_seconds_count 2" in rendered
    assert "orbitchat_http_request_duration_seconds_sum 0.125000" in rendered
    assert "path=" not in rendered
