# Client coordination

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
