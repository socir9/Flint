# Production chat adapter

`main.rs` supplies `backend::ChatAdapter` and `AuthAdapter`, sharing an
authenticated `Hub`. Network workers emit cached events into the Slint thread.
The demo backend is used by explicit headless examples only.

Session epochs bind queued commands and every multi-step HTTP continuation.
Delayed logout cannot revoke a replacement login. Snapshot revisions, live
message overlays and deletion tombstones prevent stale history resurrection.
UUIDs map to stable UI IDs scoped by conversation.

Attachments are metadata-only until an explicit download. Independent bounded
file workers stream and verify bytes; messages/control remain responsive. Failed
sends retain nonce/upload state, block concurrent composition and require retry
or explicit discard. Edit failures restore the edit draft.

Calls require explicit local intent and authoritative accepted signaling before
hardware initialization. Hangup cancels media immediately and uses an independent
End request. Capture cancellation interrupts publication and kills its worker
before waiting for network cleanup.

See [real-backend tests](../tests/BACKEND_LIVE.md) and the integration report.
