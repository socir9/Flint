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

## M0 — secure shell and design system complete (2026-07-13)

### Commit and completed scope

- Feature commit: `019b426264fb16fae324aadbad4d54e4a5ebbd40` (`feat(shell): add secure electron client foundation`).
- Screens/states: startup, recovery boundary, responsive foundation/welcome view, dark/light theme bridge, reduced-motion hook, and narrow-mode layout.
- Design system: quiet-orbital identity, original generated icon family, tokenized ink/mineral surfaces, four accent presets, text scaling, semantic focus states, responsive spacing/type, and OS plus in-app reduced-motion overrides.
- Architecture: strict main/preload/renderer separation; frozen named preload API; Zod payload validation; deterministic native test adapters; portable platform types; React Router/Query/Zustand foundation; Vite split renderer/preload builds; exact npm lockfile.
- Electron security: `contextIsolation: true`, `nodeIntegration: false`, `sandbox: true`, `webSecurity: true`, insecure content disabled, CSP without inline/eval permissions, packaged-file/hash-aware sender validation, blocked navigation/new windows/webviews, HTTPS origin allowlist, test/production devtools policy, packaged remote-debugging rejection, OS-protected token vault, and no renderer refresh-token read method.
- Native boundaries: opaque file handles with bounded chunk reads, safe save payloads, suppressed test notifications/external links, deterministic screen sources, and no renderer paths/filesystem APIs.
- Packaging spike/config: electron-builder 26.15.3 selected; deterministic icons and Windows NSIS/Linux AppImage+deb configuration added. No publisher/updater is enabled.

### API assumptions and contract requests

- No new backend capability is claimed. The real adapter remains blocked by CR-001 through CR-009 in `client-contract-requests.md`.
- M0 consumes only the shared architecture constraints; deterministic browser/Electron platform adapters are used in all executed UI/E2E flows.
- Backend coordination still contains no contract-ready response as of this milestone.

### Exact verification

All commands ran from `client/`; environment variables were set to `CI=1`, `ELECTRON_TEST_MODE=1`, and `PLAYWRIGHT_HTML_OPEN=never` for Playwright/Electron execution.

| Command | Result |
| --- | --- |
| `npm run format:check` | PASS, 0 formatting findings |
| `npm run lint` | PASS, 0 ESLint errors/warnings |
| `npm run typecheck` | PASS, renderer and Electron TypeScript projects exited 0 |
| `npm run test:coverage` | PASS, 6 files / 33 tests passed, 0 failed; statements 91/91, branches 47/47, functions 42/42, lines 81/81 (100% measured M0 business logic) |
| `npm run test:e2e:renderer` | PASS, 2 passed / 0 failed in headless Chromium; responsive render, console cleanliness, keyboard focus, reduced motion |
| `docker build --file Dockerfile.e2e --tag orbitchat-client-e2e:m0 .` | PASS; image ID `sha256:29e92e4dbc52df76b0031cbdd419d01b55bcb8d32adf8d11185e72dc6003eddb`, 927,655,284 bytes |
| `docker create --name orbitchat-client-e2e-m0 --cap-add=SYS_ADMIN orbitchat-client-e2e:m0` then `docker start --attach orbitchat-client-e2e-m0` | PASS, 1 Electron test passed / 0 failed; hidden secure startup, preload surface, fake native file/screen/notification adapters, clean close |
| `npm run pack` | PASS; Windows x64 unpacked package created headlessly; `release/win-unpacked/OrbitChat.exe` 225,448,960 bytes, SHA-256 `25D6BCB8B7855434CC77956EEC57FD7669A280AD052734E14D7F19AADAB54162` |
| `npm audit --omit=dev --audit-level=high` and `npm audit --audit-level=high` | PASS, 0 reported vulnerabilities in each run |

Final automated assertion count: 36 passed, 0 failed (33 Vitest + 2 renderer E2E + 1 Electron E2E). The coverage report is scoped to exported/pure M0 business logic; Electron platform glue is covered by security/source assertions and container E2E rather than manufactured branch coverage.

### Artifacts inspected

- Successful responsive screenshot: `client/artifacts/screenshots/m0-foundation.png` (800×720 full page; inspected).
- Successful Electron HTML report/main log: `client/artifacts/docker-m0-success/electron-e2e/` (main log empty, clean exit; inspected).
- Coverage HTML/LCOV/summary: `client/artifacts/coverage/`.
- Preserved diagnostic artifacts: `client/artifacts/docker-m0-failure/`, `docker-m0-window-failure/`, `docker-m0-mainlog-failure/`, `docker-m0-dbus-failure/`, `docker-m0-pref-failure/`, and `docker-m0-ipc-failure/`. These captured the Electron 43 binary-cache requirement, setuid sandbox permissions, D-Bus/Xvfb startup, early page-observation ordering, runtime preference omission, and HashRouter sender-fragment defect. Each relevant context/screenshot/log was inspected before the correction.
- Artifacts are intentionally ignored by Git and remain local to this worktree.

### Docker and platform limitations

- Docker base `node:22.16.0-bookworm-slim@sha256:048ed02c5fd52e86fda6fbd2f6a76cf0d4492fd6c6fee9e2c463ed5108da0e34` was verified through Docker Hub MCP. Runtime is non-root, Xvfb 1920×1080×24, D-Bus session, C.UTF-8/UTC, deterministic Noto fonts, and a root-owned mode-4755 Chromium sandbox helper.
- The container requires `--cap-add=SYS_ADMIN` for Chromium namespace creation while keeping the sandbox enabled. It does not use `--no-sandbox`, `--privileged`, host display/audio/media/device mounts, or the Docker socket.
- Windows unpacked packaging passed on the host without running the GUI. The NSIS installer, Linux packages, signing, Windows GUI/media, Linux media, and distribution compatibility remain M5/unverified.
- No camera, microphone, screen, system audio, notification, external URL, or native host dialog was accessed during tests. M0 screen/file values were deterministic fakes.

### Installed skills and MCP use

- No external skill was installed.
- Context7 MCP supplied current official Electron, electron-builder, LiveKit client, and Playwright documentation. Docker Hub MCP verified the exact Node base tag/digest. No dynamic MCP server/profile or GitHub write was used; no Git remote/draft PR exists.
