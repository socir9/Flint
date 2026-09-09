# Realtime protocol

## Version 1 handshake

The endpoint is `GET /api/v1/realtime?after=<last-durable-sequence>`. Browser clients offer
`orbitchat.v1` and `orbitchat.token.<short-lived-access-JWT>` through
`Sec-WebSocket-Protocol`; the server selects and echoes only `orbitchat.v1`. The credential-bearing
value is never selected, echoed, placed in the URL, or logged by application code. Non-browser
clients may instead send `Authorization: Bearer <access-token>` for compatibility.

Missing/invalid authentication closes with 4401. A credential subprotocol without `orbitchat.v1`
closes with 4406. An invalid cursor closes with 4400. Successful authentication is acknowledged by
the version-1 `connection.ready` event; there is no in-band auth or resume command. Access-token
expiry produces a `token_expired` error and 4401 close so the client can refresh and reconnect.

Client commands use `op`, may include a caller-generated `request_id`, and are limited to `ack`,
`heartbeat`, `presence.update`, `typing.start`, and `typing.stop`. Errors carry the matching request
ID when the command supplied one. Replay is requested only with `after` on connection; a detected
gap reconnects using the last applied durable sequence.

WebSocket endpoint is versioned (`/api/v1/realtime`) and authenticated by short-lived access token at handshake; refresh occurs through REST. Envelope: `{version:1,event_id,type,sequence,occurred_at,data}`. `event_id` is sortable globally unique; `sequence` is monotonic per authenticated stream. Client acknowledges highest processed sequence, reconnects with cursor, deduplicates IDs, and requests missed events or a snapshot on gaps. Errors use `{version,code,message,details?,request_id}`. REST uses `/api/v1`, cursor pagination, idempotency keys for mutating retryable operations, and backwards-compatible additive changes. Contract tests must validate every schema and generated TypeScript types.

## Message interactions

`reaction.added` and `reaction.removed` keep their version-1 names and stable
message/user/emoji identifiers. Their payload now also includes the authoritative
`MessageResponse` in `data.message`. `reactions_revision` increases under the same
message-row lock used by reaction mutations and deletion. Duplicate adds do not
advance the revision or enqueue duplicate changes. The client applies sequencing
before normalization, deduplicates memberships, and preserves newer reaction
revisions when a late REST snapshot or reconnect refresh arrives.

`MessageResponse.reply` contains a current author summary and a plain-text excerpt
(up to 160 characters), resolved in a batch for history. The database continues
to store only `reply_to_id`; soft deletion produces an unavailable preview.
Old snapshots lacking a reply preview degrade to an unavailable original.

The small supported Unicode reaction palette and normalization are documented in
`ReactionCreate` in OpenAPI. User inspection uses
`GET /messages/{message_id}/reactions/{emoji}/users`, a signed cursor scoped to the
message and emoji, and at most 50 users per page (the client requests 25).
Blocked/inactive accounts return a null identity summary; missing avatar/profile data uses safe fallbacks.
