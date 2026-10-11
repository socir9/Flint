# Replacement client contract requests

## 2026-10-10 - reset

The previous client was removed locally. Its historical implementation-specific
requests and build configuration no longer apply. No backend contract change
is requested. Consume canonical contracts and follow
[new client integration](../NEW_CLIENT.md).

Record future requests with use case, affected endpoint/event, compatibility
requirements and acceptance evidence before backend changes.

## 2026-10-10 — ScreenShare

No backend contract change requested. ScreenShare consumes canonical registration,
session rotation, friendship/DM/message/read-state/upload/call/media endpoints.
Read state uses PUT. Call media grants use documented microphone/camera/
screen_share/screen_share_audio sources. Missing supplied-UI MVP features remain
client work; do not change contracts to conceal them.

## 2026-10-11 — audit recommendations, not implemented

1. `POST /uploads/prepare`: an optional owner-scoped idempotency key would allow
   recovery when a real request commits but its response is lost. The current
   client deliberately refuses an ambiguous second prepare to avoid duplicates.
   Preserve existing clients; same key/payload must recover the same operation,
   changed payload must conflict, authorization and exact size/hash/purpose/scope
   checks must remain. Acceptance should include lost-response retry against the
   real database/storage, concurrent retry and cross-account denial. No backend
   endpoint or migration was added during this audit.
2. `message.deleted` realtime v1 currently contains only the message identifier
   and deletion time. An optional scope would avoid full snapshot fallback for
   deletion outside the client's loaded page. Existing clients must remain valid;
   retain server-side recipient authorization. The current client resolves known
   IDs locally and requests canonical refresh for unknown IDs.

Email/account recovery/account deletion need separate domain and retention
decisions; local profile controls are not sufficient justification for silently
adding destructive account operations. Existing avatar, password, reaction,
community and history APIs should be consumed rather than duplicated.

Evidence: [integration audit](../verification/integration-audit-2026-10-11.md).
