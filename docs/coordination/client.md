# Client coordination

## 2026-10-11 — frontend/backend integration audit

Audit base: `integration` at `a497ca990af2f33ee5453a81f57dc6bb31d053ee`.
Existing OpenAPI 0.8.0 and realtime v1 contracts remain compatible. Client
adapters now renew rejected mutations, confirm logout revocation honestly,
resolve compact edit events through canonical authorized message GET, restore
server unread counts, apply peer presence without history reloads, coalesce
resync requests and refresh after reconnect. Status selection sends existing
presence commands (UI Offline maps to invisible); reconnect restores the selected
status. Display-name writes are debounced and bound to the originating epoch.
Native RTC exposes SDK reconnect/reconnected state without duplicating its retry
mechanism. Tests include short-token expiry and parent-controlled disposable API
restart; neither can target the default production endpoint.

Evidence and remaining gaps: [audit report](../verification/integration-audit-2026-10-11.md).
No deployment, production configuration, CI or public API change is included.

## 2026-10-10 — local client replacement reset

Owner requested removal of previous desktop code, dependencies, tests,
packaging, updater/release tooling and client-only local outputs. This includes
copies in `.worktrees/perf-native-release`, `.worktrees/release-0.1.14` and
`.kilo/worktrees/grand-glockenspiel`; Git metadata and backend source remain.

`client/` contains replacement instructions only. Technology and implementation
are pending. [Integration guide](../NEW_CLIENT.md) uses unchanged OpenAPI 0.8.0,
realtime v1 and permission contracts. No contract change is requested.
Backend CI/tests remain; local shared test commands now run backend only.
No push, deployment, published release or installed user profile was changed.

[Reset Test Evidence](../verification/client-reset-2026-10-10.md).

## 2026-10-10 — ScreenShare integration

Client ownership now covers `screenshare/**`: supplied Rust/Slint UI, epoch-bound
backend adapters, native LiveKit and relocated signed updater. Version 0.2.0,
display name ScreenShare; backend API 0.8.0/events remain unchanged. No server,
infra, deployment, backend CI or contract edits. Shared build/readme docs and
headless client workflow point at the new client. Legacy package/process names
are compatibility boundaries for already installed signed helpers.

See [scope](../../screenshare/README.md), [plan](../superpowers/plans/2026-10-10-screenshare-integration.md)
and [structured evidence](../verification/screenshare-integration-2026-10-10.md).
