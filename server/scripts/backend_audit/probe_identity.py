"""Resolve the benchmark HTTP and WebSocket endpoint inside the actual probe."""

import os
import socket

API_HOST = "api-test"
API_PORT = 8000


def api_target() -> dict[str, str | list[str]] | None:
    expected = os.getenv("ORBITCHAT_AUDIT_EXPECTED_API")
    if expected is None:
        return None  # Direct, unqualified use of the probe.
    observed = {
        row[4][0] for row in socket.getaddrinfo(API_HOST, API_PORT, type=socket.SOCK_STREAM)
    }
    if not observed or observed != set(expected.split(",")):
        raise RuntimeError("Probe API resolution differs from attested fixture container addresses")
    return {"host": API_HOST, "addresses": sorted(observed)}
