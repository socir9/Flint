# Client coordination

## 2026-07-13 — implementation kickoff

### Current state

- Branch/worktree: `agent/client` in `I:\\OrbitChat-client` (verified clean before changes).
- Bootstrap commit: `959fbe0`.
- Backend coordination contains no published implementation or contract readiness notes yet.
- The shared OpenAPI document currently defines only liveness/readiness and a minimal access-token response. The realtime contract defines only the version-1 envelope.
- Development proceeds against portable TypeScript domain types plus deterministic mock adapters. No mock-only endpoint or event will be represented as backend-complete.

### Milestones

| Milestone | Planned client scope | Initial status |
| --- | --- | --- |
| M0 | Secure Electron main/preload/renderer boundary, design system, routing, adapters, validation, test tooling, Docker E2E | In progress |
| M1 | Authentication, session restoration, relationships, profiles, settings | Planned |
| M2 | Servers, channels, virtualized messaging, typed realtime/reconnect | Planned |
| M3 | Attachments, native dialog boundaries, upload queue, voice messages | Planned |
| M4 | Lazy LiveKit media adapter, device UI, video, screen share, synthetic color fixture | Planned |
| M5 | Accessibility/performance hardening, CI, Windows/Linux packaging and final handoff | Planned |

### Architectural assumptions

- Electron main, preload, renderer, portable domain, and adapter implementations remain separate. Renderer code never imports Electron or Node built-ins.
- Persistent refresh/session material is an opaque main-process concern. The renderer may request session operations but cannot read persistent token values.
- REST uses `/api/v1`; realtime uses the version-1 envelope, monotonic sequence cursor, event-ID deduplication, acknowledgements, and explicit resync on gaps.
- Transport interfaces are implemented by deterministic mocks first. Real REST/WebSocket adapters validate unknown input with Zod and can be enabled only once matching contracts exist.
- React Router provides desktop route/state navigation, TanStack Query owns remote server state, Zustand owns small ephemeral UI state, and TanStack Virtual bounds long-list rendering.
- LiveKit remains behind a dynamically imported media adapter. Token acquisition is an API concern; LiveKit API secrets never enter the client.
- Android is deferred. Domain models, validation, realtime sequencing, and adapter interfaces avoid React DOM and Electron dependencies so a later mobile client can reuse them.
- npm is used because it is installed by bootstrap; exact dependency versions and `package-lock.json` are committed.

### Visual direction

OrbitChat uses an original “quiet orbital workspace” identity: deep ink/navy foundations, soft mineral surfaces, a configurable aurora accent, asymmetric circular status motifs, restrained depth, and compact but breathable typography. The layout uses a slim destination rail, a wider contextual navigator, a flexible workspace, and an optional details panel without reproducing Discord measurements, artwork, branding, or proprietary interaction details. Light/dark/high-contrast-aware tokens, visible focus rings, semantic status labels, scalable type, and reduced-motion overrides are design-system requirements.

### Contract gaps

All material client workflows are blocked from real-adapter integration by missing request/response/event schemas. Detailed requests CR-001 through CR-009 are recorded in `docs/coordination/client-contract-requests.md`. Until the backend answers them, deterministic mock fixtures are authoritative only for UI development and tests.

### Test plan

- Unit: validation, sequence/dedup/gap handling, retry timing, optimistic reconciliation, unread, permissions, upload queue, recording/media/screen-share state, IPC payloads, token boundary, utilities.
- Component: auth, relationships, navigation, timeline/composer, reactions/replies, uploads/recording/playback, media controls, settings, empty/error/offline states.
- Accessibility: axe automation, keyboard route/dialog/menu tests, focus restoration, live-region assertions, reduced-motion and text-scale checks.
- Renderer E2E: Playwright Chromium headless with deterministic mock transport and failure artifacts.
- Electron security/E2E: hidden Electron only with `CI=1`, `ELECTRON_TEST_MODE=1`, `PLAYWRIGHT_HTML_OPEN=never`; full Linux run only inside Xvfb Docker.
- Packaging: Windows NSIS and Linux AppImage/deb build/smoke metadata in CI; checksums uploaded. No signing credentials are stored in Git.
- Coverage: 100% branch coverage gates for critical sequencing/dedup/reconnect/optimistic/IPC/token modules and at least 85% statements/branches/functions/lines for client business logic.

### Platform and delivery risks

- No Git remote is configured, so no draft PR can currently be inspected or updated and nothing can be pushed.
- Windows GUI/media execution is prohibited in the active desktop session. Windows packaging can be built headlessly; GUI/media verification requires GitHub-hosted or dedicated VM execution.
- Linux Electron E2E depends on Docker image build/pull availability and runs under Xvfb with no host X11, Wayland, PipeWire, PulseAudio, camera, sound, USB, or Docker socket mounts.
- System-audio capture is runtime/platform/session dependent. Video screen sharing must continue when audio is unavailable; UI reports audio active only after an actual audio track is published.
- X11/Wayland/PipeWire behavior and distribution runtime compatibility require CI/container evidence; support will be reported only for exact environments executed.
- Real registration, messaging, upload, realtime, LiveKit, and invitation integration cannot be claimed until backend contracts and services are available.

### Dependency and packaging decision

An architecture spike compared Electron Forge with electron-builder against required Windows NSIS plus Linux AppImage and deb outputs. electron-builder is selected because it directly supports the required target set, explicit artifact naming, desktop metadata, signing-ready configuration, and `publish: never`. Electron Forge remains a sound general choice but would require an additional AppImage path for this product. Evidence and trade-offs are recorded in `client/docs/adr/001-packaging.md`.

### Verification ledger

No milestone test result is recorded at kickoff. Results are added only after commands execute and exit successfully; failures and unexecuted platform scenarios remain explicit.
