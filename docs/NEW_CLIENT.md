# New client: integration with the existing backend

Status: 2026-10-10. The replacement is ScreenShare 0.2.0 in `screenshare/`.
Rust/Slint adapters connect the supplied UI to the existing backend. Retired
client copies were removed locally, including the requested worktree copies.
Git metadata, backend, stored data and historical release artifacts are retained.
See [implemented behavior and remaining UI scope](../screenshare/README.md).

## Sources of truth

- [OpenAPI](../contracts/openapi.yaml): API contract 0.8.0, base `/api/v1`.
- [Realtime protocol](REALTIME_PROTOCOL.md): authenticated WebSocket v1.
- [Events](../contracts/realtime/event-envelope.schema.json),
  [commands](../contracts/realtime/client-command.schema.json),
  [errors](../contracts/realtime/error.schema.json) and
  [permissions](../contracts/permissions.json).
- [Product requirements](PRODUCT_REQUIREMENTS.md), [architecture](ARCHITECTURE.md),
  [security](SECURITY_AND_THREAT_MODEL.md) and [test strategy](TEST_STRATEGY.md).

These contracts remain backend-owned. Generate new bindings directly from them
using tooling chosen with the new client. Old generated bindings were removed.

## Connection and session

Make the API base configurable. Local default: `http://127.0.0.1:8000/api/v1`.
Use the existing deployed backend endpoint in deployed operation. Server-only
environment files and secrets must never be shipped with the client.

Use `/auth/register`, `/auth/login`, `/auth/refresh`, `/auth/logout`,
`/auth/logout-all` and `/auth/sessions` according to OpenAPI; restore the current
user through `/users/me`. Access authentication uses a short-lived Bearer token;
refresh uses a rotating HttpOnly cookie, not a JSON refresh token. The production
cookie is `__Host-orbitchat_refresh`; local development omits `__Host-`.

Connect to `/api/v1/realtime?after=<last-durable-sequence>`. Browser transports
offer `orbitchat.v1` and `orbitchat.token.<access-token>` subprotocols; native
transports may use the documented Bearer header. Credentials never belong in
the URL. Wait for `connection.ready`, validate envelopes, apply durable sequence
order, deduplicate event IDs and acknowledge processed events. Follow documented
refresh/reconnect and gap recovery. Sequence-zero ephemeral events must not
advance the durable cursor. There is no in-band auth or resume command.

## Functional integration

Implement profiles, friends/blocks, DMs, communities/channels/roles/invitations,
message history and mutations, read state, typing and presence using existing
endpoints. Respect authoritative server permissions, cursor pagination and
documented nonce/idempotency behavior for retries.

Attachments use `/uploads/prepare`, `/uploads/{upload_id}/complete` and
authenticated metadata/content endpoints. Preserve authorization, exact byte
length/hash verification, cancellation and opaque-file downloads. Avatar/voice
constraints remain server-defined. Ordinary attachments have no application
type/size ceiling; `not_scanned` does not establish malware safety.

Media grants come from `POST /media/token`; LiveKit remains the media plane.
Consume scoped grants and returned connection information. Do not embed SFU
secrets or issue media tokens in the client. Derive call signaling from current
schemas/API rather than former client assumptions.

## Development and acceptance

Start the existing backend with `compose.yaml`. Use isolated `compose.test.yaml`
and [backend test entry points](DEVELOPMENT.md). Retain database/storage volumes
and migrations; client replacement requires no backend migration or deployment.

After selecting client technology, define its locked dependencies, build and CI.
Add Windows/Linux tests for session restoration/revocation, account isolation,
message retries, reconnect/replay, permissions, private uploads and media teardown.
Use headless UI tests and owned synthetic media. Packaging, signing, updating,
installed-platform and physical-device acceptance need their own evidence.

Current process-derived evidence is recorded in [ScreenShare integration](verification/screenshare-integration-2026-10-10.md); product MVP requirements exceed the supplied UI scope.
