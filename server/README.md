# OrbitChat backend

Resumable ordinary attachments use [large-file transfer protocol 2](../docs/LARGE_FILE_TRANSFERS.md):
direct S3 multipart, durable asynchronous SHA-256 verification, seven-day resume
retention, shared resource leases, and `not_scanned` with the scanner disabled.
Legacy POST/complete remains available for existing clients.

**License:** GNU Affero General Public License v3 (AGPL-3.0). See [LICENSE](LICENSE). Third-party
dependencies retain their own licenses as documented in the repository root `THIRD_PARTY_NOTICES.md`.

Production-oriented FastAPI modular monolith for OrbitChat. The runtime owns REST and WebSocket
authorization, durable chat state, realtime synchronization, S3-compatible upload policy, and
LiveKit token/webhook integration. LiveKit remains the only media/SFU plane.

## Reproducible environment

Python 3.12 dependencies are resolved in `uv.lock`. Images use the verified official
digest-pinned `python:3.12.13-alpine3.23` image and run as numeric UID/GID `10001:10001`. The production image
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
`GET /api/v1/health/ready` reports degraded until PostgreSQL is on revision `20261009_0013`, Redis
and LiveKit respond and the configured object-storage bucket exists. A scanner is checked only when an
operator explicitly selects a scanning policy; the default `disabled` policy has no scanner dependency.
Unversioned health aliases exist only to preserve the bootstrap Compose probe and are excluded from
OpenAPI.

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

## Attachments and recorded voice messages

Uploads use a target-bound, direct-to-S3 POST flow. A desktop client must:

1. Call `POST /api/v1/uploads/prepare` with exactly one authorized channel or direct-conversation
   ID, the exact byte length, SHA-256 digest, MIME type, filename, and purpose.
2. Multipart-POST the file and every returned `upload_fields` entry unchanged to `upload_url`.
   The policy expires, fixes the randomized object key and claimed MIME type, and accepts only the
   prepared byte length. It contains short-lived signing material, never permanent MinIO
   credentials.
3. Call `POST /api/v1/uploads/{id}/complete`. The API independently stats and reads the object,
   verifies length and checksum with a constant-time comparison and records usable media metadata.
   It publishes the verified disk snapshot as `ready`, with `scan_status=not_scanned` under the
   default `disabled` policy. `quarantined` is the private completion-in-progress state, not a
   promise that a malware scanner will run.
4. Include up to ten ordered, ready `attachment_ids` in message creation. Every ID must be owned by
   the author, prepared for that exact target, and unused. A recorded voice message is the sole
   attachment on its message.
5. Download through the authenticated `download_path`. The API rechecks message visibility and
   returns attachment disposition, `nosniff`, sandbox CSP, and private/no-store headers. Object
   storage is never a permanent public-read origin.

Attachments accept every filename/type, including archives, SVG, HTML, executables and
extensionless files. Supported matching media can retain inspected metadata; unsupported MIME
claims, mismatched filename extensions and invalid media bytes fall back to
`application/octet-stream`. That fallback preserves the sanitized filename and exact opaque bytes
for authenticated download, without inline preview or type promotion. Clients send the returned
POST fields unchanged, including the normalized `Content-Type` field.
Voice messages are restricted to verified PCM WAV, Ogg Opus, or WebM Opus. Duration and
codec come from the file; the optional 0–255 waveform is client-provided visualization data and is
not treated as trusted media metadata. Images used as media are dimension- and pixel-bounded;
ordinary files that cannot be safely represented as media remain downloadable attachments.

Ordinary attachments have no application byte ceiling or aggregate quota, including when legacy
positive limit settings remain in the environment. Empty attachments are accepted with the SHA-256
of the empty byte sequence. `ORBITCHAT_UPLOAD_MAX_BYTES`,
`ORBITCHAT_VOICE_MAX_BYTES`, `ORBITCHAT_USER_STORAGE_QUOTA_BYTES`, and
`ORBITCHAT_SERVER_STORAGE_QUOTA_BYTES` use `0` for disabled and apply only to avatar/voice purposes.
These purposes remain nonempty and retain MIME, complete-image/4096-pixel avatar validation and
voice duration bounds. Checksum/length mismatches still reject every purpose.
Avatar decoding has a separate resource-safety budget: each verify/load pass can read at most
eight encoded bytes per pixel plus 2 MiB of container overhead, in requests no larger than 1 MiB.
The decoder's dimensions must match the inspected header; no native file handle/mmap is exposed.
Unusually metadata-heavy or malformed avatars fail validation without rewriting their bytes.
These decoder limits do not restrict attachment/voice upload sizes.
Storage protocol, network, disk capacity and signed 64-bit metadata representation are technical
limits; disabling application policy does not create infinite physical capacity.

The API retains the exact uploaded bytes; it does not gzip, transcode or recompress
attachments. SHA-256 covers those original bytes. Completion hashes a disk-backed
temporary file in 64 KiB chunks, validates that snapshot, then publishes
the same snapshot under a unique server-only `verified/` object key. The original
signed POST cannot overwrite a READY attachment. Database sessions are released
while spooling/inspection and before content streaming. Retried completion uses a
generation claim so stale work cannot overwrite a newer terminal state. Previously scanner-blocked
pending/quarantined uploads can retry under the disabled policy during their retention window;
historical rejected/expired objects are not revived.
Publication uses the MinIO SDK with one multipart worker; its part buffer is additional
to the 64 KiB inspection buffer and grows for provider-scale objects to fit the maximum
part count. Transfer/promotion does not assemble the complete object in API memory; avatar decoding
uses the separately bounded image/parser allocations described above.

`ORBITCHAT_UPLOAD_COMPLETION_GRACE_SECONDS` defaults to 86400. An object already
accepted by storage may complete during this retention window after POST expiry;
the POST authorization itself is not renewed. Abandoned cleanup waits for this grace.

`ORBITCHAT_MINIO_ENDPOINT` is the internal service-DNS endpoint used by the API;
`ORBITCHAT_MINIO_PUBLIC_ENDPOINT` is the client-reachable signing endpoint. Production validates
TLS for both. `ORBITCHAT_MALWARE_SCANNER_MODE=disabled` is the default and is valid in production.
This policy does not call a scanner, send it bytes, or include it in readiness; all new completions
report `not_scanned`. Explicit `clamav` is retained as an optional operator policy. The ClamAV adapter
uses the official NUL-framed `VERSIONCOMMANDS`/`INSTREAM` TCP protocol; port 3310 must remain on an
internal authenticated network because clamd itself does not authenticate TCP clients.
The operator must verify effective `StreamMaxLength`, `MaxFileSize`, `MaxScanSize`
and `AlertExceedsMax yes`, then mirror their byte values into
`ORBITCHAT_CLAMAV_STREAM_MAX_BYTES`, `ORBITCHAT_CLAMAV_MAX_FILE_BYTES` and
`ORBITCHAT_CLAMAV_MAX_SCAN_BYTES`. Their conservative defaults are 100 MiB,
100 MiB and 400 MiB; zero means the corresponding daemon setting is disabled.
Only after verifying the daemon configuration set `ORBITCHAT_CLAMAV_LIMITS_VERIFIED=true`.
Without that attestation ClamAV readiness/scanning fails closed: a daemon may otherwise
silently skip an oversized file and still return `OK`. ClamAV also cannot fully scan
files of 2 GiB or larger, regardless of these settings. See the upstream
[configuration reference](https://github.com/Cisco-Talos/clamav/blob/main/docs/man/clamd.conf.5.in)
and [INSTREAM protocol](https://docs.clamav.net/manual/Usage/ClamdProtocol.html).

When the optional ClamAV policy is selected, the large-file exception is opt-in:
`ORBITCHAT_ALLOW_UNSCANNED_LARGE_UPLOADS=true` permits files beyond a known scanner
size capability after the same length/hash/type checks, with `scan_status=not_scanned_size`.
This status accompanies both upload metadata and message attachments, including
realtime message events, and recipients must see a warning. Connection failures,
timeouts, unknown scanner errors and non-size scan limits remain quarantined/503;
malware remains rejected. No file is labeled clean through this exception.
Under ClamAV policy, avatars require scanning even when the exception is enabled, because profiles do not
carry the recipient warning; scanner incapacity leaves an avatar quarantined with 503.
Avatar scanning runs before image decoding, so an unsupported size, unverified scanner limits,
transport failure or malware verdict never reaches Pillow.
`clean` means an actual ClamAV clean verdict; development/unknown historical verdicts
are `not_scanned`, and pending/quarantined uploads are `pending`.
Local development may explicitly
use `development_allow`, whose result is exposed as `not_scanned` and is rejected by production
configuration.

Run `python -m orbitchat.uploads.cleanup --limit 100` as a recurring internal job to expire stale
pending/quarantined objects and physically remove rejected, expired, message-deleted, or explicitly
deleted objects. Physical deletion failures remain retryable. Temporary spool space must accommodate
concurrent completions; an exhausted disk yields a retryable storage error, not unverified READY
data. `ORBITCHAT_UPLOAD_SPOOL_DIRECTORY` selects an explicit spool directory; otherwise
Python uses its normal `TMPDIR` selection. The images configure a UID/GID 10001-owned
mode-0700 `/var/lib/orbitchat/upload-spool`. Mount a dedicated disk-backed volume there,
including for a read-only-root container; the historical 16 MiB `/tmp` tmpfs is unsuitable
for large uploads. Temporary files are closed/unlinked after use, including cancellation.
Normal losing publication attempts remove their own candidate objects. An interrupted
database COMMIT retains its candidate because commit success may be ambiguous. A crash between
publication and commit can leave an unreferenced verified key, and a replayed POST can recreate
the old unused upload key until authorization expires. These require a reference-aware storage
janitor; do not apply blanket lifecycle deletion to `verified/` or delete historical user data.

HTTP diagnostics include safe error code, templated route, request ID, phase and elapsed time.
Media token requests include only the number of requested publish sources; call signaling phases
identify start/accept/decline/end. SFU tokens, room/user IDs, request bodies and raw media SDK
exception strings are not added to these records. HTTP latency ends at response headers for
streamed downloads and must not be reported as full transfer latency.

The locked MinIO SDK is 7.2.20. Its POST-policy signer still calls Python's deprecated
`datetime.utcnow`; the adapter suppresses only that exact upstream warning around signing so the
suite can retain `-W error` everywhere else.

## LiveKit media authorization

`POST /api/v1/media/token` accepts an application resource, never a client-selected room name.
For a `voice_channel` resource, the ID is a voice channel and the API rechecks active membership,
view/connect permission, speak permission for microphone/camera, stream permission for screen
tracks, and channel video/screen settings. For a `direct_call`, the ID is an existing direct
conversation and every participant/block rule is rechecked. An empty `publish_sources` list creates
a subscribe-only token; otherwise the resulting LiveKit `canPublishSources` grant contains exactly
the requested/authorized subset of `microphone`, `camera`, `screen_share`, and
`screen_share_audio`. LiveKit data publishing, room creation/list/admin, metadata mutation, and
recording grants remain disabled.

Rooms and identities are deterministic but only backend-generated:

- voice channel: `oc_v1_vc_<server UUID hex>_<channel UUID hex>`;
- direct call: `oc_v1_dm_<conversation UUID hex>`;
- participant: `oc_u_<user UUID hex>_s_<device-session UUID hex>`.

The per-session identity permits one account's devices to coexist without granting an arbitrary
identity. Issued grants are recorded without storing the JWT, expire in at most 15 minutes (five
minutes by default), and are rate-limited. The response follows LiveKit's endpoint naming with
`server_url` and `participant_token`, plus the resolved room/resource details. Clients must never
log or persist the participant token beyond connection/reconnect needs.

`POST /api/v1/media/webhooks/livekit` accepts only `application/webhook+json` and the bounded raw
body. The official Python server SDK verifies the Authorization JWT and its SHA-256 body claim
before parsing. Event IDs are persisted transactionally for retry deduplication. Known OrbitChat
rooms and issued participant identities update media membership and emit
`voice_channel.membership_changed` or `call.state_changed` through the durable outbox; foreign
rooms/identities are acknowledged without leaking application state. Current permission/block
state is checked again on participant joins. Webhook delivery is push/retry based and not a durable
source of truth by itself, so clients still reconcile call state after reconnect.

Use `ORBITCHAT_LIVEKIT_URL` for the API's internal server-administration endpoint and
`ORBITCHAT_LIVEKIT_PUBLIC_URL` for the desktop client's WebSocket endpoint. They are deliberately
separate because container DNS is not client-routable. Production requires HTTPS internally and a
TLS `wss://` or `https://` public endpoint, matching API key/secret configuration on LiveKit and the
backend, and an HTTPS webhook URL. LiveKit must be deployed with routable UDP ports/public IP and
TURN/TLS for networks where direct UDP fails. Token creation proves authorization only; camera,
microphone, screen, and system-audio success still require headless/synthetic media tests plus
platform capability checks. System-audio capture is a desktop/platform concern.

## Hardening, metrics, and retention

HTTP request bodies are buffered only up to `ORBITCHAT_MAX_REQUEST_BODY_BYTES` (1 MiB by default)
before validation; oversized fixed-length and chunked requests receive the normal
`413 request_too_large` envelope and the connection is closed. API responses default to
`Cache-Control: no-store`, a deny-by-default CSP, `nosniff`, no-referrer, and a camera/microphone/
display-capture permissions policy. Production also emits HSTS and keeps interactive API docs
disabled. Request logs use route templates rather than concrete IDs or invite codes, include safe
method/status/latency/request-ID fields in JSON mode, and run through bearer/credential redaction.
Message bodies, uploaded data, passwords, session tokens, media JWTs, and storage secrets are not
logged.

Process-local Prometheus text metrics are available at `GET /api/v1/metrics` only when
`ORBITCHAT_METRICS_ENABLED=true` and `X-OrbitChat-Metrics-Token` exactly matches
`ORBITCHAT_METRICS_TOKEN`. Production rejects a development or short metrics token. Metrics expose
only method/status totals, in-flight requests, and aggregate duration; routes, resource IDs,
invite codes, users, sessions, and message content are never labels. Scrape every API process and
aggregate externally. This bounded registry is the current metrics integration point; an
OpenTelemetry exporter may be added later without changing application services.

Invitation create/preview/join operations have a Redis-backed per-user/action limit configured by
`ORBITCHAT_INVITE_RATE_LIMIT_ATTEMPTS` and `ORBITCHAT_INVITE_RATE_LIMIT_WINDOW_SECONDS`. The check
runs before invite lookup to resist enumeration and fails closed if Redis is unavailable.

Run bounded retention as a separate scheduled job:

```text
python -m orbitchat.maintenance.cleanup --limit 1000
```

It deletes only published outbox events older than `ORBITCHAT_REALTIME_EVENT_RETENTION_DAYS`,
expired media grants and inactive participant/webhook state older than
`ORBITCHAT_MEDIA_EVENT_RETENTION_DAYS`, and never deletes pending outbox rows, active media
participants, or webhook rows still referenced by active state. PostgreSQL row locks with
`SKIP LOCKED` make overlapping workers safe. Continue scheduling
`python -m orbitchat.uploads.cleanup` separately because that job also removes physical objects.
Clients reconnecting behind the retained event floor receive explicit `resync_required` and must
refresh REST state.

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
- Media grant rows record authorized resource/source scope and expiry without storing tokens;
  signed webhook IDs make participant/call state updates retry-idempotent.

## Deployment boundaries

Local MinIO may use the explicitly labeled development scanner; production supports the default
disabled policy or explicit ClamAV. LiveKit production requires HTTPS/WSS, DNS, a routable public address, UDP
firewall rules, and TURN where direct UDP is unavailable. Client screen/system audio capture
remains platform capability, not a backend guarantee.
