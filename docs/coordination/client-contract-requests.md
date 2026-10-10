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
