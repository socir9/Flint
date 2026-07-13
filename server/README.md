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

## Authentication and sessions

Passwords use Argon2id and are never logged or returned. Successful registration and login return a
15-minute bearer JWT and set the rotating opaque refresh token in an HttpOnly, SameSite=Strict
cookie. The cookie is named `__Host-orbitchat_refresh` with `Secure` enabled in production and
`orbitchat_refresh` in local/test environments. Clients must include credentials on refresh/logout
requests and replace their bearer token with each successful refresh; refresh-token reuse revokes
the complete device-session family.

Access JWTs use fixed HS256 validation with issuer, audience, subject, session, password-version,
expiry, issued-at, not-before, type, and schema-version claims. Protected requests also recheck the
user and device-session state, so disabled accounts, password changes, and explicit session
revocations take effect before the JWT naturally expires. Login failures deliberately use one
generic response and perform a dummy Argon2 verification for unknown usernames.

Authentication routes are rate-limited with Redis and fail closed if the limiter is unavailable.
Production deployments should use independent high-entropy JWT and privacy-HMAC secrets supplied
through the secret manager; neither refresh values nor authorization headers belong in telemetry.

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
