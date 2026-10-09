# Client contract requests

## 2026-10-04 — Rust native WebM detection follow-up

The unchanged upload validator rejects a valid GStreamer 1.28.7 VP8/WebM file at
`uploads/{id}/complete` with `422 content_type_mismatch`. The same bytes decode
through native playbin, while `validation.py::_detect_content_type` delegates
identification to `filetype.guess`. The client has not weakened MIME/checksum or
scanner checks. Native end-to-end video acceptance uses VP9/MP4 with explicit I420
and vp9parse. Backend owner: investigate the detector with a generated WebM corpus
and preserve strict byte/type validation. No backend change or production test was
made in this branch. Other API/cookie/realtime/media contracts were reused as-is.

Backend responses belong in `docs/coordination/backend.md`. Historical checkpoints below reference the mock-first phase; since the final client/server synchronization the client defaults to real adapters (see the post-audit reconciliation note). Mock behavior is never a claim of backend support.

## Client implementation checkpoint — 2026-07-13

- M1–M4 user flows now run against typed deterministic adapters, including latency, failures, permission denial, duplicate realtime delivery, reconnect, upload retry, and media/source fakes.
- At this checkpoint no response or contract-ready implementation was recorded in `docs/coordination/backend.md`; the post-merge checkpoint below supersedes that historical status.
- The real HTTP upload/auth/domain adapters are intentionally not fabricated. The production LiveKit adapter builds and its state/track boundary is unit-tested, but real room join remains blocked by CR-006.
- Renderer CSP/connect allowlists require the backend API, WebSocket, upload, and LiveKit origins to be declared at build/deployment time. Contract responses that introduce arbitrary third-party origins must specify their trust and expiry model.

## Integration merge checkpoint — 2026-07-13

`integration` commit `30eb91d151766ffcf70f161e75f6d6e8ee55fc55` was merged into `agent/client` by merge commit `e029364b7f9d149a223c4746148a7ecff210aaf5` without conflicts. OpenAPI `0.4.0`, the version-1 realtime schemas, and backend M1–M3 coordination now provide these responses:

| Request | Current status after merge                                                                                                                                                                                                                                                                 |
| ------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| CR-001  | Substantially available. Register/login/refresh/logout/logout-all, session list/revocation, and current-user routes exist. Refresh uses the documented HttpOnly rotating cookie; the client must map the actual session-list/current-user restoration flow.                                |
| CR-002  | Substantially available. Profiles/search, friends, requests, and blocks exist with contract naming differences such as `reject`; presence is supplied through realtime rather than the profile schema requested here.                                                                      |
| CR-003  | Available for text messages. Direct/channel history, optimistic idempotent send, replies, edit/delete, reactions, and read state are contracted. Attachments remain blocked by CR-005.                                                                                                     |
| CR-004  | Substantially available. Servers, members, roles, channels, permission overrides, invites, preview, and join are contracted. The client must map authoritative permission integers rather than infer capabilities.                                                                         |
| CR-005  | Open. Upload initialization/completion, attachment authorization, scanning states, and safe download tokens are not in OpenAPI `0.4.0`.                                                                                                                                                    |
| CR-006  | Open. Scoped LiveKit token issuance is not in OpenAPI `0.4.0`.                                                                                                                                                                                                                             |
| CR-007  | Available with protocol mapping. Connect at `/api/v1/realtime?after=N` with bearer authorization; use `ack`/`heartbeat`; sequence `0` is ephemeral; close `4408` and `4409` have documented handling. The requested auth/resume/subscribe frames are not used by the implemented protocol. |
| CR-008  | Available for M1–M3 domains. Relationship, conversation, message, reaction, read-state, server/member/channel/role events are enumerated. Upload events await CR-005; call events are reserved but not claimed emitted until backend media work.                                           |
| CR-009  | Available with canonical names `presence.update`, `presence.changed`, `typing.start`, `typing.stop`, `typing.started`, and `typing.stopped`, including server-advertised expiry/heartbeat behavior.                                                                                        |

The client still defaults to deterministic adapters. “Available” above means a contract and backend implementation now exist; it is not a claim that a real client adapter or cross-service E2E has passed. `docs/coordination/integration.md` still marks the M3 synchronization checkpoint unstable because of an intermittent backend asyncpg connection-lifecycle teardown error, so real-adapter acceptance must include a clean integration rerun.

## Post-audit reconciliation — 2026-07-14

The two checkpoints above are historical. After the final client/server synchronization recorded in
`docs/coordination/integration.md`, all of CR-001 through CR-009 are answered by canonical OpenAPI
0.7.0 and realtime protocol v1, including CR-005 uploads and CR-006 scoped media tokens. The client
default service mode is `real` (`client/src/renderer/services/service-mode.ts`); mock services are
test/dev opt-in only and are rejected in production builds. The realtime adapter now uses the
contracted transport: token subprotocol handshake, `?after=N` cursor, and schema-validated
`{op: "ack" | "heartbeat" | "typing.start" | "typing.stop"}` commands. No contract request is
currently pending.

## CR-001 — authentication and session lifecycle

- **Use case:** register, log in, restore/refresh an Electron session, log out one session or all sessions, and handle revocation without exposing persistent refresh material to the renderer.
- **Requested endpoints:** `POST /api/v1/auth/register`, `POST /api/v1/auth/login`, `POST /api/v1/auth/refresh`, `POST /api/v1/auth/logout`, `POST /api/v1/auth/logout-all`, `GET /api/v1/auth/session`.
- **Expected request:** registration `{email, username, display_name, password}`; login `{identifier, password}`; refresh/logout through a secure HttpOnly cookie or an opaque Electron session handle (preferred), never a plaintext renderer refresh token; mutating retries accept `Idempotency-Key`.
- **Expected response:** `{user, access_token, token_type:"Bearer", expires_in, session:{id, expires_at}}`; refresh rotates the session and access token; logout returns `204`; session returns `{authenticated, user?}`.
- **Error behavior:** stable codes `invalid_credentials`, `identifier_taken`, `validation_failed`, `session_expired`, `session_revoked`, `rate_limited`; login errors do not disclose account existence; include `request_id` and retry metadata where applicable.
- **Urgency:** Critical.
- **Client milestone blocked:** M1 real adapter and persistent-session E2E.
- **Backwards compatibility:** add endpoints/schemas; retain the existing `AuthResponse` fields while adding user/session fields.

## CR-002 — profiles, search, friends, requests, and blocks

- **Use case:** show/edit profiles, search users, send/accept/decline/cancel friend requests, list incoming/outgoing requests, remove friends, block/unblock users, and render presence safely.
- **Requested endpoints:** `GET/PATCH /api/v1/users/me`, `GET /api/v1/users/{id}`, `GET /api/v1/users?query=&cursor=`, `GET /api/v1/friends`, `GET /api/v1/friend-requests?direction=`, `POST /api/v1/friend-requests`, `POST /api/v1/friend-requests/{id}/accept`, `POST /api/v1/friend-requests/{id}/decline`, `DELETE /api/v1/friend-requests/{id}`, `DELETE /api/v1/friends/{user_id}`, `GET/POST/DELETE /api/v1/blocks`.
- **Expected request:** cursor/limit list parameters; profile patch fields are independently optional; relationship mutations carry target/request IDs and `Idempotency-Key`.
- **Expected response:** cursor pages `{items,next_cursor}`; canonical `UserProfile` includes `id,username,display_name,avatar_url?,bio?,status,presence,last_seen_at?`; relationship objects include stable ID/state/timestamps and embedded safe profile summary.
- **Error behavior:** `not_found`, `already_friends`, `request_exists`, `self_target`, `blocked`, `forbidden`, `rate_limited`, `validation_failed`; idempotent repeated accept/cancel behavior must be documented.
- **Urgency:** Critical.
- **Client milestone blocked:** M1 real relationships adapter.
- **Backwards compatibility:** additive endpoint/schema request; presence fields should remain optional for privacy-policy evolution.

## CR-003 — direct conversations and messages

- **Use case:** list/open DMs, cursor-load history, send optimistically without duplication, reply, edit/delete, react, and mark/read unread state.
- **Requested endpoints:** `GET/POST /api/v1/conversations`, `GET /api/v1/conversations/{id}`, `GET/POST /api/v1/conversations/{id}/messages`, `PATCH/DELETE /api/v1/messages/{id}`, `PUT/DELETE /api/v1/messages/{id}/reactions/{emoji}`, `POST /api/v1/conversations/{id}/read`.
- **Expected request:** cursor/before/limit history; send `{content,reply_to_id?,attachment_ids?,client_nonce}` plus matching `Idempotency-Key`; edit `{content}`; read `{last_read_message_id}`.
- **Expected response:** `{items,next_cursor}` and canonical messages with `id,conversation_id|channel_id,author,content,created_at,edited_at?,deleted_at?,reply_to?,reactions,attachments,client_nonce?`; send reconciliation returns the client nonce.
- **Error behavior:** `not_found`, `forbidden`, `content_too_large`, `invalid_reply`, `attachment_unavailable`, `conflict`, `rate_limited`; repeat nonce/idempotency calls return the original canonical message.
- **Urgency:** Critical.
- **Client milestone blocked:** M2 real messaging adapter and optimistic reconciliation E2E.
- **Backwards compatibility:** client requires additive fields and stable IDs; deleted content should be tombstoned rather than silently removed from reply chains.

## CR-004 — servers, invitations, channels, roles, permissions, and members

- **Use case:** create/list servers, join by invitation, navigate text/voice channels, show members, and reflect authoritative permissions in controls.
- **Requested endpoints:** `GET/POST /api/v1/servers`, `GET/PATCH/DELETE /api/v1/servers/{id}`, `GET/POST /api/v1/servers/{id}/channels`, `PATCH/DELETE /api/v1/channels/{id}`, `GET /api/v1/servers/{id}/members`, `GET/POST/PATCH/DELETE /api/v1/servers/{id}/roles`, `POST /api/v1/servers/{id}/invites`, `POST /api/v1/invites/{code}/join`, `GET /api/v1/invites/{code}/preview`, `GET /api/v1/servers/{id}/permissions/me`.
- **Expected request:** server `{name,icon_upload_id?}`; channel `{name,type,parent_id?}`; invite `{expires_in?,max_uses?}`; cursor list parameters and idempotency headers on creates/joins.
- **Expected response:** canonical server/channel/member/role objects, invitation preview without membership leakage, and explicit permission booleans or stable permission bitset/version used consistently by HTTP and realtime.
- **Error behavior:** `invite_invalid`, `invite_expired`, `invite_exhausted`, `already_member`, `forbidden`, `name_conflict`, `capacity_reached`, `rate_limited`; no existence leak to unauthorized callers.
- **Urgency:** Critical.
- **Client milestone blocked:** M2 real server/channel adapter and permission UI.
- **Backwards compatibility:** permission identifiers must be stable; additive permissions default to denied for older clients.

## CR-005 — uploads and safe downloads

- **Use case:** validate/upload attachments and voice messages with progress/cancel/retry, create thumbnails, and save downloads without automatic execution.
- **Requested endpoints:** `POST /api/v1/uploads`, `POST /api/v1/uploads/{id}/complete` (if multipart/direct storage), `GET /api/v1/uploads/{id}`, `DELETE /api/v1/uploads/{id}`, `POST /api/v1/attachments/{id}/download-token`.
- **Expected request:** initialization `{filename,size,content_type,purpose,sha256?}` and idempotency key; response may provide bounded multipart or presigned upload instructions; completion carries storage checksums/parts.
- **Expected response:** upload state `{id,status,accepted_content_type,size,expires_at,parts?}`; completed attachment includes sanitized filename, download authorization, thumbnail/waveform/duration metadata where available.
- **Error behavior:** `file_too_large`, `content_type_denied`, `quota_exceeded`, `scan_pending`, `malware_detected`, `upload_expired`, `checksum_mismatch`; quarantined objects cannot be downloaded or attached.
- **Urgency:** High.
- **Client milestone blocked:** M3 real upload/download adapter.
- **Backwards compatibility:** upload purpose and processing fields should be extensible enums; clients must tolerate additive processing states.

## CR-006 — media authorization

- **Use case:** authorize a user for a voice/video channel and obtain a short-lived, scoped LiveKit token without any server secret reaching the client.
- **Requested endpoints:** `POST /api/v1/media/token`, optionally `POST /api/v1/media/token/refresh`.
- **Expected request:** `{channel_id,participant_metadata?,capabilities:{microphone,camera,screen_share}}`; authorization derives identity/role server-side.
- **Expected response:** `{url,token,room,participant_identity,expires_at,grants}` with short lifetime and grants no broader than the requested channel; `url` must be an explicit trusted `wss:`/`https:` origin suitable for the renderer CSP rather than a client-controlled arbitrary URL.
- **Error behavior:** `forbidden`, `channel_not_voice`, `room_unavailable`, `rate_limited`, `media_temporarily_unavailable`; never return LiveKit API key/secret.
- **Urgency:** High.
- **Client milestone blocked:** M4 real LiveKit join/reconnect E2E.
- **Backwards compatibility:** grants/capabilities are additive; unknown grants are ignored by older clients.

## CR-007 — realtime connection, acknowledgement, replay, and resync

- **Use case:** authenticate, track a monotonic sequence, suppress duplicate events, recover missed events, and show bounded reconnect state without duplicating optimistic messages.
- **Requested endpoint/events:** `GET /api/v1/realtime` WebSocket plus client frames `auth`, `ack`, `resume`, `subscribe`, `unsubscribe`, `ping`; server frames/events `ready`, `pong`, `resync_required`, `error`, and domain events in CR-008/009.
- **Expected request:** short-lived access token through an explicitly documented secure handshake mechanism; `resume {last_sequence}`; `ack {sequence}`; subscription targets authorized server/conversation IDs. Do not require tokens in logged query strings if a subprotocol or first-frame exchange is supported.
- **Expected response:** version-1 envelopes `{version,event_id,type,sequence,occurred_at,data}`; `ready` communicates heartbeat interval, retry guidance, accepted cursor and stream ID; replay is ordered and bounded.
- **Error behavior:** close/error codes for `unauthorized`, `token_expired`, `forbidden_subscription`, `cursor_too_old`, `unsupported_version`, `rate_limited`; `cursor_too_old` supplies a snapshot/resync route.
- **Urgency:** Critical.
- **Client milestone blocked:** M2 real realtime adapter and reconnect E2E.
- **Backwards compatibility:** version 1 remains accepted; additive event data only; breaking changes require a new envelope version/event type.

## CR-008 — realtime domain event schemas

- **Use case:** update messages, reactions, relationships, servers/channels/members, permissions, uploads, and unread state without polling.
- **Requested events:** `message.created|updated|deleted`, `reaction.added|removed`, `conversation.updated`, `read.updated`, `friend_request.created|updated`, `friend.updated|removed`, `server.updated|removed`, `channel.created|updated|removed`, `member.joined|updated|removed`, `permissions.updated`, `upload.updated`.
- **Expected request:** subscriptions follow CR-007; optimistic sends retain `client_nonce` in `message.created`.
- **Expected response:** each event has a schema with stable resource ID, parent scope ID, canonical changed resource or explicit patch semantics, actor ID where safe, and revision/version for conflict handling.
- **Error behavior:** malformed/unknown versions are rejected or trigger resync; authorization removal emits a final scope-removal event or closes that subscription without leaking subsequent data.
- **Urgency:** Critical.
- **Client milestone blocked:** M1–M3 real-time integration.
- **Backwards compatibility:** new event types/data fields are additive; existing semantic meaning and identifiers never change in place.

## CR-009 — ephemeral presence and typing events

- **Use case:** show privacy-aware presence and throttled typing indicators without durable timeline pollution.
- **Requested events:** client `presence.set`, `typing.start`, `typing.stop`; server `presence.updated`, `typing.updated` with expiry semantics.
- **Expected request:** `{scope_id}` for typing and `{status}` for presence; server throttles/authorizes and does not require a frame for every keystroke.
- **Expected response:** `{scope_id,user_id,is_typing,expires_at}` and `{user_id,status,last_seen_at?}`; presence visibility follows relationship/server privacy rules.
- **Error behavior:** invalid scopes are ignored or return stable `forbidden`; rate limiting does not terminate the whole realtime stream.
- **Urgency:** Medium.
- **Client milestone blocked:** M2 polish and presence integration.
- **Backwards compatibility:** statuses are extensible; unknown values display as offline/unknown rather than causing validation failure.

## CR-010 — direct-call invitation and decline signaling

- **Use case:** distinguish a deliberate outgoing 1:1 call invitation from passive room state, and let the caller learn that the recipient declined or timed out.
- **Requested events/operation:** an authorized direct-call invitation event with caller and conversation IDs, plus an accept/decline/cancel operation or equivalent server-mediated state transition.
- **Expected behavior:** invitation IDs are idempotent and expire; only current DM participants receive updates; blocks and membership authorization are rechecked; decline does not disclose unrelated presence or device state.
- **Resolved 2026-09-05:** generated direct-call REST commands start/accept/decline/end plus persisted snapshots on `call.state_changed.data.call` replace the former local-only fallback. Invitation IDs are idempotent, ringing expires, and reconnect/polling revalidates current state. Decline and cancel reach the other participant.
- **Urgency:** Medium.
- **Backwards compatibility:** additive event/operation; existing `call.state_changed` room and participant membership semantics remain unchanged.

## Issue #12: avatar contract — implemented and verified

Backend commits `a03e6d2` and `39609cc`; integrated into agent/client via `a0bfb1d` and `02293b9`. Existing upload prepare accepts a targetless avatar (PNG/JPEG, 5 MiB, decoded maximum 4096 pixels per side). PATCH users/me accepts an owned READY avatar_upload_id or null. Authenticated upload content permits current-avatar reads subject to access/block policy.

Transactional user.profile_updated events carry data.user as public UserResponse. Client normalization follows realtime sequence checks, replaces immutable storage IDs in the existing profile cache and updates all profile views through the existing reducer. Generated REST/realtime schemas are synchronized. Verification: 195 backend tests, 150 client tests, and real cross-account MinIO/avatar propagation in production Electron on Linux and Windows. See client-issues-11-15.md for commands and evidence.

## CR-011 — message interaction snapshots and inspection

Implemented on the requested issues-37-41 feature branch for owner review:
`MessageResponse` adds optional `reply` and defaulted `reactions_revision`;
reaction events add `data.message`; the existing reaction POST/DELETE paths
remain. The new reaction-user GET returns a bounded page of profile summaries,
with null profiles for unavailable/blocked users. Canonical OpenAPI and realtime
schema are updated; client types are generated with the existing generator.
See [the task report](issues-37-41.md). No owner branch/worktree was changed,
and no integration/main merge or push was performed.

## CR-012 — accessible message search

Implemented on `feat/issues-43-46` for #43–#46: `GET /messages/search`
(`messagesSearch`) with optional `q` (2–200 chars, case-insensitive, literal
wildcards), `author_id`, `channel_id` or `conversation_id` (mutually exclusive;
inaccessible scopes return the usual 404), and `after` (inclusive) / `before`
(exclusive) timestamps that must carry a UTC offset. Results are newest first,
bounded to 50 per page with a signed cursor bound to the filters, and contain
scope, server, masked author, timestamp, plain-text excerpt and attachment
count. Migration `20260926_0006` adds `pg_trgm` and the content trigram, scope
and author time indexes. OpenAPI and generated client types are updated.

## CR-013 — server moderation

Implemented on `feat/issues-68-71` for #68–#71 (additive): `moderationKick`,
`moderationBan` (POST `/servers/{id}/members/{member}/kick|ban`, optional
`reason`, 204), `moderationTimeoutSet`/`moderationTimeoutRemove` (PUT/DELETE
`.../timeout`, `duration_seconds` 60–2,419,200, returns the member) and
`moderationMessageDelete` (POST `/messages/{id}/moderator-delete`, 204).
`ServerMemberResponse.timeout_until` and `ServerCapabilities` gain
`manage_messages`, `manage_messages_channel_ids` (channels where the caller may
delete others' messages, including channel overrides), `kick_members`,
`ban_members`, `moderate_members`, the caller's `timeout_until` and
`server_time` (clients schedule timeout refreshes relative to it).
New permission bit `MODERATE_MEMBERS = 1 << 12`.
Realtime keeps v1 event names: `member.left` data adds `user_id` and `action`
(`kick`, `ban` or `leave`); timeout changes send `member.updated` with
`fields: ["timeout_until"]`. Errors: `invalid_moderation_target` (422),
`owner_protected`/`role_hierarchy_denied`/`member_timed_out` (403),
`member_already_banned` (409). Migration `20260928_0007` adds `server_bans`,
`server_members.timeout_until` and the durable `media_evictions` queue. `DELETE /messages/{id}` still returns 204;
the client now reloads the tombstone with `GET` instead of parsing an empty body.

## CR-014 — channel slowmode, audit log, ban management and reasons

Implemented on `feat/issues-72-75` for #72–#75 (additive). Channels expose
`slowmode_seconds` (0–21600, text channels only); `PATCH /channels/{id}` may
include a validated optional `reason`. `POST /channels/{id}/messages` can return
429 `channel_slowmode` with `Retry-After` and details `retry_at`, `server_time`,
`retry_after_seconds`. Clients calculate the remaining wait from the two server
timestamps, not the local wall clock. `channel.updated` broadcasts the new
interval without a reason. Effective `MANAGE_MESSAGES`, not merely
`MANAGE_CHANNELS`, bypasses the limit.

`GET /servers/{id}/audit-logs` requires `VIEW_AUDIT_LOG`, supports `action`,
`actor_id`, `target_type`, `target_id`, `after`, `before`, `limit`, and an opaque
server/filter-bound cursor, and returns `{items,next_cursor}` with safe metadata.
`ServerCapabilities` adds `view_audit_log`. `GET /servers/{id}/bans` requires
`BAN_MEMBERS`, supports `search`, `limit` and server/search-bound cursor, and
returns active ban identity, moderator, timestamp and reason. `POST
/servers/{id}/bans/{user_id}/unban` accepts optional `reason`, returns 204 and
requires hierarchy authorization; rejoining still needs a valid invitation.
Timeout removal, unban and applicable channel mutations also accept optional
reasons; server validation caps normalized reasons at 512 characters, rejecting
controls/bidi. The private reasons are never included in target events.
The legacy `PATCH /servers/{id}/members/{member_id}` unban path also enforces
recorded ban-time hierarchy. `state: active` returns 409
`unban_requires_rejoin` for banned membership or any existing active ban,
including a stale `left` membership row. After unban, clients must use normal
invitation join; no direct membership activation occurs.

Migrations `20260928_0008`–`20260928_0011` and the regenerated OpenAPI/client
types are recorded in [the acceptance report](issues-72-75.md). At that
2026-09-29 checkpoint no further client contract change was pending.

## CR-015 — DDNS production origin and cross-site session support

Requested 2026-09-30 for `feat/ddns-production-endpoint`; not implemented in
`server/**`, root Compose, `deploy/**`, or `infra/**` because those paths belong
to Backend/Bootstrap owners. The client production API defaults to
`https://ghostdrive.zapto.org/api/v1/`, and the packaged renderer origin is
`orbitchat://app`.

Backend/Bootstrap must coordinate these items before the production client can
be considered deployed:

- Route `ghostdrive.zapto.org` through the existing TLS reverse proxy to the
  OrbitChat API, and include the hostname in `ORBITCHAT_ALLOWED_HOSTS` without
  disabling `TrustedHostMiddleware`.
- Allow only the exact credentialed CORS origin `orbitchat://app` in production;
  preserve the local development origin in development/test. Do not use wildcard
  CORS.
- Resolve refresh-session CSRF safely. The current production refresh cookie is
  `SameSite=Strict`, while packaged Electron requests are cross-site from the
  custom scheme. Do not simply change to `SameSite=None`; add/confirm an explicit
  Origin or CSRF-token defense for cookie-authenticated refresh/logout first, then
  test cookie transmission in the supported Electron/Chromium runtime.
- Keep internal `ORBITCHAT_LIVEKIT_URL` on Docker DNS; publish a confirmed
  externally reachable `wss:` `ORBITCHAT_LIVEKIT_PUBLIC_URL` and configure the
  signaling/media/TURN ports to match the deployed LiveKit configuration.
- Keep internal MinIO at `minio:9000`; configure a confirmed TLS
  `ORBITCHAT_MINIO_PUBLIC_ENDPOINT` for presigned uploads/downloads and CORS for
  `orbitchat://app`. Never expose the MinIO console.
- Configure the public reverse-proxy/Compose deployment and operator secrets
  outside this client-owned branch. Current public health/CORS probes reach a
  Caddy gateway response (`JTF MCP gateway OK`), not the OrbitChat API.

## CR-016 — Static production network plan

Status: **superseded by operator decision on 2026-09-30**. Production uses fixed
ports with manually configured UFW and router rules; OrbitChat does not discover,
create, renew, or release network state. The selected ports and remaining
operator actions are documented in the
[static network guide](../../infra/network/README.md),
[Caddy integration guide](../../infra/caddy/README.md), and
[DDNS acceptance report](../../client/docs/verification/ddns-production-endpoint.md).

## CR-017 — Idempotent private upload preparation (PR #121)

Status: requested; no backend or production change in this client batch.
A local Rust HTTP regression demonstrated that losing the completion response
made the old retry prepare a second upload. The native client now retains the
prepared ID and storage stage and retries the existing complete operation.
The current prepare endpoint has no idempotency-key contract. If its response is
lost, the client fails closed on retry instead of issuing another prepare POST.
Request for the backend owner: support an authenticated, per-account idempotency
key plus payload fingerprint for uploads/prepare, returning the original ID and
rejecting a changed payload. Add lost-response and concurrent-retry tests before
claiming transparent recovery of this ambiguous preparation case. Until then,
the native UI requires explicit discard/reselection. Existing unclaimed server
uploads remain subject to the existing expiry/cleanup policy.

## 2026-10-05 — authorized Bootstrap native quality fixture transition (PR #121)

Status: local configuration transition; native container acceptance remains NOT RUN
for this bounded task. The operator-authorized PR #121 continuation assigned the
Bootstrap-owned `compose.e2e.yaml` and this coordination entry to the native fixture
worker. Client runtime/scripts/workflows remain with the client worker; backend,
production, `compose.yaml`, `compose.test.yaml` and server infrastructure were not
changed. The draft PR remains aimed at integration; no commit, push, merge, hosted
CI, production action or historical cleanup is authorized by this fixture task.

The obsolete `renderer-test` (`client/Dockerfile.e2e`, `npm test`) and pending
`electron-e2e` placeholder are replaced by profile `e2e` service `native-quality`.
It builds the existing pinned `client/native/packaging/Dockerfile.arch` with the
full repository context and runs in `/workspace/client/native`. Locked npm tooling
is installed with lifecycle scripts disabled before the existing
`python scripts/verify.py` matrix runs through the process-evidence wrapper. The
client worker owns the concurrent package reduction to `js-yaml` and `prettier`;
this transition does not implement or claim that separate tooling change.

The source bind is read-only. Dedicated Compose volumes contain the Cargo target,
Cargo registry/cache, Linux Node tools and verification evidence, with volume copy
initialization disabled. Existing Windows `node_modules`, Cargo targets, source
and historical artifacts stay preserved. There are no host camera/microphone,
audio, notification, screen/display, X11/Wayland/PipeWire, device or host-socket
mounts. This fixture tests the quality matrix; it does not replace the separate
native Arch package/install/API acceptance matrix.

Local validation command: `docker compose -f compose.e2e.yaml --profile e2e config`.
The rendered configuration and exit status are reported in the task evidence;
configuration parsing is not a container build or native runtime PASS. Actual
native container acceptance belongs to the later client-owned Arch matrix. The
latest operator scope defers VAD/RTC/notification preview to #122/#123/#124; those
items are not PR #121 blockers and this fixture does not add them as gates.

### Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "docker compose -f compose.e2e.yaml --profile e2e config --format json --output .tmp/native-compose-evidence/compose-config.json",
      "environment": "Local Windows x64, Docker Compose CLI; no services started; DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": ".tmp/native-compose-evidence/config-process.json and compose-config.json",
      "reason": "Executed exit 0. The separate readable config command also exited 0."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "python .tmp/native-compose-evidence/assert-config.py",
      "environment": "Local Windows x64, Python 3.10.11; assertions inspect rendered Compose JSON only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": ".tmp/native-compose-evidence/isolation-process.json and assert-config.py",
      "reason": "Executed exit 0; full context/native workdir, sole read-only source bind, private writable volumes and lack of host device/display mounts validated."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker compose -f compose.e2e.yaml --profile e2e run --build --rm native-quality",
      "environment": "Intended isolated Arch container",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none - not run",
      "reason": "This task authorizes local configuration/static checks only; actual native acceptance remains with the later client-owned Arch matrix."
    }
  ],
  "limitations": [
    "Configuration parsing and static assertions are not a native build, quality-suite or package/install PASS; hosted CI was not run.",
    "The existing client-owned Arch Dockerfile lists nodejs without an explicit npm package. npm availability and the concurrent minimal client tooling reduction must be confirmed before container acceptance.",
    "Task evidence is local-process output from the dirty worktree, with no immutable CI commit/run binding."
  ]
}
```

## 2026-10-05 - Native signing policy documentation request (Bootstrap owner)

The root SECURITY_AND_THREAT_MODEL.md still names an NSIS/outer-installer release.
Please reconcile its client release paragraph with the canonical native pipeline:
isolated Authenticode signing of both orbitchat.exe and orbitchat-update.exe,
credential-free ZIP repack/full inventory verification and current origin/source
provenance. Actual PFX/protected Environment/ref policy is NOT VERIFIED by local
tests. Client did not edit another owner's security document or weaken server
security; precise current boundaries are in rust-advisory-audit.md and native
signing scripts. This stale NSIS wording is not a new production release approval.

## 2026-10-08 — File scan provenance and default byte-policy follow-up

User approved removal of default client/server file-size limits and a visible
exception for files beyond verified scanner capability. Backend owner implemented
the additive `scan_status` on upload and message-attachment DTOs/event snapshots,
and regenerated `contracts/openapi.yaml`: `clean`, `not_scanned_size`,
`not_scanned`, `pending`. Client treats absent/unknown values as unscanned and
never promotes a size exception to clean. No schema migration is required.

Bootstrap follow-up: root security documentation and production Compose should
reflect the opt-in exception, retained scanner failure closure, bounded decoder
resources and dedicated disk-backed spool. Before deployment, verify effective
ClamAV size/alert configuration and enable the approved operator policy explicitly.
Do not use `/tmp` tmpfs for arbitrary-sized spools. Exact prerequisites are in
`server/docs/verification/native-file-transfer-019.md`; client did not mutate
production Compose/Caddy/firewall or claim that local fixtures establish live policy.

## CR-018 — Arbitrary file attachments (2026-10-08)

The user requests sending every file type. The native file chooser/drop path will
retain existing recognized media declarations and submit all other extensions
(including archives, documents, source files, executables and extensionless files)
as `application/octet-stream` with purpose `attachment`. The original filename and
bytes remain intact, subject to existing server filename sanitization.

Backend acceptance must allow that opaque MIME only for ordinary attachments;
avatar and voice-message validation remain strict. Opaque files must pass the
existing authorization, hash, scanner/quarantine and configured storage policies.
Serve them as downloads with `Content-Disposition: attachment` and `nosniff`;
never treat the extension as permission to execute or preview them. Existing
scan-status warnings remain applicable. No endpoint, DTO shape or migration is
requested. Local implementation/testing and deployment are reported separately in
the call/message-actions evidence report.

## CR-019 — Unscanned, unrestricted ordinary attachments (2026-10-09)

The operator explicitly supersedes CR-018's scanner and quota requirements for
ordinary attachments: accept arbitrary bytes/types, zero-byte files and any size
within physical storage/protocol capacity; do not scan them for malware. Keep
authorization, ownership, exact declared length/SHA-256, streaming/cancellation,
immutable promotion and safe opaque downloads. Avatar and recorded-voice parsing
remain separate. New files must report `not_scanned`, never an inferred clean verdict.

Implemented by the backend owner and reflected in OpenAPI and backend coordination:
`disabled` is a valid production/default scanner policy, readiness omits its
scanner dependency, and ordinary files bypass application byte/aggregate quotas.
Migration `20261009_0013` changes positive-size constraints to nonnegative sizes
without changing existing rows. The client now accepts/downloads empty ordinary
attachments and labels the policy as having no application size limit.

Local backend evidence and the deployment boundary are recorded in
`server/docs/verification/upload-policy-012.md` and
`server/docs/verification/upload-policy-012-deployment.md`. The prior API-only
updater cannot apply this schema change. After real empty-file data exists, an
old-schema rollback is not automatic; the migration refuses incompatible data
without deleting it. Bootstrap reconciled the root security policy in this task.

## CR-020 — Message dropdown actions without backend operations (2026-10-09)

The requested native toolbar/menu includes Thread, Forward, Share and Report.
The current server exposes reply, pin/unpin, supported reactions, edit and delete;
no implemented contract for the four additional operations was found. Native UI
renders those actions disabled and labelled unavailable, with no fake success.
Any future backend work needs scoped authorization, durable results and events
before client activation. View source is a local read-only representation of an
already-authorized message. Client0.1.13 changes no shared schema or upload scanner
policy. Source/local/release evidence is in client/docs/verification/native-stability-013.md.
