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

## 2026-10-11 — decoder capability attributes for native video

Implemented additive `POST /media/token.video_receive_codecs`: optional, unique,
maximum five values from `h264`, `h265`, `av1`, `vp8`, `vp9`. The current room
contract forbids publishing data; therefore clients cannot reliably exchange
capabilities using LiveKit data packets. Native video publication needs the
receiver's actual SDK decoder capabilities before choosing HEVC/AV1 or H.264
fallback. The backend signs these declarations into participant attributes
(`orbitchat_video_receive_codecs`) without changing media grants, authorization,
permissions, database schema, or realtime v1. This is a capability declaration,
not an authorization credential or proof that decoding has succeeded.

Old requests remain valid. New clients retry the legacy request after an older
backend returns `422 validation_failed`. Without capability attributes they only
allow explicitly requested H.264 using ordinary SDP negotiation; advanced codecs
fail with an update/select-H.264 message. No SDP text rewriting is used.

Acceptance: strict schema unit tests, generated OpenAPI contract test, legacy
backend client regression, and scoped-token integration against isolated
PostgreSQL/Redis verify the signed attributes and unchanged `canPublishData=false`
and publish-source grants. See [implementation evidence](../verification/native-codecs-p1-2026-10-11.md).

## Issue 167 — invitation-scoped room lifecycle

Media room names are opaque. For accepted direct calls, the backend now returns
`oc_v1_dm_<conversation UUID hex>_<call UUID hex>` within the existing 96-character
column; legacy names remain parseable. No request/response schema or permission
change is needed. A signed room_finished closes the matching DirectCall and uses
the existing nested call payload in call.state_changed. The same conversation-row
lock serializes token creation, signaling and room completion. Tests prove an old
room cannot terminate a newer accepted invitation. [Evidence](../../screenshare/docs/ISSUE_167.md).

## 2026-10-12 — shared public profile appearance

User requested other users' customized profile pills and background images on all
platforms. Implemented backend work is isolated on `agent/backend-public-profiles`.
Request: authenticated `GET /users/{id}/profile` (public appearance only, normal
block checks), optional `pill_style` (0–2), `pill_secondary_color` (#RRGGBB), and
`banner_upload_id` in PATCH /users/me. Banner uploads reuse the validated PNG/JPEG
profile-image upload policy; foreign/unready uploads must be rejected. Referenced
banner files must use the same authorization and delete-in-use protection as avatars.

## 2026-10-13 — compatible authorized attachment Range

Backend attachment content GET accepts optional single Range and advertises
Accept-Ranges, 206/Content-Range and authorized 416; absent/unsupported Range and
unvalidated If-Range retain full 200 download. Original bytes, authorization,
attachment metadata and realtime v1 are preserved. OpenAPI response descriptions
are updated. No client implementation change is required for existing full-download
paths. Native preview/resume use of Range requires separate Windows/Linux/Android
acceptance; those checks were not run. See [backend evidence](../verification/backend-remediation-2026-10-13.md).

## 2026-10-15 — audit remediation compatibility (OC-01/03/08)

No new client implementation requested: consume existing durable
`connection.heartbeat` as an ACK-able neutral envelope and `channel.deleted` as a
channel invalidation. A durable heartbeat can replace a resource event whose
access was revoked; its data is empty and its sequence is retained. Channel
invalidation contains only server/channel IDs, with no private channel metadata.
No new event type or schema field. Native desktop/Android decoder accepts both.
