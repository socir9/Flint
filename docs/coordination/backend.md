# Backend coordination

## 2026-12-15 — Shared deletion in direct conversations

Either member of a two-person DM can use `DELETE /messages/{message_id}`
for messages sent by either participant. The server verifies membership, charges
the caller's mutation budget, records the caller in the audit log and queues
`message.deleted` for both users. Attached objects lose download access in the
same transaction and go through existing storage cleanup. Edits remain author-only.
The moderator endpoint and channel permissions are unchanged. No migration is required.
Deploy the server change before releasing clients that expose recipient deletion.

## 2026-10-14 — owner-requested eight-character passwords

Registration and password changes now accept eight Unicode characters, retaining
the 1024-byte transport/hash limit and username-in-password rejection. Login
continues to accept existing credentials without applying new-password policy.
Pydantic schemas, PasswordManager, OpenAPI and shared native validation agree.
No database migration or session protocol change. Deploy only these auth changes
onto the inspected running backend image; preserve the previous image for rollback.
See [release and test evidence](../../screenshare/docs/RELEASE_0.2.22.md).

## 2026-10-13 — large-file transfer protocol 2

Adds owner/target-authorized multipart preparation, part URL renewal/status,
idempotent 202 finalization and cancellation. MinIO parts are completed before a
durable leased worker verifies exact size and whole SHA-256 over frozen bytes;
there is no API file spool/re-upload and no scanner call. Status is `not_scanned`.
Migration dependencies: **20261013_0015**, then **20261013_0016**. Old states,
small/legacy upload routes and realtime-v1 shapes remain compatible. Download
adds SHA-256 ETag/If-Range. Shared leases protect old spool admission as well.

WebSocket checks group current DB rows over 10 ms without authorization caching.
Outbox uses the compatible per-recipient session advisory lock and short SQL
transactions around a bounded Redis call; retry/replay remain at-least-once.
Use direct PostgreSQL/session pooling. See [operator/protocol guide](../LARGE_FILE_TRANSFERS.md)
and [verification](../verification/large-file-transfers-2026-10-13.md).

Record backend changes affecting client contracts, migration dependencies, readiness and test results here.

## 2026-10-09 — default unscanned attachments, 0.1.12

Ordinary attachments accept every type (unsupported/invalid media becomes opaque)
and ignore application per-file/aggregate ceilings, including empty files. New
default and production-valid scanner policy is `disabled`: no scanner calls or
scanner readiness component; completions/messages/realtime report `not_scanned`.
Explicit ClamAV remains optional. Auth, SHA-256/exact size, immutable promotion,
disk streaming/cancellation and avatar/voice validation remain. Previously
quarantined attempts can retry; rejected/expired history is unchanged.

Migration **20261009_0013** changes three size CHECKs to nonnegative; required by
readiness before API activation. It preserves rows; downgrade refuses atomically
if empty files exist. OpenAPI changes minimum size to zero and updates descriptions;
no endpoint or response-field addition. Clients keep returned POST fields unchanged.

Local Linux/Docker **338 PASS, 0 FAIL/ERROR/SKIP**, **97.80%** combined coverage;
Ruff/format/Pyright/Alembic parity PASS. Actual UID10001/read-only runtime passed
empty and 105906193-byte HTTP recipient-hash roundtrips with caps set to one byte
and no scanner. Native Windows backend/hosted CI/production activation NOT RUN.
The initial red cases, fixture/export failures and exact commands are retained in
[the structured evidence](../../server/docs/verification/upload-policy-012.md).
[Deployment recipe](../../server/docs/verification/upload-policy-012-deployment.md)
requires migration before API activation, then scanner stop after readiness/probe;
the 0.1.10 API-only updater cannot be reused unchanged.

## 2026-10-08 — opaque attachments

`UploadPurpose.ATTACHMENT` accepts `application/octet-stream` with any sanitized
filename. The body stays opaque/download-only; existing authorization, size/hash,
quarantine, scanner policy and immutable promotion remain in force. Known media
validation and strict avatar/voice purposes are retained. No schema shape, endpoint
or migration change; the generated OpenAPI MIME description documents this fallback.
Client coordination: CR-018.

Linux/Docker full source suite: **318 PASS, 0 FAIL/SKIP/ERROR**, combined coverage
**97.97409924349276%** against the unchanged 90% gate; Ruff/format/Pyright and
contract parity PASS. Initial 317/1 result is retained: the concurrently running
owned fixture API published outbox events before the existing test could observe
them. Pausing only that fixture API resolved the conflict; it was restored afterward.
Native Windows Python and hosted CI NOT RUN. API deployment is separate from these
local results. [Exact evidence and limits](../../server/docs/verification/opaque-attachments.md).

## 2026-10-08 — large-file transfer and scan provenance (local validation complete)

- Wire addition: `scan_status` on UploadResponse and MessageAttachmentResponse, also carried by
  realtime message snapshots: `clean`, `not_scanned_size`, `not_scanned`, `pending`. Omitted/unknown
  legacy values must never be treated as clean. The client displays an explicit warning for the
  user-approved known scanner-size exception. No DB migration or HTTP endpoint change.
- Application upload/voice caps and aggregate quota defaults are zero/disabled; positive operator
  values still apply. Avatar byte cap removed while pixel/decode/MIME validation remains. Complete
  uses a disk spool, incremental hash and bounded parser/scanner reads. The same verified spool is
  published under a new private key immune to replay of the original signed POST. Claim tokens
  fence concurrent/retried completion; no SQL connection is held during spooling/scanning/download.
- `ORBITCHAT_ALLOW_UNSCANNED_LARGE_UPLOADS=true` is explicit opt-in. Known ClamAV size incapacity may
  publish with `not_scanned_size`; malware, transport failures, timeouts and non-size/unknown
  scanner failures do not use that exception. ClamAV capacity settings and AlertExceedsMax must be
  verified; `ORBITCHAT_CLAMAV_LIMITS_VERIFIED` defaults false and prevents an unchecked silent OK.
- Completion retention grace defaults to 86400 seconds without extending signed POST authority.
  Temporary disk capacity and provider/protocol limits remain real constraints. README records
  crash-orphan/reference-aware janitor needs; no historical/user data was removed.
- Media diagnostics add safe error codes, request IDs, fixed operation phases and source counts;
  raw SDK failure strings are excluded. No RTC protocol or production services changed.
- Before the final avatar review, local Linux/Docker evidence: 284 full-suite tests PASS,
  63 focused regressions PASS,
  97.9747% combined coverage against the unchanged 90% gate; format/lint/strict types/contracts/
  migration checks PASS. Actual non-root/read-only runtime with a dedicated disk spool passed
  >101 MiB HTTP upload, completion and recipient streaming SHA verification. Earlier formatting,
  typing and three fixture-expiry failures remain recorded. Native Windows Python backend NOT RUN;
  hosted CI NOT USED. [Structured report](../../server/docs/verification/native-file-transfer-019.md).
- Unscanned-size exception excludes avatars until profile UI can carry a recipient warning.
  Runtime images use a UID10001-owned `/var/lib/orbitchat/upload-spool`; production needs a dedicated
  disk volume and verified ClamAV capability settings before setting the verification flag.
  Production services were not modified by this validation.

- Final avatar review: mandatory scanning now precedes image decoding; bounded decoder reads and
  header/decoder dimension parity prevent hostile metadata allocation. Originals are preserved.
  Final rerun: **290 full-suite PASS**, **69 focused PASS**, **97.9838%** combined
  coverage, Ruff/format/Pyright PASS. Sparse >2 GiB avatar and >5 MiB original-avatar regressions
  passed. The rebuilt isolated runtime again passed >101 MiB real HTTP recipient hash verification.
  Earlier a4/a5 evidence and source binding remain in the report; production remains unchanged.

- Final dependency audit found 23 advisories in five prior lock entries. Targeted compatible
  httpx2/httpcore2 2.12.0, multidict 6.9.1, PyJWT 2.15.1 and urllib3 2.8.0 updates now pass strict
  unfiltered pip-audit (102 requirements, zero findings/skips/ignores). Security floors are retained.
  Baked lock hashes match source. Final dependencies: **296 full-suite PASS**, **28 contract/auth PASS**,
  **97.9838%** combined coverage, static checks and actual runtime large-file/source/version
  verification PASS. Six JWT regressions cover claim-policy reuse and malformed signed inputs.
  Prior a8/a9 evidence remains bound to its earlier lock; no production auth implementation changed.

## 2026-09-29 — Issues #64-#67

- Channel category/order behavior reuses `Channel.type`, `category_id`, and the existing global `position` unique constraint; no migration was needed. Category deletion relies on `ON DELETE SET NULL` and preserves children.
- Ordering mutations now lock the parent `CommunityServer` before row-level channel locks. Locked channel reads use `populate_existing=True` so concurrent requests do not reorder from stale ORM state. Category membership plus global position remains one transaction/PATCH.
- `ServerCapabilities` now projects `manage_roles` from the existing `Permission.MANAGE_ROLES` evaluator. Role edit/create authorization, role hierarchy, managed-role protection, grant-subset checks, and `role.updated` outbox fanout are unchanged.
- OpenAPI is regenerated as version `0.8.0`; client bindings include `manage_roles`, and no new role endpoint or realtime event was added.
- `contracts/permissions.json` is the shared permission-bit registry; backend contract tests assert exact enum parity, unique bits, and `ALL_PERMISSIONS`. Attachments remain gated by `SEND_MESSAGES`; camera/voice publishing by `SPEAK`; connection by `CONNECT`; screen share by `STREAM`.
- No realtime event name or migration changed. Docker evidence and remaining platform/CI limits are in [the #64-#67 milestone report](../../client/docs/verification/issues-64-67.md).

## 2026-07-13 — Initial backend assessment

### Understanding

- Work is confined to `agent/backend` in `I:\OrbitChat-backend`; `main`, `integration`, and
  `agent/client` are not implementation targets.
- The backend will be a Python 3.12 FastAPI modular monolith with thin HTTP/WebSocket adapters,
  application services, async SQLAlchemy/PostgreSQL persistence, Redis ephemeral/fanout state,
  S3-compatible MinIO storage, and LiveKit-only media authorization.
- `/api/v1` REST and `/api/v1/realtime` are versioned contracts. Durable state changes that emit
  realtime events will use a transactional outbox; clients reconcile idempotent message sends by
  `idempotency_key` and `client_nonce`.
- Authorization is always evaluated server-side for resource membership, blocks, permissions,
  attachment access, and media-room grants.
- Docker services are the required integration environment. Host GUI/media access is prohibited.

### Milestones

1. **M0 Foundation:** locked Python project, configuration, adapters, complete initial schema and
   reviewed Alembic migration, health/readiness, container images, and test infrastructure.
2. **M1 Authentication/users:** Argon2id credentials, short-lived JWT access tokens, hashed rotating
   refresh tokens with family reuse detection, device sessions, account/profile routes, audit hooks,
   and rate-limit foundations.
3. **M2 Relationships/communities:** friends, blocks, direct conversations, servers, members,
   channels, roles, overrides, invitations, and the permission evaluator.
4. **M3 Messaging/realtime:** idempotent messages, replies, reactions, read state, outbox, ordered
   replayable WebSocket events, Redis fanout, presence, typing, heartbeat, and slow-consumer policy.
5. **M4 Storage/voice messages:** presigned upload lifecycle, ownership and quota validation,
   attachment/voice metadata, safe filenames, quarantine/scanning integration point, and cleanup.
6. **M5 Media:** authorization-aware scoped LiveKit tokens, deterministic room names, minimum
   grants, short expiry, and authenticated webhook verification/processing.
7. **M6 Hardening:** structured/redacted logging, request IDs, readiness dependencies, security
   checks, OpenAPI/realtime validation, coverage enforcement, and backend CI.

### Initial decisions and assumptions

- IDs use UUIDv7 represented as canonical UUID strings: time-sortable, globally unique, supported
  by Python 3.12 through a small standards-conformant generator, and native to PostgreSQL `uuid`.
- Access tokens are signed JWTs (short lifetime, no database lookup on every request); refresh
  tokens are opaque, high-entropy, stored only as SHA-256 hashes, rotated transactionally, and tied
  to a server-side device session/token family. Authorization still reads current account/session
  state where required, so JWT possession does not bypass revocation-sensitive operations.
- Permission bits use a documented integer bit set. Denies override allows at channel scope;
  ownership and administrator are explicit short-circuits, with membership checked first.
- Message and collection pagination uses opaque URL-safe cursors ordered by `(created_at, id)`.
- Uploads begin in `pending`, become `quarantined` on completion, and become downloadable only after
  a scanning/verification adapter marks them `ready`; local development may use a documented no-op
  scanner, never direct execution.
- No external skill is currently justified or installed. `uv` is selected for deterministic
  locking because it is available locally and supports PEP 621 projects.

### Expected contract changes

- Replace the bootstrap health-only OpenAPI document with explicit schemas and all required
  `/api/v1` operations, bearer security, cursor pagination, examples, stable enums, and a consistent
  error envelope containing `code`, `message`, `request_id`, and optional `details`.
- Expand realtime JSON Schemas from the generic envelope to an event-type registry covering
  connection, presence, typing, relationship, conversation, message, server/channel/role, read
  state, and call events. Add client commands for acknowledgement, heartbeat, typing, and presence.
- Client impact: persist and rotate refresh tokens securely, send `Idempotency-Key`/`client_nonce`
  for message retries, acknowledge realtime sequences, reconnect with the last processed cursor,
  and treat upload completion as asynchronous until attachment state is `ready`.

### Initial risks and ownership constraints

- The mission is much larger than the bootstrap implementation; concurrency, authorization, and
  integration behavior are the highest-risk areas and will be implemented/tested before polish.
- Root Compose files are bootstrap-owned under `AGENTS.md`, so this branch will not edit them.
  Required Compose changes (migration/seed jobs, API dependency variables, test health checks, and
  disposable volumes) must be applied by the bootstrap/integration owner after backend handoff.
- LiveKit Docker tag verification was previously incomplete; official current documentation/tag
  sources must be checked before claiming the media integration is runnable.
- Production malware scanning, TURN/public networking, TLS, external secrets, metrics export, and
  backup/restore are deployment integrations, not safe local defaults; extension points and exact
  limitations will be documented.

## 2026-07-13 — M0 foundation complete

### Completed functionality

- Locked Python 3.12 project (`uv.lock`) with FastAPI 0.138.2, SQLAlchemy 2.0.51, Alembic 1.18.5,
  asyncpg 0.31.0, Redis client 8.0.1, MinIO SDK 7.2.20, LiveKit API 1.2.0, Argon2 25.1.0,
  PyJWT 2.13.0, Ruff 0.15.21, and Pyright 1.1.411. Pyright's Node runtime is locked as a wheel so
  strict typing runs without network access inside the test network.
- Non-root multi-stage production image and non-root test image, both pinned to the verified Docker
  Official Image `python:3.12.13-slim-bookworm`; production smoke ran read-only with all Linux
  capabilities dropped and reported UID/GID `10001:10001`.
- Async database/session manager, Redis adapter, MinIO adapter, validated fail-closed production
  settings, request IDs, security headers, safe JSON/human logging, log redaction, stable error
  envelope, and dependency-aware health/readiness routes.
- Complete initial relational schema for users/profiles/sessions/refresh rotations, friendships and
  blocks, DMs, servers/members/roles/channels/overrides/invites, messages/reactions/attachments/voice
  metadata/read state, audit records, upload state, per-user event sequences, and outbox events.
- RFC 9562 UUIDv7 generator and database constraints/indexes/cascade behavior. Production startup
  never creates schema automatically.

### Contract and migration changes

- `contracts/openapi.yaml` now explicitly defines versioned liveness/readiness responses, bearer
  security, the stable error envelope, examples, nullable fields, and migration-aware 503 behavior.
- `contracts/realtime/event-envelope.schema.json` now rejects unknown properties and validates
  UUIDv7-compatible event IDs, positive sequences, timestamps, and stable dotted event names.
- Migration `20260713_0001_initial_backend_schema.py` upgrades an empty PostgreSQL database to the
  full initial schema and safely downgrades to base. `alembic check` reports no schema drift.

### Exact verification results

- `docker build --file Dockerfile.test --tag orbitchat-backend-test:m0-final .` — passed.
- `docker build --file Dockerfile --tag orbitchat-backend:m0 .` — passed.
- `docker run ... orbitchat-backend-test:m0-final sh -c "ruff format --check . && ruff check . && pyright && pytest -q --cov=orbitchat --cov-branch --cov-report=term-missing"`
  — passed: formatting clean; Ruff 0 errors; Pyright 0 errors/0 warnings; pytest 12 passed, 0
  failed; branch-aware coverage 89% (698 statements, 63 missed, 32 branches, 10 partial).
- `alembic upgrade head && alembic check` against containerized PostgreSQL 17 — passed; no new
  upgrade operations detected.
- `alembic downgrade base && alembic upgrade head` against containerized PostgreSQL 17 — passed.
- Production container `/health/live` Docker health and `/api/v1/health/ready` smoke — passed;
  PostgreSQL, Redis, and MinIO all reported `ready`.
- `uv run openapi-spec-validator ../contracts/openapi.yaml` — passed.
- Draft 2020-12 `validator_for(schema).check_schema(schema)` for the realtime envelope — passed.
- `docker run --rm orbitchat-backend-test:m0-final pip-audit` — passed: no known third-party
  dependency vulnerabilities; the local `orbitchat-server` package was correctly skipped as not a
  PyPI distribution.

### Known limitations and integration-owner requests

- M0 coverage is 89%, below the final 90% gate; adapter error branches and subsequent feature code
  will receive tests before M6. Authentication/authorization/idempotency/realtime branch gates are
  not applicable until their milestones.
- Bootstrap-owned `compose.yaml` declares `minio-init` with an entrypoint/command combination that
  makes the pinned `mc` image print help and exit 1. A one-off command using the same image created
  the test bucket successfully. Integration owner should change it to an explicit shell entrypoint
  invocation and add a successful-completion dependency for API/migration/test jobs.
- The bootstrap Compose network is `internal`; on this Docker Desktop version that prevents its
  declared host-published ports. Backend verification therefore runs correctly inside the network,
  but the documented host port workflow needs integration-owner review.
- Root Compose still needs migration and deterministic seed jobs, API dependency environment
  variables, health-gated test dependencies, disposable test volumes, and LiveKit update from
  `v1.9.10` to the currently verified stable `v1.13.3` (or an integration-reviewed newer patch).
- Client impact at M0 is limited to using `/api/v1/health/*`, reading the `X-Request-ID` response
  header, and parsing errors as `{error:{code,message,request_id,details?}}`.

Milestone implementation commit: `57fa3de6679a147576499c014035b6d722b2e06f`.

## 2026-07-13 — M1 authentication and users complete

### Completed functionality

- Registration and generic-failure login with normalized unique usernames, Argon2id password
  hashing, safe profile creation, and security audit records.
- Short-lived, fixed-algorithm HS256 access JWTs with issuer/audience/type/schema/session/password
  version claims and bounded clock skew. Every authenticated request rechecks account and device
  session state so disablement, password changes, and revocation take effect immediately.
- Opaque 256-bit refresh tokens stored only as SHA-256 hashes, rotating in a locked transaction.
  Reuse of any consumed token marks the device session suspicious and revokes its complete token
  family. A two-connection concurrency test proves that simultaneous refresh attempts produce one
  success and one reuse response, leaving the family revoked.
- HttpOnly, SameSite=Strict refresh cookie (`Secure` and `__Host-` prefixed in production); refresh
  values are absent from JSON responses and from OpenAPI. Login/register/refresh return only the
  access token and public session metadata.
- Current-user/public-user reads, profile updates, privacy-aware user lookup, and opaque signed
  cursor search. Block relationships hide public lookups in both directions.
- Device-session listing, individual termination, current-session logout, logout-all, and password
  change foundations. Password change increments a credential version and revokes every session.
- Redis-backed authentication rate limits keyed through a privacy HMAC and configured to fail
  closed when Redis is unavailable. Audit metadata contains identifiers, never credentials.

### Contract and migration changes

- `contracts/openapi.yaml` is now version `0.2.0` and explicitly defines all M1 health,
  authentication, session, password, profile, public-user, and search operations; bearer security,
  examples, cursor pagination, stable enums, and the common error envelope are validated against
  the implementation route set.
- Client integration: store only the returned access JWT in process memory; let the platform HTTP
  cookie jar retain the HttpOnly refresh cookie; send cookie credentials to refresh/logout; replace
  the bearer after every successful refresh; on `AUTH_REFRESH_REUSED`, clear local authentication
  state and require login. Never attempt to read the refresh cookie from application code.
- No M1 migration was required: the reviewed M0 initial migration already contains the user,
  profile, device-session, refresh-token, audit, and block tables used here. `alembic check` reports
  no model/migration drift.

### Exact verification results

- `docker build --pull --file Dockerfile.test --tag orbitchat-backend-test:m1 .` — passed.
- `docker build --pull --file Dockerfile --tag orbitchat-backend:m1 .` — passed.
- `docker run --rm --network orbitchat-backend-m0_dev --volume <contracts>:/contracts:ro ... orbitchat-backend-test:m1 sh -ec 'ruff format --check .\nruff check .\npyright\npytest -q --cov=orbitchat --cov-branch --cov-report=term-missing'`
  — passed: 47 files formatted; Ruff 0 errors; Pyright 0 errors/0 warnings; pytest 59 passed, 0
  failed; branch-aware coverage 94% (1,333 statements, 55 missed, 114 branches, 22 partial).
- Authentication HTTP adapters, dependencies, schemas, security primitives, and application service
  reached complete branch coverage. Tests cover enumeration resistance, token expiry, malformed
  tokens, revoked/expired sessions, disabled accounts, password-version invalidation, sequential
  rotation, concurrent reuse, generic validation errors, rate limiting, session controls, and
  horizontal profile privacy.
- `docker run ... orbitchat-backend-test:m1 alembic check` — passed; no new upgrade operations
  detected against containerized PostgreSQL 17.
- `docker run --rm orbitchat-backend-test:m1 pip-audit` — passed: no known third-party dependency
  vulnerabilities; only the local non-PyPI `orbitchat-server` package was skipped.
- Test infrastructure uses current stable `httpx2==2.5.0`, matching Starlette 1.3's maintained test
  client integration; the full final run completed without deprecation warnings.

### Known limitations and client-impact notes

- Account disablement and password change have service foundations, but an end-user password-change
  route and administrative account-state route are intentionally deferred to hardening/moderation
  policy work. No password-reset/email-verification workflow is claimed.
- Rate limits are implemented for authentication entry points; per-route/user/server quotas are
  expanded in their owning milestones.
- Root Compose corrections and LiveKit-version update remain integration-owner work as recorded in
  M0. No root/shared or client-owned file was modified.

Milestone implementation commit: `6e999b22de989e02dfa7b779ac2bf491e02f6c22`.

## 2026-07-13 — M2 relationships and communities complete

### Completed functionality

- Full friend-request lifecycle, canonical friendships, friend removal, block/unblock, and block
  privacy. Pair-ordered user locks serialize opposing requests, friendship changes, blocks, and DM
  creation; blocking atomically removes friendship and cancels pending requests.
- Idempotent one-to-one direct-conversation creation for current friends, membership-protected get
  and list operations, and deterministic participant reconciliation.
- Community creation/list/get/update/delete with owner membership and managed `@everyone` role
  created in one transaction. Member listing, self nickname changes, owner-protected leave, kick,
  ban/unban, rejoin, and role cleanup are implemented.
- Integer permission bit set and one central evaluator shared by every community operation. It
  checks active membership first, handles owner/administrator short-circuits, applies private
  channel defaults, and evaluates `@everyone`, aggregate-role, then member overrides with deny
  before allow. Unknown bits and cross-server targets fail closed.
- Role create/update/reorder/delete, assignment/removal, permission-subset rules, managed-role
  protection, and strict role/member hierarchy. Delegated role creation is placed below its creator
  without violating the unique-position constraint.
- Text/voice/category channel create/list/get/update/reorder/delete, category ownership/type checks,
  visibility filtering, explicit role/member permission overrides, and structured voice media
  settings.
- Invite create/list/preview/join/revoke with short unguessable codes, optional expiry/channel/max
  uses, creator/manager controls, owner-block privacy, ban enforcement, idempotent active-member
  joins, and `SELECT FOR UPDATE` use-limit accounting.
- Safe audit records and transactional, per-recipient sequenced outbox events are written with M2
  mutations. Redis delivery/WebSocket consumption remains M3 work; no live-delivery claim is made.

### Contract, realtime, and migration changes

- `contracts/openapi.yaml` is version `0.3.0` and is now deterministically generated by
  `server/scripts/export_openapi.py` from the implemented FastAPI graph. Every JSON request and
  response media type has an example; bearer and rotating-cookie security schemes, explicit
  Pydantic schemas, stable enums, errors, nullable fields, and all M2 operations are validated.
- Added channel-override operations:
  `PUT|DELETE /channels/{channel_id}/permission-overrides/{target_type}/{target_id}`. Member targets
  use `ServerMember.id`; role targets use `ServerRole.id`.
- The realtime envelope now enumerates the complete stable MVP event-type registry. M2 persists
  `friend.requested`, `friend.request.accepted`, `friend.request.rejected`, `friend.removed`,
  `user.blocked`, `conversation.created`, `server.updated`, `member.joined`, `member.updated`,
  `member.left`, `channel.created`, `channel.updated`, `channel.deleted`, and `role.updated`.
- No M2 migration was added because reviewed migration `20260713_0001` already contains every M2
  table, constraint, and index. `alembic check` reports no drift; a fresh dedicated database passed
  upgrade, check, downgrade-to-base, and re-upgrade.

### Exact verification results

- `docker build --pull --file Dockerfile.test --tag orbitchat-backend-test:m2 .` — passed.
- `docker build --pull --file Dockerfile --tag orbitchat-backend:m2 .` — passed.
- `docker run --rm --network orbitchat-backend-m0_dev --volume <contracts>:/contracts:ro ... orbitchat-backend-test:m2 sh -ec 'ruff format --check .\nruff check .\npyright\npytest -q --cov=orbitchat --cov-branch --cov-report=term-missing'`
  — passed: 67 files formatted; Ruff 0 errors; Pyright 0 errors/0 warnings; pytest 75 passed, 0
  failed; branch-aware coverage 92% (2,472 statements, 131 missed, 340 branches, 75 partial).
- Authentication and the complete central permission evaluator each have complete branch coverage.
  Integration tests exercise horizontal/vertical denial, every override tier, owner/admin behavior,
  ignored cross-targets, missing/inactive membership, missing configuration, delegated hierarchy,
  blocks, bans, and private-channel non-disclosure.
- Concurrent opposing friend requests — passed: exactly one `201`, one `409`, one pending pair.
- Concurrent single-use invite joins — passed: exactly one `200`, one exhausted `404`, uses never
  exceeded the database constraint.
- Dedicated empty PostgreSQL command sequence
  `alembic upgrade head; alembic check; alembic downgrade base; alembic upgrade head` — passed; the
  temporary database was removed after verification.
- `docker run --rm orbitchat-backend-test:m2 pip-audit` — passed: no known third-party dependency
  vulnerabilities; only the local non-PyPI distribution was skipped.
- Production image read-only/capabilities-dropped smoke — passed at UID/GID `10001:10001`; app route
  graph loaded without a writable root filesystem.

### Client integration instructions and known limitations

- Use only IDs returned by the API. For channel overrides, send a member record ID rather than a
  user ID. Treat a `404` for a server/channel/invite as either absence or intentionally hidden
  authorization state; do not expose a different UI error that leaks membership.
- Permission integers are authoritative server output. Clients may label known bits but must never
  infer access locally or send unknown bits. Refresh server/channel/role/member state after an
  outbox-backed realtime event once the M3 WebSocket gateway is available.
- One-to-one conversation creation requires an accepted friendship. A later block prevents new
  relationship actions and will prevent sends in M3; existing history membership is retained.
- Server ownership transfer, server bans as a separate history resource, and pagination/quotas for
  small configuration collections are not yet exposed. Large message collections use cursors in
  M3; server-side collection caps/pagination are revisited in M6 hardening.
- Root Compose requests from M0 remain open with the integration owner. This branch did not change
  root/shared or client-owned files.

Milestone implementation commit: `e0d086a57b322ea404f74eed2d7bd926fc9338e8`.

## 2026-07-13 — M3 messaging and realtime complete

### Completed functionality

- Channel and direct-conversation message list/create, single-message get/edit/delete, replies,
  reactions, and monotonic read state. Every lookup re-authorizes membership, channel visibility,
  message permissions, DM participation, and active block relationships; hidden targets use
  non-disclosing `404` responses.
- Message sends require `Idempotency-Key`. PostgreSQL `INSERT ... ON CONFLICT DO NOTHING` plus the
  unique author/scope/key constraint makes simultaneous retries converge on one UUID. The original
  request returns `201`, an exact retry returns `200`, and reuse with different content, reply, or
  nonce returns `409 idempotency_conflict`. Replies and read-state targets must be undeleted
  messages in the same authorized scope.
- Opaque signed cursor pagination, deterministic descending `(created_at,id)` ordering, reply
  reconciliation, author-only edits, owner/permission-based channel moderation, tombstone deletes,
  idempotent reaction upserts, and safe audit records.
- Transactional recipient-local outbox events for message create/update/delete, reaction
  add/remove, and read-state updates. Two publisher instances are tested concurrently against real
  PostgreSQL and Redis; PostgreSQL advisory transaction locks preserve each recipient's order and
  published rows are retry-safe.
- Authenticated `/api/v1/realtime` WebSocket with `connection.ready`, bounded replay, per-user
  positive durable sequence, sequence-zero ephemeral/control frames, acknowledgement validation,
  duplicate suppression, live-gap recovery, explicit resynchronization, heartbeat, idle timeout,
  bounded outgoing queues, `4408` slow-consumer handling, and cancellation-shielded cleanup.
- Redis-backed presence with multi-device aggregation, privacy preferences, block filtering, TTL,
  refreshed `expires_at`, invisible-to-offline projection, and no heartbeat database writes.
  Redis-backed typing is authorized per target, per-device/scope throttled, and automatically
  stopped on timeout or disconnect.
- Cross-instance fanout, retained replay, expired/ahead/oversized cursor resync, malformed command
  errors, invalid handshake rejection, direct/channel typing authorization, reconnect without
  duplicate delivery, active typing cleanup, and multi-device disconnect transitions are covered
  with real PostgreSQL and Redis.

### Contract, realtime, and migration changes

- `contracts/openapi.yaml` is version `0.4.0` and adds all message, reaction, and read-state routes.
  Both message-create operations explicitly document `201` creation and `200` exact replay,
  required idempotency headers, cursor pagination, request/response examples, common errors, and
  nullable tombstone fields.
- `contracts/realtime/event-envelope.schema.json` now defines sequence `0` for ephemeral/control
  frames and positive per-user sequences for durable frames. Added canonical
  `client-command.schema.json` and `error.schema.json`; all schemas use JSON Schema 2020-12 and are
  contract-tested.
- Newly emitted durable types: `message.created`, `message.updated`, `message.deleted`,
  `reaction.added`, `reaction.removed`, and `read_state.updated`. Newly emitted ephemeral/control
  types: `connection.ready`, `connection.heartbeat`, `connection.resync_required`,
  `presence.changed`, `typing.started`, and `typing.stopped`. The publisher also activates live
  delivery of the M2 friend/conversation/server/member/channel/role outbox types.
- No M3 migration was added: reviewed migration `20260713_0001` already contains messages,
  reactions, read states, event sequences, and outbox constraints. `alembic check` reports no model
  drift.

### Exact verification results

- `docker build --pull --file Dockerfile.test --tag orbitchat-backend-test:m3 .` — passed.
- `docker build --pull --file Dockerfile --tag orbitchat-backend:m3 .` — passed.
- `docker run --rm --network orbitchat-backend-m0_dev --volume <contracts>:/contracts:ro ...
  orbitchat-backend-test:m3 sh -ec 'ruff format --check . && ruff check . && pyright && pytest -q
  -W error --cov=orbitchat --cov-branch --cov-report=term-missing --cov-fail-under=90'` — passed:
  82 files formatted; Ruff 0 errors; Pyright 0 errors/0 warnings; pytest 91 passed, 0 failed;
  branch-aware coverage 92.60% (3,398 statements, 167 missed, 550 branches, 109 partial).
- Coverage's missing-line/branch report contains no uncovered arc in `MessageService.create`,
  `realtime.outbox.enqueue_event(s)`, or `RealtimeConnection._queue_event`; idempotency and durable
  sequence decision logic therefore retain complete branch coverage. The simultaneous-send test
  produces exactly one `201`, one `200`, one persisted message, and one final message ID.
- `docker run ... orbitchat-backend-test:m3 alembic check` — passed: no new upgrade operations.
- `docker run --rm orbitchat-backend-test:m3 pip-audit` — passed: no known third-party dependency
  vulnerabilities; only the local non-PyPI `orbitchat-server` distribution was skipped.
- `docker run --rm --read-only --cap-drop ALL --tmpfs /tmp:rw,noexec,nosuid,size=16m
  orbitchat-backend:m3 python -c <route-and-uid-smoke>` — passed at UID/GID `10001:10001`; the
  immutable image loaded the message route graph and realtime router with an unwritable root.

### Client integration instructions and known limitations

- Generate one unpredictable `Idempotency-Key` for each optimistic send and retain it through
  retries. Reconcile the optimistic item with the returned server `id`; treat `200` and `201` as
  success and never reuse the key for changed input. Store `client_nonce` only as a UI correlation
  value; the server key is the deduplication authority.
- Connect with `Authorization: Bearer <access-token>` and `?after=<highest-processed-sequence>`.
  Process positive sequences strictly in order, deduplicate `event_id`, persist the highest
  processed sequence, and send `{"op":"ack","sequence":N}`. Sequence-zero events are ephemeral
  and must not advance the cursor. On close `4409` or `connection.resync_required`, refetch REST
  state and establish a new cursor baseline; on `4408`, reconnect after fixing idle/consumer lag.
- Honor presence `expires_at` locally and derive offline when it passes. Send heartbeat within the
  server-advertised interval, throttle typing in the UI, and still accept server auto-stop as
  authoritative. Never infer channel/DM authorization from a previously received event.
- Automated outbox-retention deletion and state-snapshot endpoints remain M6 hardening work; the
  bounded replay path already fails closed to explicit resync. Attachments/voice messages are M4,
  and LiveKit authorization/call events are M5. Root Compose integration requests remain owned by
  the bootstrap/integration owner; no root, client, or client-CI file was modified.

Milestone implementation commit: `2a54217c5f4079d55cbb352934565018397bef2d`.

## 2026-07-13 — M4 files and voice messages complete

### Completed functionality

- Authenticated upload preparation, completion, status, download, and deletion under
  `/api/v1/uploads`. Preparation authorizes the channel or direct-conversation target, reserves
  user/server quota under row locks, creates an opaque owner-scoped object key, and returns a
  short-lived exact-size/content-type MinIO POST policy. Permanent MinIO credentials are never
  returned.
- Completion verifies object existence, exact size, SHA-256 in constant time, claimed MIME against
  inspected bytes, filename/extension safety, bounded image dimensions, server-derived audio
  duration/codec, and the configured malware verdict before transitioning quarantine to ready.
  Rejected, expired, infected, and deleted objects fail closed and are cleanup candidates.
- Allowed formats are PDF, UTF-8 plain text, PNG/JPEG/GIF, MP4/WebM video, MP3, WAV, Ogg, and
  WebM audio. Voice messages are restricted to verified WAV PCM, Ogg Opus, or WebM Opus and the
  configured duration/size limits; client waveform samples are bounded visualization metadata and
  are explicitly not trusted for duration.
- Production configuration requires the ClamAV scanner. The adapter uses ClamAV's NUL-framed
  `VERSIONCOMMANDS` compatibility check and chunked `INSTREAM` protocol. Development/test may use
  the explicit `development_allow` scanner; readiness reports scanner connectivity.
- Message creation accepts at most ten ready, same-owner, same-target upload IDs. Attachment order
  is stable, idempotency includes ordered upload IDs, concurrent attachment claims serialize, and
  a voice message must be the message's sole attachment. Attachment metadata is returned in message
  REST/realtime payloads. Tombstone deletion schedules associated physical objects for cleanup.
- Downloads re-authorize current message scope for non-owners and use attachment disposition,
  UTF-8 filename encoding, `nosniff`, sandbox CSP, and private/no-store headers. No uploaded content
  is executed or served directly by the API process.
- `python -m orbitchat.uploads.cleanup --limit N` performs bounded, `SKIP LOCKED` cleanup of
  abandoned/terminal uploads. Real MinIO policy submission, content download authorization,
  quota concurrency, checksum/type rejection, quarantine retry, deletion, cleanup, and voice
  metadata are integration-tested.
- A realtime shutdown regression was fixed while exercising attachment events: presence
  initialization now completes before `connection.ready`, making ready a true lifecycle barrier,
  and SQLAlchemy session return is AnyIO-cancellation-shielded. Immediate reconnect no longer leaks
  asyncpg pool connections.

### Contract, realtime, and migration changes

- `contracts/openapi.yaml` is version `0.5.0` and adds `POST /uploads/prepare`,
  `POST /uploads/{upload_id}/complete`, `GET /uploads/{upload_id}`,
  `GET /uploads/{upload_id}/content`, and `DELETE /uploads/{upload_id}` with explicit upload,
  attachment, voice metadata, POST-policy, error, and binary-download schemas/examples.
- Both message-create request schemas add ordered `attachment_ids`; all message responses add
  ordered `attachments`. Existing message event type names and envelopes are unchanged because
  realtime events embed the expanded canonical message representation.
- Migration `20260713_0002_upload_inspection_metadata.py` adds server/scope, verified image/audio,
  and bounded waveform metadata to storage objects; a server/state cleanup index; and nonnegative,
  unique per-message attachment positions. It replaces the original unsafe JSON waveform check
  with a type-guarded PostgreSQL check. The reviewed downgrade removes the M4 additions.
- Client contract-request coordination contained no pending requests, so no incompatible request
  was silently adopted.

### Exact verification results

- `docker build --pull --file Dockerfile.test --tag orbitchat-backend-test:m4 .` — passed using
  `python:3.12.13-slim-bookworm@sha256:8a7e7cc04fd3e2bd787f7f24e22d5d119aa590d429b50c95dfe12b3abe52f48b`.
- `docker build --pull --file Dockerfile --tag orbitchat-backend:m4 .` — passed using the same
  pinned official Python base digest.
- `docker run --rm --network orbitchat-backend-m0_dev ... orbitchat-backend-test:m4 pytest -q
  -W error --cov=orbitchat --cov-branch --cov-report=term-missing --cov-fail-under=90` — passed from
  the immutable image against real PostgreSQL 17, Redis 8, and MinIO: 109 passed, 0 failed;
  93.14% branch-aware coverage (4,162 statements, 189 missed, 764 branches, 131 partial).
- `docker run ... orbitchat-backend-test:m4 pytest -q -W error tests/integration/test_realtime.py
  tests/integration/test_foundation.py::test_anyio_cancelled_database_scope_returns_checked_out_connection`
  — passed: 7 passed, 0 failed, including immediate reconnect and cancellation cleanup.
- `docker run --rm -v <contracts>:/contracts:ro orbitchat-backend-test:m4 pytest -q
  tests/contract/test_contracts.py` — passed: 5 passed, 0 failed.
- Dedicated empty PostgreSQL sequence `alembic upgrade head; alembic check; alembic downgrade base;
  alembic upgrade head; alembic check` — all five commands exited 0; both migrations upgraded,
  the complete downgrade reached base, and both schema-drift checks reported no new operations.
  The temporary database was force-dropped after verification.
- `docker run --rm orbitchat-backend-test:m4 pip-audit` — passed: no known third-party dependency
  vulnerabilities; only the local non-PyPI `orbitchat-server` distribution was skipped.
- `ruff format .` — passed: 94 files unchanged; `ruff check --no-cache .` — passed with 0 errors;
  `pyright` — passed with 0 errors, 0 warnings, and 0 informational findings.
- Production image read-only/capabilities-dropped/no-new-privileges smoke — passed at UID/GID
  `10001:10001`; immutable OpenAPI generation found all 47 paths including prepare and authorized
  content download.

### Client integration instructions and known limitations

- Prepare an upload only after choosing its final channel or DM target. POST the sanitized display
  metadata, exact byte size, SHA-256, purpose, and exactly one target to `/uploads/prepare`; then
  multipart-POST every returned field unchanged plus `file` to `upload_url`. Call `/complete` only
  after storage returns success. A completed `ready` upload ID can then be placed in the ordered
  `attachment_ids` array of one message send; preserve that array on idempotent retries.
- Treat `pending` and `quarantined` as non-attachable, `ready` as attachable, and all other states as
  terminal. Render/download from the authenticated relative `download_path`; never persist the
  presigned upload URL, expose its fields in logs, or construct a MinIO URL. For a voice message,
  send exactly one `voice_message` upload and no text/other attachment.
- The current completion path buffers one bounded object (maximum 25 MiB) for inspection/scanning.
  Production-scale streaming scanners and asynchronous quarantine workers are future hardening,
  not claimed here. MP3 is an ordinary attachment, not an accepted recorded-voice format.
- A real ClamAV daemon was not available in the bootstrap-owned Compose environment; the official
  wire protocol is unit-tested with a fake TCP daemon, and production fails closed unless ClamAV is
  selected, but no real-daemon integration pass is claimed. Integration owner request: add a pinned,
  verified ClamAV service plus health dependency to shared Compose/test Compose.
- Integration owner requests also remain for a browser-reachable worktree-specific MinIO public
  endpoint and a scheduled one-shot upload-cleanup job. This backend branch did not edit root/shared
  Compose or client-owned files.

Milestone implementation commit: `429c1858d709802464034d38b9468bea3a56d4f4`.

## 2026-07-13 — M5 LiveKit media authorization complete

### Completed functionality

- Authenticated `POST /api/v1/media/token` resolves only application-owned resources; clients
  cannot choose a LiveKit room or participant identity. Voice-channel requests recheck active
  membership, channel visibility, connect/speak/stream permissions, channel video/screen settings,
  and exact requested publish sources. Direct-call requests recheck DM participation and current
  block state.
- Backend-generated rooms are `oc_v1_vc_<server UUID hex>_<channel UUID hex>` for voice channels
  and `oc_v1_dm_<conversation UUID hex>` for direct calls. Participant identities are
  `oc_u_<user UUID hex>_s_<device-session UUID hex>`, allowing isolated multi-device sessions.
- Five-minute-by-default participant JWTs use the minimum exact LiveKit grants: room join and
  subscribe, optional allowlisted `canPublishSources`, and no data publish, room create/list/admin,
  recording, or own-metadata mutation. Empty publish sources produce a subscribe-only token.
  Tokens are never persisted; bounded grant metadata, expiry, source scope, and a safe audit event
  are stored. Redis-backed issuance limits fail closed when Redis is unavailable.
- `POST /api/v1/media/webhooks/livekit` accepts only bounded raw
  `application/webhook+json`. The official LiveKit Python server SDK verifies the Authorization
  JWT and body SHA-256 before parsing. Event IDs are transactionally deduplicated.
- Verified `room_started`, `room_finished`, `participant_joined`, `participant_left`, and
  `participant_connection_aborted` events for known rooms/grants update participant state and
  write per-recipient `call.state_changed` or `voice_channel.membership_changed` outbox events.
  Participant updates use a PostgreSQL advisory transaction lock, reject stale state transitions,
  and recheck current application authorization. Foreign rooms, forged server/channel mappings,
  malformed identities, expired/unbound grants, and blocked/unauthorized joins are acknowledged
  without publishing or leaking state.
- Readiness now calls LiveKit's authenticated RoomService in addition to PostgreSQL, Redis, MinIO,
  and the scanner. Internal administration and public client URLs are separate configuration;
  production requires TLS for both.

### Contract, realtime, migration, and compatibility changes

- `contracts/openapi.yaml` is version `0.6.0` and defines explicit media request/response enums,
  examples, bearer security, all documented error responses, and the raw LiveKit webhook media
  type. The response fields are `server_url`, `participant_token`, `room_name`,
  `participant_identity`, `resource_type`, `resource_id`, `publish_sources`, and `expires_at`.
- Existing stable realtime type names `call.state_changed` and
  `voice_channel.membership_changed` are now emitted. The generic version-1 envelope is unchanged;
  the domain examples now show the complete voice-membership payload.
- Migration `20260713_0003_livekit_media_authorization.py` creates bounded media-grant,
  verified-webhook-event, and participant-state tables with user/session foreign keys, expiry and
  enum checks, unique room/identity state, event provenance, and resource/state indexes. Its
  reviewed downgrade removes the M5 tables.
- The shared Compose files still pin `livekit/livekit-server:v1.9.10`. LiveKit's official v1.9.11
  release notes state that v1.9.10 can panic and contains its crash fix
  (https://github.com/livekit/livekit/releases/tag/v1.9.11). Integration-owner action is required:
  replace that shared pin with the tested `livekit/livekit-server:v1.13.3` digest
  `sha256:483b8b7b5b0654f91f1e8bdc7b46fcd37fd9911612ecf627f97e3185a89825bd`,
  add a real health dependency, and align its API secret with the backend. This backend branch did
  not modify bootstrap-owned Compose.
- Client contract-request coordination contained no pending request, so no incompatible client
  dependency was silently adopted.

### Exact verification results

- `docker build --pull -f server/Dockerfile -t orbitchat-backend:m5 server` and
  `docker build --pull -f server/Dockerfile.test -t orbitchat-backend-test:m5 server` — both passed
  using official `python:3.12.13-slim-bookworm` digest
  `sha256:8a7e7cc04fd3e2bd787f7f24e22d5d119aa590d429b50c95dfe12b3abe52f48b`.
- `docker run --rm orbitchat-backend-test:m5 ruff format --check --no-cache .` — passed: 103
  files formatted. `ruff check --no-cache .` — passed: 0 errors. `pyright` — passed: 0 errors,
  0 warnings, 0 informational findings.
- `docker run --rm --network orbitchat-backend-m0_dev -v <contracts>:/contracts:ro ...
  orbitchat-backend-test:m5 pytest -q -W error --cov=orbitchat --cov-branch --cov-report=term
  --cov-fail-under=90` — passed against real PostgreSQL 17, Redis 8, MinIO, and
  `livekit/livekit-server:v1.13.3`: 125 passed, 0 failed in 76.88 seconds; 93.78% branch-aware
  coverage (4,551 statements, 189 missed, 854 branches, 131 partial). The focused media/API/SDK
  suite passed 15/15 with 99% branch-aware coverage.
- The immediately preceding aggregate invocation omitted the required `/contracts` mount: 120
  passed and five contract file reads failed. The corrected immutable-image command above passed
  all 125; no product defect was hidden. An earlier focused test iteration had one faulty
  SQLAlchemy JSON assertion, which was corrected before the final 15/15 and aggregate runs.
- `docker run --rm -v <contracts>:/contracts:ro orbitchat-backend-test:m5 pytest -q -W error
  -p no:cacheprovider tests/contract` — passed: 5 passed, 0 failed. OpenAPI was regenerated with
  `PYTHONPATH=/workspace/src` before this validation.
- A dedicated empty PostgreSQL database ran `alembic upgrade head; alembic check; alembic
  downgrade base; alembic upgrade head; alembic check` — all five commands exited 0, all three
  revisions upgraded/downgraded, both drift checks reported no new operations, and the temporary
  database was removed.
- `uv export --frozen --no-emit-project --format requirements-txt` followed by `pip-audit --strict
  --disable-pip --requirement <locked export>` — passed: no known third-party vulnerabilities. A
  preliminary environment-wide strict audit exited 1 solely because the private
  `orbitchat-server` distribution is not on PyPI; the corrected locked third-party audit is the
  authoritative result.
- A restricted runtime smoke used read-only root, all Linux capabilities dropped,
  `no-new-privileges`, and no host port. It passed at UID/GID `10001:10001`; `/api/v1/health/ready`
  returned `ready` for database, Redis, storage, scanner, and LiveKit. The real LiveKit server also
  accepted an API-issued scoped subscribe-only token at `/rtc/validate`; this verifies token/server
  compatibility, not end-to-end WebRTC media transport.

### Client integration instructions and known limitations

- POST an application `resource_type` (`voice_channel` or `direct_call`), its `resource_id`, and
  the exact desired `publish_sources`. Never derive or submit a room name. Pass `server_url` and
  `participant_token` directly to the LiveKit client and use the returned room/identity only for
  reconciliation. Do not log or persist the participant token; request a fresh token when expired
  or after application authorization changes.
- Request `microphone` for voice, `camera` for video, `screen_share` for display video, and both
  `screen_share` plus `screen_share_audio` when the platform can capture system audio. An empty list
  is listen-only. System-audio availability and user consent are desktop/platform responsibilities;
  server authorization does not prove that a device can capture or publish a track.
- Consume media events through the existing ordered WebSocket protocol. Treat
  `voice_channel.membership_changed` data as room/resource/server/channel/user/identity/state, and
  `call.state_changed` as room/resource/conversation plus state (and participant details when
  applicable). Continue REST/application reconciliation after reconnect because LiveKit webhook
  delivery is retried but not an absolute durable source of truth.
- No real microphone, camera, screen, TURN, packet-loss, or multi-network WebRTC session was run in
  this headless backend worktree. Production still needs public UDP/TCP reachability, TLS, a public
  IP/NAT mapping, TURN/TLS fallback, a browser-reachable `ORBITCHAT_LIVEKIT_PUBLIC_URL`, and
  end-to-end client/platform tests. Token issuance must not be presented as proof that media works.
- Private-call ringing/accept/decline UX and call-history resources are not separate backend
  entities in this MVP; `direct_call` authorizes an existing DM room. Automated grant/webhook-row
  retention and richer call-state reconciliation remain M6 hardening work.

Milestone implementation commit: `7ca815cec48552237c8098fe336315a0b01d3853`.

## 2026-07-13 — M6 hardening and backend handoff complete

### Completed functionality

- Every HTTP request is bounded by `ORBITCHAT_MAX_REQUEST_BODY_BYTES` before schema parsing,
  including chunked bodies. Oversized requests receive the standard `413 request_too_large`
  envelope and close the connection. API responses add no-store, deny-by-default CSP, nosniff,
  no-referrer, and camera/microphone/display-capture denial headers; production additionally adds
  HSTS and disables interactive docs.
- HTTP completion logs now use route templates rather than concrete resource IDs or invitation
  codes, provide safe request ID/method/status/latency/error-class fields for JSON logs, and redact
  bearer credentials, named secrets, exception text, and URI passwords in both log formats.
- An opt-in, authenticated `GET /api/v1/metrics` integration point exposes only process-local,
  bounded Prometheus method/status totals, in-flight requests, and aggregate duration. It is
  omitted from OpenAPI, disabled by default, uses constant-time token comparison, and rejects weak
  production tokens.
- Invitation create, preview, and join operations now have Redis-backed per-user/action limits
  before invite lookup. They return `429` with `Retry-After` when exhausted and fail closed with a
  non-enumerating `503` if Redis is unavailable.
- `python -m orbitchat.maintenance.cleanup --limit N` performs bounded retention with PostgreSQL
  row locks and `SKIP LOCKED`. It removes only old published outbox rows, old expired media grants,
  inactive participants, and unreferenced webhook events while preserving pending replay,
  referenced webhooks, and active media state.
- `.github/workflows/backend.yml` now uses a pinned Python/uv toolchain, exact lock cache, full-SHA
  official GitHub actions, digest-pinned PostgreSQL/Redis/MinIO/LiveKit services, format/Ruff/type/
  contract/audit/SBOM gates, empty migration verification, the complete real-service test suite,
  90% coverage enforcement, downgrade/re-upgrade verification, restricted runtime smoke, reports,
  failure logs, and unconditional cleanup. No test failure is hidden with `continue-on-error`.

### Contract, realtime, migration, and compatibility changes

- `contracts/openapi.yaml` is version `0.7.0`. Every JSON request-body operation explicitly
  documents `413`; invitation create/get/join document `429` and `503`; examples have status-aware
  error codes. Generation is deterministic, contains no YAML aliases, and matches all implemented
  REST operations. Metrics intentionally remains an operator-only hidden endpoint.
- Realtime event and command shapes are unchanged. Retention preserves unpublished outbox events;
  clients reconnecting behind the retained event floor continue receiving the existing
  `connection.resync_required` event and must refresh REST state.
- M6 creates no database revision. Existing revisions `20260713_0001`, `20260713_0002`, and
  `20260713_0003` remain the complete reviewed migration chain and pass empty upgrade, downgrade to
  base, re-upgrade, and both schema-drift checks.
- Client contract-request coordination contained no pending request, so no incompatible client
  dependency was silently adopted.

### Exact verification results

- `docker build --pull --file server/Dockerfile --tag orbitchat-backend:m6 server` — passed;
  immutable runtime image ID
  `sha256:f16ff9e30855eb1f9507610063c462519c2c2e8538aa0a1bf9c7af7f63395c44`, user
  `10001:10001`. Final `docker build --pull --file server/Dockerfile.test --tag
  orbitchat-backend-test:m6 server` — passed; image ID
  `sha256:9878d0f46b970eb27217795f84c9fce779ceec585b89a9a3806db7a259d59e67`, user
  `10001:10001`.
- `docker run --rm --network orbitchat-backend-m0_dev -v <contracts>:/contracts:ro ...
  orbitchat-backend-test:m6 pytest -q -W error -p no:cacheprovider --cov=orbitchat --cov-branch
  --cov-report=term --cov-fail-under=90` — passed against real PostgreSQL 17.10, Redis 8.8.0,
  MinIO, and LiveKit 1.13.3: **137 passed, 0 failed** in 75.73 seconds; **94.08%** branch-aware
  coverage (4,736 statements, 187 missed, 890 branches, 132 partial). The final permission
  evaluator has 100% statement and branch coverage and is one of 44 completely covered files.
- Focused M6 unit/API/database command covering configuration, log redaction, metrics, invitation
  limits, retention, foundation middleware, communities, and maintenance — passed: 26 passed,
  0 failed. The final exception-redaction regression run passed 3/3. Final contract run
  `pytest -q -W error -p no:cacheprovider tests/contract` passed 5/5.
- A post-handoff coverage audit found one unexercised true/false branch in
  `users_with_permission`. The added mixed allowed/denied-member scenario passed. Its first focused
  coverage invocation exited before collection because coverage attempted to write into the
  read-only source mount; with `COVERAGE_FILE=/tmp/.coverage`, the test passed but the command
  intentionally exited 1 because that one case alone covered 94.50%, below its standalone
  `--cov-fail-under=100`. The authoritative complete-suite rerun above passed and removed
  `permissions/service.py` from the missing-coverage table entirely.
- `ruff format --check --no-cache .` — passed: 112 files already formatted. `ruff check --no-cache
  .` — passed with 0 errors. `pyright` — passed with 0 errors, 0 warnings, and 0 informational
  findings. `git diff --check` passed.
- Checksum-verified official `actionlint` v1.7.12 ran against
  `.github/workflows/backend.yml` and exited 0. The release asset SHA-256 was checked against the
  digest published by the GitHub release API before execution.
- Deterministic OpenAPI regeneration matched `contracts/openapi.yaml` byte-for-byte at SHA-256
  `86edcaaff2f1d9d13fa0bf551eb2df1868b7764e177d237430d1a5b54eaa5d9d`; OpenAPI/realtime
  validation passed 5/5 and the generated YAML-alias regression guard passed.
- A dedicated empty PostgreSQL database ran `alembic upgrade head; alembic check; alembic
  downgrade base; alembic upgrade head; alembic check` — all five commands exited 0; all three
  revisions upgraded/downgraded and both checks reported no new operations. The database was
  removed afterward.
- `uv export --frozen --no-emit-project --format requirements-txt` followed by `pip-audit --strict
  --disable-pip --requirement <locked export> --format cyclonedx-json` — passed: 101 locked
  components, 0 known vulnerabilities. The generated CycloneDX document reported zero
  vulnerabilities.
- The packaged retention command ran against migrated PostgreSQL and exited 0 with four zero
  deletion counts on a clean database. Restricted runtime smoke passed with a read-only root,
  tmpfs-only `/tmp`, all capabilities dropped, `no-new-privileges`, no host port, and UID/GID
  `10001:10001`; readiness reported database, Redis, storage, scanner, and LiveKit ready, and the
  authenticated metrics endpoint returned bounded labels.

### Client integration instructions and known limitations

- Treat `413 request_too_large` as terminal for that payload and reduce it before retrying. Upload
  binary data through the existing direct MinIO policy rather than an API JSON body. Preserve the
  returned request ID for support without logging request content or authorization credentials.
- Invitation create/preview/join may return `429`; honor `Retry-After` and avoid automatic retry
  bursts. A `503 invite_rate_limiter_unavailable` is transient and deliberately does not reveal
  whether a code exists. No desktop client should call or expose `/metrics`.
- Keep using version-1 WebSocket sequence/ack handling. On `connection.resync_required`, refetch
  friends, servers/channels, DMs/messages, and read state through REST before resuming optimistic
  reconciliation; do not assume replay exists beyond the configured retention floor.
- Metrics are process-local and require external multi-instance aggregation. Both retention CLIs
  require an external scheduler. OpenTelemetry export, a real ClamAV integration pass, and
  end-to-end TURN/microphone/camera/screen media tests remain deployment/integration work, not
  claimed backend verification.
- The backend CI workflow is locally linted and every command class was exercised, but it has not
  run on GitHub because pushing or creating a PR was not authorized. No draft PR exists.
- Integration-owner action remains required to replace bootstrap-owned Compose's unsafe LiveKit
  v1.9.10 pin with the tested v1.13.3 digest, add ClamAV and scheduled cleanup jobs, and configure
  production TLS/public media/storage endpoints. This branch did not edit shared Compose or any
  client-owned file.

Milestone implementation commit: `c1356e3052b97806b9e131cac75ffe2c30194197`.
Authorization coverage follow-up commit: `e45c238b130394fea24d5fc9c6ab4061ab1f2505`.

## 2026-07-13 — Post-integration client contract reconciliation

`integration` commit `30eb91d151766ffcf70f161e75f6d6e8ee55fc55` was merged into
`agent/backend` by merge commit `9ba76190b85ca7067465caa6840ddffc0bf16b38` with Git's `ort`
strategy and no conflicts. The merge added client work, the integration coordination ledger, and
CR-001 through CR-009; it did not change `server/**` or backend-owned contracts. Stable OpenAPI
0.7.0 and realtime version 1 remain authoritative, so naming aliases requested before those
contracts existed were not silently added.

### Backend response to client requests

| Request | Status and canonical client mapping |
| --- | --- |
| CR-001 | **Substantially available.** Use register/login/refresh/logout/logout-all as contracted. Refresh is a rotating HttpOnly cookie; `AuthResponse` contains access-token and session data. Restore by refreshing and then calling `GET /users/me`; enumerate/revoke devices through `GET /auth/sessions` and `DELETE /auth/sessions/{session_id}`. There is no singular `/auth/session`, email account field, or `identifier` login: the MVP identity is `username`, and adding email requires a deliberate model/migration decision. |
| CR-002 | **Substantially available with canonical names.** Use `/users/search`, `/friends/requests`, `accept`, `reject`, `/friends/{user_id}`, and `/blocks/{user_id}`. Current bounded friend/request collections are `{items}` rather than cursor pages. Presence is privacy-filtered realtime state rather than a public profile field. Cancelling a pending outgoing request is not currently contracted; the client should not fabricate it. |
| CR-003 | **Available.** Use `/direct-conversations`, cursor message history, `Idempotency-Key`, `client_nonce`, `reply_to_id`, ordered `attachment_ids`, tombstones, and the canonical message response. Add a reaction with `POST /messages/{id}/reactions` and `{emoji}`; remove it with the documented DELETE path. Read state uses `PUT .../read-state`. |
| CR-004 | **Substantially available.** Server/member/role/channel/override/invite lifecycle is contracted. Preview is `GET /invites/{code}`; role mutation is `/roles/{role_id}`. Permission integers and overrides are stable, while authorization remains server-side. A computed `/servers/{id}/permissions/me` view is not contracted; clients must hide uncertain controls conservatively and treat `403` as authoritative rather than locally claiming permission. |
| CR-005 | **Available since M4.** Use `POST /uploads/prepare`, direct multipart POST using every returned field unchanged, `POST /uploads/{id}/complete`, status/delete, and the authenticated relative `/uploads/{id}/content` path. Ready message attachments include image dimensions and verified voice duration/codec/waveform metadata. There is no separate download-token or thumbnail endpoint; quarantine/scan and safe-download behavior are enforced by the existing flow. |
| CR-006 | **Available since M5.** Send `resource_type`, application `resource_id`, and exact `publish_sources`; receive trusted `server_url`, short-lived `participant_token`, backend-generated room/identity, granted sources, and expiry. Production requires the configured public URL to use TLS. No refresh endpoint is needed: re-authorize by requesting a new scoped token. |
| CR-007 | **Available with canonical protocol.** Connect to `/api/v1/realtime?after=N` with `Authorization: Bearer <access-token>`. Commands are `ack`, `heartbeat`, `presence.update`, `typing.start`, and `typing.stop`; no auth/resume/subscribe frame is used. Fanout is per authenticated user and authorized before enqueue. Sequence-zero control frames are ephemeral; durable events are positive and replayed in order. Close `4408` covers idle/slow consumers and `4409` requires REST resync. |
| CR-008 | **Available for contracted domains, with explicit gaps.** Stable names are the 30 enums in `event-envelope.schema.json`, including `friend.requested`, `read_state.updated`, `channel.deleted`, and `member.left`. Message events include optimistic nonce and attachment reconciliation. There is no `upload.updated`, `permissions.updated`, or separately named `server.removed` event; clients must use upload REST state and refetch/resync after relevant membership/role/channel events rather than synthesize unsupported events. |
| CR-009 | **Available with canonical names.** Send `presence.update`, `typing.start`, or `typing.stop`; receive `presence.changed`, `typing.started`, and `typing.stopped`. Typing targets exactly one channel or direct conversation, are authorization-checked and throttled, and expire automatically. Offline presence is derived from disconnect and cannot be client-forced. |

The client branch's post-M3 checkpoint correctly mapped CR-001–004 and CR-007–009 but still marked
CR-005/006 open. That statement is superseded by backend M4/M5 and should be updated after the
integrator merges this backend head. The earlier integration note about an intermittent asyncpg
teardown leak is also superseded: M4 made `connection.ready` a completed-initialization barrier and
shielded database-session return during AnyIO cancellation.

### Post-merge verification

- `ruff format --check --no-cache .` — passed: 112 files already formatted.
- `ruff check --no-cache .` — passed with 0 errors; `pyright` passed with 0 errors, warnings, or
  informational findings.
- `pytest -q -W error -p no:cacheprovider tests/contract` — passed: 5 passed, 0 failed.
- Full immutable real-service suite with PostgreSQL, Redis, MinIO, and LiveKit:
  `pytest -q -W error -p no:cacheprovider --cov=orbitchat --cov-branch --cov-report=term
  --cov-fail-under=90` — passed: **137 passed, 0 failed** in 72.61 seconds; **94.08%** branch-aware
  coverage (4,736 statements, 187 missed, 890 branches, 132 partial). No asyncpg connection warning
  or teardown error occurred.
- Merged `compose.yaml` parsed successfully with `docker compose -f compose.yaml config --quiet`
  and explicit test-only required secrets. No service was reported working solely from this parse;
  the real-service pytest run used the already verified isolated backend network.

No migration, OpenAPI, or realtime schema change was needed for this reconciliation.

## Coverage Completion Follow-up

### Starting state and authoritative baseline

- Actual starting commit: `fabb1c7444bd3cff52cec628b79ee84a2b8a2faf` on clean
  `agent/backend`; requested baseline `70f9e0e5a39c0d0d71023e20186b74c52554edb1` is an ancestor.
  Newer merge and client-contract reconciliation commits were inspected and preserved.
- Isolated Compose project/network: `orbitchat_backend_coverage` /
  `orbitchat_backend_coverage_test`, with independent PostgreSQL, Redis, MinIO, and LiveKit
  containers and no published ports. Coverage data used the writable
  `COVERAGE_FILE=/tmp/orbitchat-coverage/.coverage` path.
- The committed LiveKit v1.9.10 `--dev` default uses a short secret, which becomes a PyJWT
  `InsecureKeyLengthWarning` error under the authoritative `-W error` command. The first diagnostic
  run therefore exited 1 with 126 passed, 11 failed, and 90.79% coverage. After resetting the
  isolated environment, LiveKit v1.13.3 was started with the repository's long test secret and no
  host ports; this matches the previously documented tested media boundary.
- Corrected authoritative baseline: **137 passed, 0 failed, 0 skipped** in 77.63 seconds;
  **96.05% statement coverage** (4,549/4,736; 187 missing), **83.60% branch coverage**
  (744/890 arcs), and **94.08% combined branch-aware coverage**, with 132 partial branch
  locations and 44 completely covered files. Terminal-missing, JSON, XML, and HTML reports were
  produced from that same run.

### Group 1 — messaging validation, authorization, and defensive consistency

- Added PostgreSQL-backed API assertions for missing channels, direct conversations, and messages;
  read-only versus hidden channel permissions; channel and direct-message deletion authorization;
  malformed but correctly signed cursors; cross-scope read-state rejection; forward, monotonic, and
  null read-state transitions; and persisted message/tombstone state.
- Added deterministic defensive tests proving invalid message scopes fail closed and a reaction
  removal race does not delete or commit after its parent message disappears. Schema validator
  callbacks now have direct assertions for null, normalized, and blank values.
- No production defect, migration, API contract, realtime schema, coverage exclusion, or client
  behavior change was introduced.
- Exact focused commands: `pytest -q -W error -p no:cacheprovider
  tests/unit/test_message_upload_schemas.py tests/unit/test_message_service_defensive.py` — 5 passed;
  `pytest -q -W error -p no:cacheprovider tests/integration/test_messages_api.py` — 5 passed;
  combined targeted message coverage command — 10 passed. All integration commands used the
  isolated real PostgreSQL/Redis environment.
- Aggregate progress run: **141 passed, 0 failed, 0 skipped** in 82.51 seconds;
  statement coverage increased **96.05% -> 96.54%** (23 newly executed statements; 164 remain),
  branch coverage increased **83.60% -> 85.73%** (19 newly executed arcs), combined branch-aware
  coverage increased **94.08% -> 94.83%**, and partial branch locations decreased **132 -> 115**.
  `messages/schemas.py` reached complete statement and branch coverage; the remaining message
  service gaps are the four attachment consistency failures at lines 238, 245, 269, and 285.

### Group 2 — realtime cancellation, Redis failure, presence privacy, and typing cleanup

- Added deterministic WebSocket worker-failure coverage proving peer tasks are cancelled and
  awaited, a cancelled worker is ignored, the originating exception propagates, and connection
  cleanup still runs. Malformed Redis frames are discarded while the following valid event is
  queued. Repeated typing starts cancel the prior timer; stop and timeout paths cover missing
  timers and authorization loss without emitting stale events.
- Added real PostgreSQL outbox assertions for Redis publish failure followed by retry: the failed
  event remains unpublished with `publish_attempts == 1`; the retry publishes it, increments the
  counter to 2, and records `published_at`. The background publisher also has deterministic
  iteration-error logging, idempotent start, and clean close tests.
- Added malformed/missing multi-device presence recovery, invalid ephemeral payload filtering,
  aggregate priority, duplicate typing throttling, and real database recipient checks for hidden,
  friends-only, and everyone presence preferences.
- Replaced the final `if command.op == "typing.stop"` dispatch with unconditional stop dispatch
  after the four earlier validated `Literal` alternatives return. This removes a structurally
  impossible false branch while preserving behavior for every schema-valid command; no coverage
  exclusion was added.
- Exact focused commands: three realtime/presence/publisher unit files — 14 passed; two new
  PostgreSQL/Redis integration cases — 2 passed; complete `tests/integration/test_realtime.py` —
  8 passed; combined targeted branch run — **22 passed, 556 statements and 122 branches at 100%**.
- Aggregate progress run: **152 passed, 0 failed, 0 skipped** in 80.51 seconds;
  statement coverage increased **96.54% -> 97.04%** (24 previously missing statements executed;
  140 remain), branch coverage increased **85.73% -> 87.61%** (15 outcomes executed and two
  impossible dispatch arcs removed), combined branch-aware coverage increased
  **94.83% -> 95.55%**, and partial branch locations decreased **115 -> 98**. Realtime, presence,
  typing, and publisher modules now have complete statement and branch coverage.

### Group 3 — upload concurrency, attachment rollback, and object failure handling

- Added real PostgreSQL/MinIO assertions for idempotent completion and deletion, rejected-state
  conflicts, private unattached objects, attachment reuse, in-use deletion, unavailable and
  corrupt attachment metadata, voice metadata consistency, and transaction rollback (no message
  row survives either corrupt attachment failure).
- Added deterministic completion races where the scanner boundary commits `READY` or `REJECTED`
  from a second transaction. The first unchanged regression run failed because the request reused
  a stale `QUARANTINED` identity-mapped object and overwrote `scan_result`. The minimal production
  fix adds `populate_existing=True` to the locked ownership re-read. The same regression then
  passed for both competing states and proved their state/result were preserved.
- Added cleanup retry assertions: expiry is committed when physical deletion fails, `deleted_at`
  remains null, the cleanup count is zero, and a later real-storage retry records deletion. Unit
  fault tests distinguish missing-object, access-denied, transport, stat, get, short-stream, and
  bounded-overflow behavior and assert state, commit counts, and response release.
- Filename/parser tests now cover Windows device names, every defensive JPEG exit, unsupported
  image metadata, and Ogg sentinel granules. No migration, API/realtime contract change, coverage
  exclusion, or client change was required.
- Exact focused commands: upload validation/service fault unit files — 11 passed; three new
  PostgreSQL/MinIO integration cases — 3 passed; complete `tests/integration/test_uploads_api.py`
  — 9 passed; combined upload/message target run — 30 passed. Targeted upload API/service,
  validation, message attachment, and message schema coverage has no missing statement or branch.
- Aggregate progress run: **160 passed, 0 failed, 0 skipped** in 91.71 seconds;
  statement coverage increased **97.04% -> 97.76%** (34 previously missing statements executed;
  106 remain), branch coverage increased **87.61% -> 90.54%** (26 outcomes executed), combined
  branch-aware coverage increased **95.55% -> 96.62%**, partial branch locations decreased
  **98 -> 74**, and 53 files are now completely covered.

### Group 4 — media recipient isolation and room-name validation

- Added assertions that an unbound voice room has no recipients and that a valid voice-room event
  without an acting participant identity is delivered only to users with channel visibility. The
  complete LiveKit/media integration file remained green at 8 passed.
- Removed the redundant `parsed.hex != value` check from `_uuid_hex`: after exact lowercase
  32-character validation and successful `UUID(hex=value)` parsing, Python's UUID contract
  guarantees the same lowercase hex. The branch was structurally impossible and its removal is
  behavior-preserving; no coverage exclusion was added.
- Focused media unit file — 8 passed; complete media API integration file — 8 passed. Aggregate
  progress run: **161 passed, 0 failed, 0 skipped** in 88.26 seconds; statement coverage increased
  **97.76% -> 97.80%** (104 missing remain), branch coverage increased **90.54% -> 90.86%**,
  combined branch-aware coverage increased **96.62% -> 96.71%**, partial branch locations
  decreased **74 -> 71**, and 55 files are completely covered. Media service and room parsing now
  have complete statement and branch coverage.

### Group 5 — relationship conflicts, profile absence, and search defenses

- Added real database assertions for already-friends requests, repeated friendship removal,
  successful direct-conversation retrieval, blocked conversation creation, and accepting a request
  after an independently persisted block. The last case remains pending, creates no friendship,
  and returns `relationship_blocked`.
- Added deterministic commit-conflict tests proving friend-request creation and acceptance both
  roll back and translate uniqueness races into their stable `friend_request_pending` and
  `already_friends` identifiers. A missing joined user/profile summary returns only
  `user_not_found`.
- Added profile update coverage for explicit nullable preference input, missing-profile read/update
  failure with no recreated state, normalized-too-short search, malformed correctly signed cursor,
  and text normalization callbacks. No production, migration, API/realtime contract, exclusion, or
  client change was required.
- Exact focused commands: relationship/user fault unit files — 4 passed; three new PostgreSQL API
  cases — 3 passed; complete relationship and user API files — 10 passed; combined targeted branch
  run — **14 passed, 319 statements and 60 branches at 100%**.
- Aggregate progress run: **168 passed, 0 failed, 0 skipped** in 86.94 seconds;
  statement coverage increased **97.80% -> 98.18%** (18 newly executed statements; 86 remain),
  branch coverage increased **90.86% -> 92.10%** (11 newly executed outcomes), combined
  branch-aware coverage increased **96.71% -> 97.22%**, partial branch locations decreased
  **71 -> 60**, and 58 files are completely covered. Relationship and user modules now have
  complete statement and branch coverage.

### Group 6 — community mutation, hierarchy, and rollback boundaries

- Added real PostgreSQL API assertions for server nullable updates; missing resources; invite
  listing, revocation, invalid channels, blocked preview/join behavior, and absent managed-role
  rollback; channel category, reorder, nullable-field, override, and deletion paths; and role
  rename, movement, managed-role, ownership, assignment, and deletion rules.
- Added a four-user hierarchy matrix proving a non-owner may manage a lower-ranked member but may
  not assign, edit, or remove a higher-ranked peer; owner protection remains effective; nickname,
  ban, reactivation, self-state, missing-member, and membership-removal results are asserted from
  both API responses and persisted state. Joining a server whose everyone role disappeared returns
  `permission_configuration_invalid`, persists no member, and does not consume the invite.
- Added deterministic service fault tests for empty/multiple highest-role evaluation, missing
  joined user data, a missing invite server, and a server deleted between authorization and
  mutation. Removed the redundant channel self-category check: `_validate_category` already rejects
  every category channel with a parent, while a non-category channel cannot resolve as its own
  category. The removed condition and failure arm were therefore structurally impossible; no
  coverage exclusion was added.
- Exact focused commands: four community service unit fault tests — 4 passed; three new community
  integration cases — 3 passed; complete community API file — 8 passed; combined community branch
  run — **19 passed, 711 statements and 162 branches at 100%**. All integration behavior used real
  isolated PostgreSQL and Redis services.
- Aggregate progress run: **175 passed, 0 failed, 0 skipped** in 93.42 seconds; statement coverage
  increased **98.18% -> 99.47%** (59 net newly covered statements, 25 remain), branch coverage
  increased **92.10% -> 98.08%** (52 newly covered outcomes and two structurally impossible arcs
  removed), combined branch-aware coverage increased **97.22% -> 99.25%**, partial branch
  locations decreased **60 -> 17**, and 63 files are now completely covered. All community
  modules now have complete statement and branch coverage.

### Group 7 — foundation failure handling and retention no-op paths

- Added deterministic adapter assertions that a false Redis ping and absent MinIO bucket fail
  readiness, and that a subscription without a readiness signal ignores empty polls yet always
  unsubscribes and closes. Degraded readiness now proves migration mismatch and Redis failure are
  classified independently, return HTTP 503, expose only exception classes, and leave healthy
  components ready.
- Added safe generic-500/log-correlation assertions, malformed `Content-Length` handling that still
  reads and bounds the actual body, explicit CORS preflight behavior without credential support,
  JSON logging configuration, UUIDv7 entropy rollover and timestamp extraction, validly signed but
  empty/non-string cursor rejection, short production-secret rejection, and the absent Alembic
  version-table result.
- Exercised the packaged retention `_run` path with a configured session and verified database
  closure, then ran the real PostgreSQL cleanup a second time to prove all four zero-selection
  branches commit no deletions and preserve pending/active/fresh state. No production change,
  migration, contract change, coverage exclusion, or client change was needed.
- A focused probe identified that `Dockerfile.test` installs the package non-editably; mounting
  `src/` alone does not update installed production code. The test image was rebuilt from commit
  `a9983cd` before coverage verification. All subsequent runs used that rebuilt locked image and
  mounted only current tests/contracts/artifacts, preventing mixed image/source measurements.
- Exact focused commands: foundation/config/ID/logging/pagination/maintenance unit and health files
  — **31 passed**; real PostgreSQL maintenance file — **1 passed**; combined foundation target with
  the complete foundation and maintenance integration files — **39 passed**. Targeted branch data
  confirms all 25 prior statements and all 17 prior arcs executed with behavior assertions.
- Aggregate progress run: **188 passed, 0 failed, 0 skipped** in 89.33 seconds; statement coverage
  increased **99.47% -> 100.00%** (4,730/4,730; 0 missing), branch coverage increased
  **98.08% -> 100.00%** (884/884; 0 missing), combined branch-aware coverage increased
  **99.25% -> 100.00%**, partial branch locations decreased **17 -> 0**, and all 76 measured
  production files reached complete statement and branch coverage.

### Final coverage handoff

- Starting commit: `fabb1c7444bd3cff52cec628b79ee84a2b8a2faf`; the requested
  `70f9e0e5a39c0d0d71023e20186b74c52554edb1` baseline remained in history. No subagent was used.
  No project skill was installed, and no MCP server was needed for this coverage-only follow-up.
- Original authoritative result: **137 passed, 0 failed, 0 skipped**; 4,736 statements, 187
  missing, 890 branches, 146 missing branch outcomes, 132 partial branch locations, 44 completely
  covered files; 96.05% statement, 83.60% branch, and 94.08% combined branch-aware coverage.
- Final authoritative result: **188 passed, 0 failed, 0 skipped**; 4,730 statements, 0 missing,
  884 branches, 0 missing branch outcomes, 0 partial branch locations, all 76 measured production
  files completely covered; statement, branch, and combined branch-aware coverage are each
  **100.00%**. No skip, xfail, threshold reduction, omit rule, or coverage exclusion was added.
- Every reachable gap was classified A-F and exercised at the appropriate unit or real-service
  level. Three structurally impossible conditions were classified I and removed with invariant
  evidence: schema-valid realtime commands exhaust the `Literal` alternatives; a successfully
  parsed, lowercase 32-character UUID necessarily round-trips to the same hex; and a channel that
  can resolve as its own category is already rejected by the category-nesting validator. No G, H,
  or J gap remains, and no unreachable line is hidden from coverage.
- The 51 added tests cover messaging failure/rollback/idempotency, realtime cancellation/replay/
  slow-consumer and Redis publication failure, upload object/scanner/cleanup/concurrency behavior,
  media recipient and room isolation, friend conflict rollback, community hierarchy/invite/channel/
  role mutations, foundation dependency failures, cursor/ID/logging/CORS defenses, and retention
  no-op behavior. Assertions cover response identifiers, authorization, database/Redis/object state,
  realtime events, transaction rollback, cleanup, and safe error/log behavior.
- One real production defect was found and fixed: after a scanner-side transaction changed an
  upload to `READY` or `REJECTED`, the completing transaction could reuse a stale SQLAlchemy
  identity-map object and overwrite the concurrent state. The locked ownership re-read now uses
  `populate_existing=True`; the regression proves both competing final states and scan results are
  preserved. No migration or API/realtime contract change was required.

Quality gates executed against the locked image:

- `uv run ruff format --check --no-cache .` — 120 files already formatted.
- `uv run ruff check --no-cache .` — passed with zero findings.
- `uv run pyright` — 0 errors, 0 warnings, 0 informational findings.
- OpenAPI regeneration plus `git diff --no-index --exit-code contracts/openapi.yaml
  server/artifacts/openapi.generated.yaml` — identical; `pytest -q -W error -p no:cacheprovider
  tests/contract` — 5 passed.
- Locked `pip-audit --strict --disable-pip` CycloneDX run — no known vulnerabilities.
- Fresh temporary PostgreSQL database: `alembic upgrade head`, `alembic check`, `alembic downgrade
  base`, second `alembic upgrade head`, and second `alembic check` all exited 0; revisions 0001,
  0002, and 0003 upgraded and downgraded successfully, and the temporary database was dropped.

The two final commands used the immutable image built from the committed head, the isolated
`orbitchat_backend_coverage_test` network, real PostgreSQL/Redis/MinIO/LiveKit, the test-only
configuration recorded above, and writable `COVERAGE_FILE=/tmp/orbitchat-coverage/.coverage`:

```text
uv run --no-sync pytest -q -W error -p no:cacheprovider
  --junitxml=artifacts/final-run{1,2}-junit.xml
  --cov=orbitchat --cov-branch
  --cov-report=term-missing:skip-covered
  --cov-report=json:artifacts/coverage/final-run{1,2}.json
  --cov-report=xml:artifacts/coverage/final-run{1,2}.xml
  --cov-report=html:artifacts/coverage/final-run{1,2}-html
  --cov-fail-under=90
```

- Run 1 followed an empty-volume service recreation, empty-bucket assertion/creation, and Alembic
  upgrade from no revision: **188 passed, 0 failed, 0 skipped** in 95.44 seconds, 100.00% statement
  and branch coverage.
- Run 2 reused the unchanged service volumes to expose leakage: **188 passed, 0 failed, 0 skipped**
  in 91.16 seconds, again 100.00% statement and branch coverage. It did not depend on run 1's
  database, Redis, MinIO object, or LiveKit state.
- The disposable project was removed after verification: 0 matching containers, 0 matching
  networks, and 0 project-labelled volumes remain. Development resources and data were not
  targeted. Generated coverage/JUnit/SBOM artifacts were inspected and then removed rather than
  committed.

Coverage follow-up commits, oldest first:

1. `da50338` — `test(chat): cover message failure branches`
2. `e2b5a5d` — `test(realtime): cover failure and cleanup paths`
3. `9519442` — `fix(storage): preserve concurrent completion state`
4. `99bdce8` — `test(media): cover recipient isolation branches`
5. `01211df` — `test(friends): cover conflict and rollback paths`
6. `a9983cd` — `test(communities): cover hierarchy and rollback paths`
7. `a546617` — `test(core): cover foundation failure branches`

Client impact: none. OpenAPI 0.7.0 and realtime protocol v1 are unchanged, so the client should
continue using the canonical endpoints, error identifiers, idempotency keys, event sequence/ack,
resync, upload, and scoped media-token flows already documented above. Known deployment limitations
are unchanged: the bootstrap-owned Compose LiveKit v1.9.10 `--dev` short secret is incompatible with
the authoritative `-W error` media test; production still requires the documented v1.13.3-compatible
long secret, TLS/public networking/TURN, ClamAV scheduling, and external cleanup/metrics aggregation.

## 2026-07-13 — container base security stabilization

- Production and test Dockerfiles now use digest-pinned Python 3.12.13 on Alpine 3.23 and preserve
  UID/GID 10001 non-root execution. Application dependencies all resolved as musllinux wheels; no
  compiler or additional runtime package was introduced.
- A fresh Docker Scout 1.22.0 scan of the production image changed from 1 critical/2 high Debian
  Perl findings to 0 critical/2 high Alpine SQLite findings. CVE-2026-11822 and CVE-2026-11824 are
  in `sqlite` 3.51.2-r0, Scout layer `8: sha256:74feb77ce9a8…`, and both report no fixed version.
  OrbitChat uses PostgreSQL, but the findings remain unwaived release blockers.
- Against an isolated real PostgreSQL/Redis/MinIO/LiveKit network, `ruff format --check .`,
  `ruff check .`, Pyright, empty-database Alembic upgrade, and the complete coverage command passed:
  **189 passed, 0 failed, 0 skipped** in 99.07 seconds with 100.00% statements and branches. The
  disposable containers, network, and volumes were removed.
- No API, OpenAPI, realtime, configuration, storage, Redis, or client contract changed.

## 2026-07-14 — post-audit documentation reconciliation

The M5 note that shared Compose "still pins `livekit/livekit-server:v1.9.10`" and the later remark
about the v1.9.10 `--dev` short-secret incompatibility are historical and resolved: bootstrap-owned
`compose.yaml` now pins the tested `livekit/livekit-server:v1.13.3` digest
`sha256:483b8b7b5b0654f91f1e8bdc7b46fcd37fd9911612ecf627f97e3185a89825bd`, has a real HTTP
healthcheck, and requires `LIVEKIT_API_SECRET` from the environment instead of a default short
secret. Client contract-request coordination remains empty of pending requests; CR-001–CR-009 are
answered by OpenAPI 0.7.0 and realtime v1. Remaining production deployment requirements (TLS/public
networking/TURN, ClamAV scheduling, external cleanup/metrics aggregation) are unchanged.

## 2026-09-09 — Issues #37–#41

The dedicated `feat/issues-37-41` task branch extends the existing message and
media paths. Owner worktrees are unchanged. See [the task evidence report](issues-37-41.md)
for commands, acceptance status, platform coverage and remaining limitations.

## 2026-09-28 — Issues #68–#71

Server moderation (kick, ban, timeout, moderator message deletion) extends the permission
evaluator, membership and message paths; see [the task evidence report](issues-68-71.md) and CR-013.

## 2026-09-28 — Issues #72–#75

Channel slowmode (#72) is a database-clock, channel-row-serialized send limit with
`MANAGE_MESSAGES` bypass and 429 retry metadata. Audit listing (#73) requires
`VIEW_AUDIT_LOG` and filters server-scoped entries with signed cursors and
allowlisted metadata. Active ban listing/unban (#74) requires `BAN_MEMBERS` and
preserves role-hierarchy checks at both ban and unban time; validated reasons
(#75) stay in protected audit/moderation records. Migrations 0008–0011 advance
the readiness head; OpenAPI and generated client types are synchronized. See
[task evidence](issues-72-75.md) and CR-014 for contract and verification details.
PR #89 review closed a legacy member `PATCH` bypass: unban there also checks
the ban-time hierarchy, and attempts to reactivate a banned or still-active-ban
account return 409 until it is unbanned and rejoins through a valid invitation.

## 2026-09-28 — Message search and pins (#47, #76)

`GET /messages/search` now supports attachment-only filtering and bounded attachment filename/kind
summaries while retaining visible-scope checks and signed filter-bound cursors. Persistent message
pins are stored by migration `20260928_0012`; channel mutations recheck `MANAGE_MESSAGES`, direct
conversation mutations require participant access, and list cursors are scope-bound. Tombstoned
pin results redact message content and author details. Pin/unpin transitions commit transactional
`message.pin_updated` outbox events, and search/pin author projection hides identity for either
direction of a user block. OpenAPI and generated client bindings are synchronized. See the
[issues #42/#47/#76/#77 acceptance evidence](../../client/docs/verification/issues-42-47-76-77.md)
for exact local tests and platform limitations.


## 2026-10-09 - Native test suite audit

Current integration base 1c256583f3c42f19f41f18e06b89e10ae3aae307 was audited in an isolated chore/native-test-suite-audit branch. See [complete inventory, performance and structured evidence](../../docs/verification/test-suite-audit.md). Retired metadata/docs were removed after caller inspection; historical evidence remains. Full backend pytest retains every unit/integration/contract case. The redundant standalone contract invocation was removed; OpenAPI export/diff remains. Static network tests now run with the locked test image. Per-test PostgreSQL truncation and Redis cleanup are unchanged. Cancelled fixture gates and pin geometry/history oracles have regressions. The canonical schema is unchanged; stale generated OpenAPI client types were refreshed. Backend coverage remains 97.76614756% with the 90% gate. CI/production/hardware/signing acceptance is not inferred from local tests.

## 2026-10-11 — optional native decoder capability declaration

The user authorized a documented backend extension needed for native codec
negotiation. `/media/token` accepts optional `video_receive_codecs` and signs the
bounded declaration into participant attributes. Existing requests and media
permissions are preserved; `canPublishData` remains false. No migrations or
production data changes. The exported OpenAPI is updated and the isolated scoped
token integration asserts unchanged grants. See the [contract rationale](client-contract-requests.md)
and [test evidence](../verification/native-codecs-p1-2026-10-11.md).

## 2026-10-12 — issue 167: direct-call room lifecycle

Accepted direct calls now use invitation-scoped opaque media room names. The
webhook closes only the matching accepted call, under the same conversation lock
as signaling, and emits the existing structured terminal call envelope. Replayed
old-room events cannot close a newer call. Legacy room grants remain supported
with an acceptance-time guard. No migration or permission relaxation. Targeted
Docker tests cover finish/restart/stale webhook and least-privilege voice grants.
[Structured evidence](../../screenshare/docs/ISSUE_167.md).


## 2026-10-12 — public profile appearance

Added authorized public profile endpoint, two nullable appearance columns and guarded banner assignment/download/deletion. Existing minimal user routes remain compatible. See [evidence](../verification/public-profile-sharing.md).


## 2026-10-13 — DDNS/media/Android/profile persistence candidate

Prepared on `fix/ddns-media-android-profiles` from `integration`; see [candidate behavior and Test Evidence](../verification/ddns-media-android-profiles-2026-10-13.md). Public LiveKit production configuration rejects fixed-IP signaling endpoints. Client changes retain own profile images in the account data directory, improve chat image previews, and continue Android calls after microphone consent with low-latency WebRTC audio. No HTTP/realtime schema, authorization, storage data or migration changes. Executor startup failed; compilation, local tests, physical acceptance and production deployment are **NOT RUN**. Merge/release remains pending verification.


### Follow-up: explicit merge without GitHub CI

User authorized merge to `integration` and requested no GitHub CI. Follow-up fixes cover native Android original-image decoding, actual microphone input selection, mute before initial publication, and ordered/cancelled avatar changes with stale-download rejection. Internal own-profile events now include image-intent revisions; no HTTP/realtime contract or migration changes. All intended local checks remain **NOT RUN** because the managed executor failed before exposing a shell. See the same verification report. Subsequent commits and the merge use `[skip ci]`; no runtime success or release acceptance is claimed.

## 2026-10-13 — backend optimization, reliability and resource remediation

Current integration base `5d4f510` verified before changes. Operation-local batched
permissions preserve private channels, overrides, bans and timeouts. Channel sends
share a settings/deletion lock; slowmode serializes only a channel/author pair.
Single and bulk outbox allocation use the same atomic DB counter semantics;
Redis pipeline publication retains durable replay, bounded retry and fair recipients.
Active WebSockets revalidate device/account state every two seconds, with owned
cancellation-safe checks. Presence renews device TTL without identical status fanout
on every heartbeat, while refreshing wire expires_at before expiry.

Uploads retain unrestricted ordinary attachment size semantics. Resource budgets
cover spool concurrency, aggregate reservations and free space. Optional single HTTP
Range adds 206/416 without changing response object shapes or realtime v1; full 200
transfers remain. A bounded orphan sweep defaults to dry-run and retains current
quarantine/reference keys. Production **examples** now have writable UID10001 spool,
explicit scanner policy and bucket-scoped MinIO identity. No production changes.

Linux/Docker final suite: **373 PASS, 0 FAIL**, **97.12%** combined coverage against
90% gate; Ruff/format/Pyright PASS. UID10001/read-only uploads: 9 PASS; service-identity
transfer/denial checks: 8 PASS. Native Windows/Android/physical client acceptance,
running ClamAV attestation and hosted CI NOT RUN. Known failed attempts, review fixes,
exact commands, measurements and limits: [structured evidence](../verification/backend-remediation-2026-10-13.md).

## 2026-10-15 — audit remediation: realtime authorization and replay

OC-01/03/08 preserve realtime v1. Denied durable resource events become existing
`connection.heartbeat` envelopes with the original sequence and empty data; current
access is checked after the send lock and before transport I/O. Loss of channel
visibility emits the existing `channel.deleted` with IDs only. Replay validates
all rows against a single-snapshot high-water; retention deletes contiguous
published prefixes. No migration or new client event type. Evidence and rollout
limits: [realtime remediation](../audits/backend-remediation-realtime.md).

## RAM playback and large transfers (implementation for review)

Branch `feat/ram-video-streaming`, based on integration `f783730`.
New authenticated `/uploads/{id}/playback`, `/playback/content` and
`/playback/transcode` contracts provide RAM-only original-range/virtual-faststart
playback plus a bounded compatible fragmented-MP4 fallback. Backend images now
include FFmpeg/FFprobe. Original object bytes, original SHA-256 and explicit
Download semantics are preserved. Deploy the backend capability together with
clients consuming it; no production deployment has been performed. Validation
and limitations: `docs/verification/ram-playback-test-evidence.json`.
