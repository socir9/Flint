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

## Relationships and communities

Friend requests, friendships, and user blocks serialize on a canonical ordered user pair. Blocking
atomically removes the friendship and cancels pending requests; one-to-one conversations require a
current friendship at creation time and use the same canonical pair as their idempotent key.

Creating a community atomically creates its active owner membership and managed `@everyone` role.
All channel, role, member, invite, and media authorization goes through the central evaluator in
[`docs/PERMISSIONS.md`](docs/PERMISSIONS.md). Role positions increase with authority, unknown
permission bits are rejected, channel denies apply before allows at each override tier, and the
server owner cannot be moderated. Invite joins lock the invite row so expiry and maximum-use limits
remain correct under concurrency.

Every durable mutation that maps to a realtime event commits its safe audit entry and
recipient-local sequenced outbox event in the same PostgreSQL transaction. The M3 publisher claims
one recipient stream at a time with a PostgreSQL advisory transaction lock, publishes in sequence
through Redis, and marks rows delivered only after Redis accepts them. Any API instance can publish
or host the authenticated WebSocket without changing stream order.

`scripts/export_openapi.py` deterministically generates `contracts/openapi.yaml` from the actual
FastAPI route graph, adds request/response examples and the refresh-cookie scheme, and strips the
deployment prefix in favor of the declared `/api/v1` server. Contract tests fail on any generated
diff or implementation-route drift.

## Messages and realtime synchronization

Message creation requires an `Idempotency-Key` header. The unique `(author, scope,
idempotency_key)` database constraint makes simultaneous retries converge on one final UUID: the
creator receives `201`, an exact replay receives `200`, and reuse with a different content, reply,
or nonce receives `409 idempotency_conflict`. Replies must resolve to an undeleted message in the
same authorized scope. Channel and direct-message lists use opaque, signed, descending cursors.

Clients connect to `GET /api/v1/realtime?after=<last_sequence>` with the current bearer token in
the WebSocket handshake. Durable events have a positive per-user sequence; presence, typing,
heartbeat, and connection-control events use sequence `0` and are not replayed. The first frame is
`connection.ready`, preceded instead by `connection.resync_required` when the cursor is ahead,
expired, discontinuous, or exceeds the bounded replay window. Clients must process durable frames
in order, deduplicate by `event_id`, persist the highest processed sequence, send
`{"op":"ack","sequence":N}`, and reconnect with that sequence after transport loss. A `4409`
close requires a REST state snapshot before reconnecting from the new baseline; `4408` identifies
an idle or slow consumer.

Supported client commands are `ack`, `heartbeat`, `presence.update`, `typing.start`, and
`typing.stop`; the canonical shapes live under `contracts/realtime`. Presence is Redis TTL state
aggregated across device sessions, privacy-filtered for friends/shared communities, and never
stores a database row per heartbeat. Each visible update carries `expires_at`; clients must derive
offline state when that time passes, covering a device or API process that disappears without a
clean disconnect. Typing is authorized against the target on every command,
throttled per device and scope, and automatically stopped. WebSocket queues are bounded and all
disconnect paths clean up typing and device presence under a cancellation-shielded teardown.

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
