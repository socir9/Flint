# OrbitChat backend

Production-oriented FastAPI modular monolith for OrbitChat. The runtime owns REST and WebSocket
authorization, durable chat state, realtime synchronization, S3-compatible upload policy, and
LiveKit token/webhook integration. LiveKit remains the only media/SFU plane.

## Reproducible environment

Python 3.12 dependencies are resolved in `uv.lock`. Images use the verified official
`python:3.12.13-slim-bookworm` tag and run as numeric UID/GID `10001:10001`. The production image
contains only the locked default dependency group; `Dockerfile.test` contains the development and
audit tools. Both images set no reload flag.

Useful container commands:

```text
alembic upgrade head
pytest -q --cov=orbitchat --cov-branch
ruff format --check .
ruff check .
pyright
pip-audit
```

Production startup never calls `metadata.create_all`; migrations are an explicit deployment job.
`GET /api/v1/health/ready` reports degraded until PostgreSQL is on revision `20260713_0001`, Redis
responds, and the configured object-storage bucket exists. Unversioned health aliases exist only to
preserve the bootstrap Compose probe and are excluded from OpenAPI.

## Persistence decisions

- UUIDv7 identifiers are RFC 9562 values stored as native PostgreSQL UUIDs. The local generator is
  process-monotonic; database uniqueness remains the cross-process collision authority.
- All timestamps are timezone-aware UTC values.
- Refresh tokens are modeled independently from device sessions so each single-use rotation is
  auditable and reuse can revoke its complete family.
- Friendships store lower/higher UUIDs and reject non-canonical order at the database boundary.
- A message has exactly one channel or direct-conversation target. `(author, scope,
  idempotency_key)` is unique.
- Per-recipient outbox rows have a unique monotonically increasing sequence. Durable replay reads
  these rows; Redis is only fanout acceleration.
- Upload records separate claimed and detected metadata and move through pending, quarantined,
  ready/rejected, and deletion/expiry states.

## Deployment boundaries

Local MinIO may use the documented no-op scanner in later milestones. Production must connect the
quarantine transition to a malware scanner. LiveKit production requires HTTPS/WSS, DNS, a routable
public address, UDP firewall rules, and TURN where direct UDP is unavailable. Client screen/system
audio capture remains platform capability, not a backend guarantee.
