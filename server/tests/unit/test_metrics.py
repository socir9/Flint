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


def test_route_histogram_has_cumulative_buckets_and_preserves_template() -> None:
    metrics = HttpMetrics()
    route = "/channels/{channel_id}/messages"
    for duration in (0.03, 0.1, 0.3):
        metrics.request_started()
        metrics.request_finished("GET", 200, duration, route=route)
    output = metrics.render_prometheus()
    labels = f'method="GET",route="{route}"'
    assert f'orbitchat_http_route_duration_seconds_bucket{{{labels},le="0.05"}} 1' in output
    assert f'orbitchat_http_route_duration_seconds_bucket{{{labels},le="0.1"}} 2' in output
    assert f'orbitchat_http_route_duration_seconds_bucket{{{labels},le="+Inf"}} 3' in output
    assert f"orbitchat_http_route_duration_seconds_sum{{{labels}}} 0.430000" in output
