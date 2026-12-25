# OrbitChat permission evaluation

Permission checks always begin with an active `ServerMember` lookup. A missing, left, or banned
membership is returned as a not-found server so callers cannot enumerate private communities.
Every server owns one managed `@everyone` role at position zero. Increasing role positions have
greater authority.

The evaluator applies these steps in order:

1. Start with the managed `@everyone` role and bitwise-OR all roles assigned to the member.
2. The server owner or a member with `ADMINISTRATOR` receives the known permission mask and skips
   channel overrides. `ADMINISTRATOR` does not create unknown/future bits.
3. For a private channel, clear view, message-send, connect, speak, and stream bits before applying
   explicit grants.
4. Apply the `@everyone` channel override: deny bits first, then allow bits.
5. Aggregate all assigned-role channel overrides, then apply their combined denies followed by
   their combined allows. This prevents role ordering from changing the result.
6. Apply the member-specific channel override last, denies before allows.
7. Mask the result to the known permission set. Callers require the exact permission for the
   operation and never infer access from a client-supplied role or channel ID.

Channel override `target_id` means a `ServerRole.id` for `role` targets and a `ServerMember.id` for
`member` targets. Services verify that the target belongs to the same server before storing it.

## Role and moderation hierarchy

- The owner may manage every non-managed role and non-owner member.
- Other role managers may act only on roles and members strictly below their highest assigned role.
- A manager cannot grant permission bits they do not possess.
- The managed `@everyone` role cannot be edited, deleted, manually assigned, or removed.
- The owner cannot be kicked, banned, or leave without first transferring ownership (ownership
  transfer is outside the MVP); deleting the server is always owner-only.
- Self nickname changes are allowed. Changing another nickname requires `MANAGE_SERVER`; kicking
  requires `KICK_MEMBERS`; banning or unbanning requires `BAN_MEMBERS`; timeouts require
  `MODERATE_MEMBERS`; deleting another member's channel message requires channel `MANAGE_MESSAGES`.

## Moderation

`orbitchat.moderation.service` is the single policy for kick, ban, unban and timeout, including the
legacy `PATCH /members/{id}` state changes and `DELETE /members/{id}` for another member:

1. The actor must be an active member with the required bit (non-members get 404 before any target
   lookup, so member IDs cannot be probed); the target must belong to the same server.
2. Self targets are rejected (`invalid_moderation_target`), the owner is always protected
   (`owner_protected`), and a non-owner actor needs a strictly higher role than the target
   (`role_hierarchy_denied`). `ADMINISTRATOR` does not bypass hierarchy.
3. The actor ID always comes from the authenticated session; payloads accept only an optional
   reason (whitespace collapsed, at most 512 characters, control/bidi characters rejected).

A kick marks the membership `left` and removes role assignments. A ban additionally writes an
authoritative `server_bans` row (moderator, reason, UTC timestamps, revocation); invite joins are
rejected while an unrevoked row exists, and one active ban per user and server is enforced by a
partial unique index. A timeout stores `server_members.timeout_until`; while it is later than server
time the evaluator reduces every permission — after channel overrides and for administrators — to
`VIEW_CHANNEL`, so sending, reacting, editing, uploading, typing, inviting, voice and moderation are
rejected with `member_timed_out` or `permission_denied`. The value survives leave/rejoin and
reconnects and expires without a job. Kick, ban, timeout and leave queue `media_evictions` rows in
the same transaction for every joined participant and every retained voice grant (no age filter;
grants live for `media_event_retention_days` after expiry) in that server; the request makes one
immediate LiveKit attempt and a background worker retries pending rows with capped backoff (a
missing participant counts as removed; failures stay pending, retried every five minutes at most,
until LiveKit confirms, and only confirmed rows are pruned by retention cleanup). A LiveKit join webhook for a user who lost voice access queues an eviction as well. Independently of webhooks,
grants and retention, the worker reconciles every `voice_reconcile_seconds` (default 60): it lists
the participants LiveKit reports in OrbitChat voice rooms and queues each one that no longer has
`VIEW_CHANNEL` and `CONNECT` in that channel (left, kicked, banned, timed out, deleted channel or
revoked access). The worker is controlled by `voice_eviction_worker_enabled` (default on), separate
from `realtime_publisher_enabled`.

Moderator message deletion uses the same owner and hierarchy rule for active authors. It tombstones
the message, marks attachments `deleted` for the retention cleanup and records
`message.moderator_deleted` with identifiers, counts and the reason only — never content or
filenames. Reasons are stored in `server_bans` and moderation audit entries and are not delivered to
the target or other members.

Direct-conversation message deletion is separate from server moderation: either participant of a
two-person DM may delete a message authored by either participant through
`DELETE /api/v1/messages/{message_id}`. The server verifies conversation membership, tombstones the
message and its attachments, charges the caller's mutation budget, records `message.deleted` with
the caller as actor, and queues `message.deleted` for both participants. Editing remains
author-only.

All mutations write a safe audit entry and, where the client needs synchronization, a per-recipient
transactional outbox row in the same PostgreSQL transaction. Redis delivery cannot expose an event
that was not durably committed.
