# Client coordination

## 2026-10-10 — native 0.1.14 delivery preparation

App and updater version are 0.1.14 for the integration changes through PR #151.
Backend source/migrations already match the deployed server; no contract or DB
change is needed. Binary builds, signing and publication are separate gates and
not claimed by this preparation commit.
[Preparation Test Evidence](../../client/docs/verification/release-014-preparation.md).

## 2026-10-10 — Inline friends pages and recent reaction strip

Add friend and Requests use the main workspace, with direct Accept/Decline
controls for incoming pending requests. Search stays open after sending; delayed
refreshes cannot reopen dismissed pages. Message reactions use a compact recent
palette, Previous/Next and a smiley-plus opening the full supported list inside
the conversation. Successful additions persist recent order per account using
backward-compatible local preferences. The existing 12-reaction server contract
and release version are unchanged.

Local Linux desktop-feature workspace: 233 tests passed, 4 existing fixture tests
ignored. Strict Clippy, formatting, 4 theme checks and actual offscreen
pointer/keyboard/color regressions passed at normal and compact window sizes.
Windows, full media/GPU and package acceptance were not run. Source-only PR and
integration merge are authorized; client binary publication is outside this task.
Exact commands, source hashes, screenshots and retained earlier failures:
[Test Evidence](../../client/docs/verification/inline-friends-reactions.md).

## 2026-10-10 — Local voice and realtime latency/stability fixes

Native receive staging now retains three 10 ms decoded frames; actual owned-SFU
regression measured backlog reduction from 100 to 30 ms after a consumer stall.
Microphone monitoring uses bounded queues and timestamped 10 ms frames, reducing
the next PCM's measured age from 192.4 to 12.2 ms after a 200 ms output stall.
Realtime reuses fresh credentials, retries temporary refresh failures, observes
silence/readiness/write deadlines and cancels even with a stalled refresh or full
UI event queue. First transport retry waits 250 ms; small WebSocket writes use
TCP_NODELAY. Backend/shared contracts are unchanged.

Local Linux: 314 workspace tests passed; 11 additional owned-SFU/latency cases
passed, leaving six unrelated fixture cases not run. Actual private backend/API
call start/accept, received PCM and call end passed; strict Clippy and formatting
passed. Steady-state timing varied, so no ordinary-talk or physical latency
improvement is claimed. Public-server checks were blocked by the environment's
HTTPS proxy; Windows/physical devices and GitHub CI were not run. Changes remain
local. [Test evidence](../../client/docs/verification/voice-network-2026-10-10.md).

## 2026-10-10 — Local chat menu, search and emoji fixes

Current integration base `8a072c0`: compact message actions track the clicked
row, local Copy avoids another popup, and source text stays in an anchored panel.
Search is inline with an interactive composer; account/scope changes dismiss it.
Reaction artwork retains its colors and default WGPU text uses a pinned color
emoji face, including hearts, with Inter fallback for ordinary text. Backend and
shared contracts are unchanged. Local Linux workspace: 218 Rust tests passed,
4 platform-fixture tests ignored; strict Clippy, formatting, tooling and actual
offscreen WGPU color checks passed. Windows/media/package acceptance was not run.
GitHub CI was not invoked, as requested. Changes are local, without publication.
Structured commands, artifacts, earlier failures and renderer/platform limitations:
[test evidence](../../client/docs/verification/chat-menu-search-emoji-2026-10-10.md).

## 2026-10-09 — chat search, emoji, sounds and attachment policy 0.1.12

Grouped message actions now have nonoverlapping hit areas at the supported text
scales. The picker bundles 601 searchable, categorized color Noto SVG emoji with
pinned provenance and packaged Apache/Unicode notices. Message search debounces
typing, shows the server excerpt plus author, conversation and local time, and
reveals a result within the retained timeline. Search work is cancellable and
must not block message, realtime or call processing.

The client bundles the operator-supplied incoming-call recording as a mono48kHz
PCM WAV and a generated, faded notification chime. A separate coalescing worker
owns playback and stops ringing on dismissal, call end, account change, DND or
shutdown. All automated audio checks use synthetic outputs.

Ordinary attachments now accept zero bytes and arbitrary file types/sizes under
the backend owner's updated contract; completion still checks exact length and
SHA-256. The UI never describes unscanned files as clean. Avatar/voice validation,
authorization and technical storage/transport capacity remain. Backend rollout
requires migration20261009_0013 and explicit scanner mode disabled; the previous
API-only deployment helper cannot perform this migration.

See [the task plan](../../client/docs/plans/2026-10-09-chat-polish-012.md),
[backend evidence](../../server/docs/verification/upload-policy-012.md) and
[deployment recipe](../../server/docs/verification/upload-policy-012-deployment.md).
Final native process evidence and retained failed attempts are recorded in
`client/docs/verification/native-chat-polish-012.md`. Hosted CI and physical
peripherals are not part of this task's validation.

## 2026-10-08 — native calls, message actions and arbitrary attachments

Based on current `integration`, the native UI now distinguishes pointer from
keyboard focus, keeps message openers on the right, and integrates the supplied
five-action Slint popup with existing permissions and callbacks. All five rows
fit at 640x480, including 125% text. Unknown extensions use opaque downloads under
CR-018; the backend owner implemented the matching acceptance without relaxing
scanner, integrity, avatar/voice or authorization policy.

Local final evidence: Windows 265 passed/8 ignored, Arch 250 passed/8 ignored,
strict Clippy on both, backend 318 passed with 97.9741% coverage, real Windows
headless API/UI community creation, and actual RX 9060 XT offscreen rendering on
Arch/WSL through explicitly opted-in Mesa Dozen. Public synthetic PCM succeeded
from both Windows and Linux after the independently backed-up live RTC egress
filter repair. Physical media and hosted CI are not claimed. Eight ignored tests
per platform and all meaningful failed attempts are retained in the
[combined Test Evidence](../../client/docs/verification/native-call-message-actions.md).
Only the RTC configuration repair is deployed; client binaries and the new API
file-type acceptance require separate delivery.

## 2026-10-06 - Private self-signed native release

Operator authorized a separate private-self-signed profile for two trusted users.
Actual RSA3072/SHA256 CodeSigning-only nonexportable CNG material and protected
DPAPI Ed25519 provider live outside Git. Public CER/SPKI/pins may be committed.
Public production still requires CA trust and timestamp; private mode keeps
cryptographic signature/hash, exact per-user public trust, replay/CAS/profile
identity and rollback guards. Source/provenance precede metadata key access.
See client/docs/verification/private-self-signed-release.md for measured local
certificate/trust tests and final process evidence boundary. No backend contract
or production change; second physical host is separately NOT RUN.

## 2026-10-05 - Final native retirement and quality scope

Rust/Slint is canonical; 259 obsolete client files and18CI sections were retired
after native behavioral coverage transfer. Draft/profile/account, admin/moderation,
PTT and accessibility replacements have actual local tests. Native device/portal
implementation is separate from unexecuted physical/host acceptance. The operator
deferred only VAD#122, RTCdetail#123, preview#124 and quantitative coverage#125.
The older85%/critical100% numerical policy below is historical for React/Electron;
Rust line/branch percentages are NOT MEASURED, while every required behavior test
remains. RustSec/npm advisory audits are mandatory, not replaced by license lists.
See client/docs/verification/rust-final-coverage.md and rust-advisory-audit.md for
exact source/process evidence, remaining limitations and final repeated HEAD.
No backend contract, production, merge or hosted validation change.

## 2026-10-04 — Rust API, realtime and native multimedia

The active executable now owns HTTPS/cookies/protected sessions, WebSocket v1,
application/chat state, file transfers, GStreamer recording/playback and LiveKit
voice/video in Rust. It compiles the supplied UI rather than running the copied
Node presentation. Native C/C++ libraries are explicit dependencies. Queues,
observers, images and UI callbacks are bounded; account epochs and call intent
prevent stale/replayed results from starting devices or replacing a new session.

Headless acceptance uses the unchanged disposable backend, real MinIO/LiveKit and
synthetic media. Both Windows and Arch builds are recorded separately from actual
hardware support. The original 49-source checkpoint and owner checkout are intact.
No backend files/contracts, production settings, shared history or legacy artifacts
were changed/deleted. Reference sources and old CI remain until broader parity,
physical devices/portal, signed updates, storage and OS RAM gates pass.

See [runtime evidence](../../client/docs/verification/rust-native-runtime.md),
[media decisions](../architecture/media-playback.md) and the recorded WebM detector
request. Draft PR #121 remains aimed at integration; no automatic merge/review.

## 2026-10-03 — Rust/Slint migration checkpoint

The supplied native client is Slint + TypeScript; it contained no Rust crate.
The migration compiles the same UI with Rust under `client/native`, preserving
the original checkout and TypeScript reference sources. Shared theme tokens now
provide neutral dark, light and navy; Rust preferences persist the explicit theme,
text scale and 24h/12h choice before showing the window. Offscreen tests exercise
the actual composer, modal focus/Escape and preference callbacks without a host
window or physical media. WGPU rendering supports cross-vendor desktop drivers;
actual AMD/Intel results are recorded separately from compiled capabilities.

Windows and Arch build/package jobs extend the existing client workflow. Legacy
client and backend CI remain while feature parity is incomplete. No backend
contract or production change is made. Authentication, realtime, media, updater
and legacy removal remain migration work; the new binaries are development
checkpoints. See [plan](../migration/slint-rust-plan.md) and
[structured evidence](../../client/docs/verification/slint-rust-migration.md).

## 2026-09-30 — DDNS production endpoints

The production API remains `https://ghostdrive.zapto.org/api/v1/`, with realtime derived at
`wss://ghostdrive.zapto.org/api/v1/realtime`. The production Electron CSP additionally allows only
the selected LiveKit origin `wss://ghostdrive.zapto.org:9447` and S3 origin
`https://ghostdrive.zapto.org:9443`; staging API overrides do not inherit these production
origins. These are deployment configuration changes only; no backend contract changed. Public
acceptance remains blocked pending manual host/router configuration and external probes.

## 2026-09-29 - Issues #64-#67

The existing LiveKit diagnostics subsystem now maps synthetic RTCStats into the canonical
`MediaDiagnostics` model, polls only while the active-call panel is mounted, and renders unknown
values as unavailable. Channel domain mapping carries `kind`, nullable `categoryId`, and global
`position`; grouped sidebar state is device-local, while mutations and realtime reconciliation use
the existing channel API/events. Keyboard controls complement native drag/drop and failed moves do
not leave optimistic order behind.

Role editing uses generated `ROLE_PERMISSION_REGISTRY` bits from the shared
`contracts/permissions.json` contract, list/update role APIs, membership role IDs, and the new
`manage_roles` capability projection in OpenAPI `0.8.0`. Drafts save explicitly;
managed/hierarchy roles are read-only, high-impact permission warnings are textual,
and `role.updated` reloads canonical state. No `ATTACH_FILES` bit was added. See
[the #64-#67 acceptance and Test Evidence report](../../client/docs/verification/issues-64-67.md).

## 2026-09-29 - desktop lifecycle issues #52-#54 and push-to-talk #63

The existing desktop work now has regression coverage for close-to-tray lifecycle
gating, acknowledged microphone release before hiding, explicit quit cleanup,
persistent safe preferences, and state-aware tray actions. PTT remains fail
closed and releases idempotently on key-up, document/native blur, mute, and
cleanup; native Electron blur crosses only the validated empty-payload preload
subscription. The audio visual test now selects its receiver sink explicitly,
so it is independent of the prior device-removal test's PulseAudio default. No
backend contract changed. See the
[acceptance and structured Test Evidence](../../client/docs/verification/issues-52-54-63.md)
for local results, failed-run diagnosis, artifacts, and Windows/Linux/CI limits.
Follow-up evidence verifies notification mute/mode restoration across two clean
Electron processes, production Windows/Linux Tray/Menu adapter wiring and
fallback, and packaged tray-icon resources in Windows/Linux outputs. Native OS
tray display, keyboard traversal, screen-reader interaction, physical-device
acceptance, and Actions execution for the updated report commit remain NOT RUN.
Issue #63 behavior and its checklist are unchanged.

## 2026-09-28 - moderation issues #72-#75

Added per-text-channel slowmode settings and server-relative send countdowns,
protected server audit and active-ban dialogs with filters/pagination, unban
confirmation, and optional reasons for applicable moderation actions. A 429
does not consume a draft or leave a retryable failed message; stale list pages
are discarded when filters change. See [task evidence](issues-72-75.md) and
CR-014 for the backend contract, headless Windows/Linux outcomes and CI limits.

## 2026-09-27 - microphone issues #59-#62

Added live microphone level and sensitivity feedback, supported noise
suppression/echo cancellation controls, account-scoped persistence, effective
capture verification and truthful rollback. The client-owned
[acceptance and structured Test Evidence](../../client/docs/verification/issues-59-62.md)
records real-media Linux results, a failed teardown attempt, local regressions,
and explicit Windows/CI limitations. No backend contract changes are requested.

## 2026-09-26 - notification issues #48-#51

Added device-local per-account notification policies, private native notifications
with validated exact-message activation, aggregate OS/in-app unread badges, and
distinct direct-mention state. Existing backend unread/mute APIs remain unchanged.
See [acceptance and structured Test Evidence](notifications-48-51.md) for precedence,
IPC details, local Windows/Linux verification and explicit platform/CI limitations.

## 2026-09-08 — native Arch package and Wayland

Added a real zstd pacman target, standalone dist:arch command, independent Arch CI
gate, installed-package native Wayland/X11 lifecycle, and Wayland startup fix.
No backend contract changes. See [the structured verification report](arch-wayland.md)
for the final artifact/hash, exact executed tests, original failures and remaining
portal/media/Windows-installer limitations.

## 2026-07-13 — implementation kickoff

### Current state

- Branch/worktree: `agent/client` in `I:\\OrbitChat-client` (verified clean before changes).
- Bootstrap commit: `959fbe0`.
- Backend coordination contains no published implementation or contract readiness notes yet.
- The shared OpenAPI document currently defines only liveness/readiness and a minimal access-token response. The realtime contract defines only the version-1 envelope.
- Development proceeds against portable TypeScript domain types plus deterministic mock adapters. No mock-only endpoint or event will be represented as backend-complete.

### Milestones

| Milestone | Planned client scope                                                                                                   | Initial status |
| --------- | ---------------------------------------------------------------------------------------------------------------------- | -------------- |
| M0        | Secure Electron main/preload/renderer boundary, design system, routing, adapters, validation, test tooling, Docker E2E | In progress    |
| M1        | Authentication, session restoration, relationships, profiles, settings                                                 | Planned        |
| M2        | Servers, channels, virtualized messaging, typed realtime/reconnect                                                     | Planned        |
| M3        | Attachments, native dialog boundaries, upload queue, voice messages                                                    | Planned        |
| M4        | Lazy LiveKit media adapter, device UI, video, screen share, synthetic color fixture                                    | Planned        |
| M5        | Accessibility/performance hardening, CI, Windows/Linux packaging and final handoff                                     | Planned        |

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

| Command                                                                                                                                         | Result                                                                                                                                                                                    |
| ----------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `npm run format:check`                                                                                                                          | PASS, 0 formatting findings                                                                                                                                                               |
| `npm run lint`                                                                                                                                  | PASS, 0 ESLint errors/warnings                                                                                                                                                            |
| `npm run typecheck`                                                                                                                             | PASS, renderer and Electron TypeScript projects exited 0                                                                                                                                  |
| `npm run test:coverage`                                                                                                                         | PASS, 6 files / 33 tests passed, 0 failed; statements 91/91, branches 47/47, functions 42/42, lines 81/81 (100% measured M0 business logic)                                               |
| `npm run test:e2e:renderer`                                                                                                                     | PASS, 2 passed / 0 failed in headless Chromium; responsive render, console cleanliness, keyboard focus, reduced motion                                                                    |
| `docker build --file Dockerfile.e2e --tag orbitchat-client-e2e:m0 .`                                                                            | PASS; image ID `sha256:29e92e4dbc52df76b0031cbdd419d01b55bcb8d32adf8d11185e72dc6003eddb`, 927,655,284 bytes                                                                               |
| `docker create --name orbitchat-client-e2e-m0 --cap-add=SYS_ADMIN orbitchat-client-e2e:m0` then `docker start --attach orbitchat-client-e2e-m0` | PASS, 1 Electron test passed / 0 failed; hidden secure startup, preload surface, fake native file/screen/notification adapters, clean close                                               |
| `npm run pack`                                                                                                                                  | PASS; Windows x64 unpacked package created headlessly; `release/win-unpacked/OrbitChat.exe` 225,448,960 bytes, SHA-256 `25D6BCB8B7855434CC77956EEC57FD7669A280AD052734E14D7F19AADAB54162` |
| `npm audit --omit=dev --audit-level=high` and `npm audit --audit-level=high`                                                                    | PASS, 0 reported vulnerabilities in each run                                                                                                                                              |

Final automated assertion count: 36 passed, 0 failed (33 Vitest + 2 renderer E2E + 1 Electron E2E). The coverage report is scoped to exported/pure M0 business logic; Electron platform glue is covered by security/source assertions and container E2E rather than manufactured branch coverage.

### Artifacts inspected

- Successful responsive screenshot: `client/artifacts/screenshots/m0-foundation.png` (800×720 full page; inspected).
- Successful Electron HTML report/main log: `client/artifacts/docker-m0-success/electron-e2e/` (main log empty, clean exit; inspected).
- Coverage HTML/LCOV/summary: `client/artifacts/coverage/`.
- Preserved diagnostic artifacts: `client/artifacts/docker-m0-failure/`, `docker-m0-window-failure/`, `docker-m0-mainlog-failure/`, `docker-m0-dbus-failure/`, `docker-m0-pref-failure/`, and `docker-m0-ipc-failure/`. These captured the Electron 43 binary-cache requirement, setuid sandbox permissions, D-Bus/Xvfb startup, early page-observation ordering, runtime preference omission, and HashRouter sender-fragment defect. Each relevant context/screenshot/log was inspected before the correction.
- Artifacts are intentionally ignored by Git and remain local to this worktree.

### Docker and platform limitations

- Docker base `node:22.16.0-bookworm-slim@sha256:048ed02c5fd52e86fda6fbd2f6a76cf0d4492fd6c6fee9e2c463ed5108da0e34` was verified through Docker Hub MCP. Runtime is non-root, Xvfb 1920×1080×24, D-Bus session, C.UTF-8/UTC, deterministic Noto fonts, and a root-owned mode-4755 Chromium sandbox helper.
- The M0 run used `--cap-add=SYS_ADMIN` while the sandbox setup was being established. The final M5 image passed the same hidden Electron flow without that capability, so it has been removed from the documented command and CI. No run uses `--no-sandbox`, `--privileged`, host display/audio/media/device mounts, or the Docker socket.
- Windows unpacked packaging passed on the host without running the GUI. The NSIS installer, Linux packages, signing, Windows GUI/media, Linux media, and distribution compatibility remain M5/unverified.
- No camera, microphone, screen, system audio, notification, external URL, or native host dialog was accessed during tests. M0 screen/file values were deterministic fakes.

### Installed skills and MCP use

- No external skill was installed.
- Context7 MCP supplied current official Electron, electron-builder, LiveKit client, and Playwright documentation. Docker Hub MCP verified the exact Node base tag/digest. No dynamic MCP server/profile or GitHub write was used; no Git remote/draft PR exists.

## M1–M5 — mock-first desktop MVP and release preparation (2026-07-13)

### Milestone status and commits

- Implementation commit: `a7bdf03974486aaa8c421efdf6c0cc425130f125` (`feat(client): deliver mock-first desktop MVP`).
- Verification/CI commit: `a347c3af456ed593197a009583f8521cfb34020b` (`test(client): cover desktop workflows and release gates`).
- Performance commit: `8d1b078b15581d699e026d2a95393a8d3d70e3e5` (`perf(client): lazy-load settings and media routes`).
- M1, M2, and M3 client behavior is complete against typed deterministic adapters. Real backend integration remains blocked by CR-001 through CR-005 and CR-007 through CR-009.
- M4 production LiveKit/media-device code, device lifecycle, screen-source boundary, and video-only fallback are implemented and unit-tested. A real room, real devices, Windows loopback audio, and physical-compositor capture were not executed; CR-006 remains open.
- M5 local quality, accessibility automation, performance measurement, Windows package build, Linux container package build, and isolated Electron E2E are complete. Remote GitHub Actions, signing, and dedicated-VM GUI/media validation remain unexecuted.
- Android remains deferred. Portable domain, validation, realtime, and adapter contracts have no React DOM/Electron imports; Electron and LiveKit platform glue is isolated.

### Completed screens and behavior

All 30 planned screen/state surfaces exist in the deterministic client: startup/recovery; login; registration; friends; incoming requests; outgoing requests; user search; direct conversation; server list; server creation; invitation join; channel list; text channel; voice lobby/channel; video grid; screen-share focus; profile popover; member panel; message context menu; upload queue; voice recorder; connection-loss state; reconnection state; account/profile settings; appearance; accessibility; audio; video; notifications; and about/version.

Messaging includes bounded virtual rendering, cursor-style older-history insertion with scroll anchoring, jump-to-latest/unread/date grouping, replies, reactions, mentions, edited/deleted states, attachment/audio tiles, optimistic nonce reconciliation, failed retry, copy/edit/delete actions, throttled typing, drag/drop and paste images, upload cancellation/retry, and deterministic voice recording/preview/playback. The typed realtime client validates envelope versions, tracks sequence/stream state, suppresses duplicate event IDs, requests resync on gaps, uses bounded exponential reconnect with jitter, supports cancellation/clean close, and does not log credentials.

The media UI includes join/leave, mute, deafen, camera publication state, participant/quality/active-speaker states, device selection, browser microphone meter and camera preview boundaries, lazy LiveKit loading, track attachment/disposal, source-selected screen sharing, quality/frame-rate choices, focus mode, and truthful system-audio state. The deterministic adapters simulate latency, injected failure, permission denial, reconnect, duplicate events, fake devices, and color bars without touching host devices.

### Design, accessibility, and performance

- Original quiet-orbital visual system: calm ink/mineral dark default, light mode, four accents, consistent radii/spacing/type tokens, restrained surface depth, status shapes plus labels, and no copied branding/artwork/layout measurements.
- Responsive rail/sidebar/workspace/member composition supports 720×560 minimum window sizing, high-DPI scaling through relative tokens, a narrow keyboard-operated sidebar drawer, and text scaling from 90% to 120%.
- Semantic controls/landmarks, labeled status/media actions, visible high-contrast focus, focus trapping/restoration for dialogs and popovers, live-region connection announcements, non-color status cues, accessible upload/recording progress, OS and in-app reduced motion, and extra-contrast mode are implemented. Axe automation and keyboard E2E passed; a real screen reader was not executed.
- Message and member lists are virtualized; media, calls, settings, conversations, and friends are route-lazy; stale requests/recording streams/tracks are cancelled or disposed; realtime avoids polling. The final default renderer JavaScript is 418.26 kB minified / 134.09 kB gzip plus 56.45 kB / 10.95 kB gzip CSS. React is the largest default chunk at 231.99 kB / 74.24 kB gzip; the initial workspace route is 23.05 kB / 6.84 kB gzip, settings 17.40 kB / 5.55 kB gzip, and call UI 13.74 kB / 4.33 kB gzip. The optional lazy LiveKit chunk is 507.94 kB / 131.97 kB gzip and absent from the default build. Real-device CPU/memory/startup profiling remains unexecuted.

### Electron security and native boundaries

- `contextIsolation: true`, `nodeIntegration: false`, renderer `sandbox: true`, `webSecurity: true`, insecure mixed content disabled, production/test devtools disabled, packaged remote-debugging arguments rejected, and a restrictive CSP without `unsafe-eval` or `unsafe-inline` script.
- Navigation/new-window/webview creation is denied unless an HTTPS external URL matches the explicit allowlist; even allowed external links are opened only by the main-process adapter and are suppressed in test mode.
- Every IPC request is Zod-validated and sender/main-frame checked. The frozen preload surface exposes ten named operations only and never exposes `ipcRenderer`, a generic invoke/send primitive, paths, filesystem APIs, or refresh-token plaintext.
- Persistent refresh material is encrypted with Electron `safeStorage` and persisted by the main process. Renderer access is limited to status/store/clear semantics.
- File selection returns opaque, expiring handles; bounded chunks cross IPC; save names/bytes are validated; downloads never auto-open or execute. Screen selections are source-validated, bound to the requesting webContents, expire after 30 seconds, and require a trusted main frame plus user gesture.
- Test mode creates `show:false` windows and never calls `show()`, suppresses notifications/external URLs, uses fake dialogs/files/screen sources/devices, disables sounds/updater UI, and closes the Electron process cleanly.

### Final exact verification ledger

The following final commands exited 0 from `client/`. Playwright/Electron commands used `CI=1`, `ELECTRON_TEST_MODE=1`, and `PLAYWRIGHT_HTML_OPEN=never`.

| Command                                                                                                                            | Final result                                                                                                 |
| ---------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------ |
| `npm run format:check`                                                                                                             | PASS; all tracked client files matched Prettier                                                              |
| `npm run lint`                                                                                                                     | PASS; 0 ESLint errors or warnings                                                                            |
| `npm run typecheck`                                                                                                                | PASS; renderer and Electron TypeScript projects                                                              |
| `npm audit --audit-level=high`                                                                                                     | PASS; 0 vulnerabilities reported                                                                             |
| `npm run test:unit`                                                                                                                | PASS; 6 files, 44 passed, 0 failed                                                                           |
| `npm run test:component`                                                                                                           | PASS; 2 files, 8 passed, 0 failed                                                                            |
| `npm run test:a11y`                                                                                                                | PASS; 2 files, 4 passed, 0 failed                                                                            |
| `npm run test:security`                                                                                                            | PASS; 3 files, 26 passed, 0 failed                                                                           |
| `npm run test:coverage`                                                                                                            | PASS; 13 files, 82 passed, 0 failed                                                                          |
| `npm run test:e2e:renderer`                                                                                                        | PASS; 5 passed, 0 failed in headless Chromium (7.1 s)                                                        |
| `npm run build`                                                                                                                    | PASS; default production renderer/main/preload build                                                         |
| `$env:VITE_MEDIA_ADAPTER='livekit'; npm run build:renderer`                                                                        | PASS; real media adapter and lazy LiveKit chunk built; Vite reported the expected >500 kB lazy-chunk warning |
| `npm run dist:win`                                                                                                                 | PASS; unsigned Windows x64 NSIS installer plus unpacked ASAR produced (49.5 s)                               |
| `npm run dist:linux` in `orbitchat-client-e2e:m5g`                                                                                 | PASS; AppImage and deb produced; metadata, ASAR, desktop entry, and checksums inspected                      |
| `docker create --name orbitchat-client-e2e-final orbitchat-client-e2e:m5g` then `docker start --attach orbitchat-client-e2e-final` | PASS; 1 Electron E2E passed, 0 failed in Xvfb (30.1 s), without extra capability                             |

The distinct final automated assertion count is 88 passed / 0 failed: 82 Vitest assertions, 5 renderer E2E workflows, and 1 Electron E2E workflow. Coverage is statements 96.17% (1082/1125), branches 88.83% (565/636), functions 96.67% (320/331), and lines 98.37% (971/987). Focused sequence/deduplication, reconnect timing, optimistic reconciliation, shared IPC validation, token vault, and shared validation modules each have 100% branch coverage. Platform-specific browser/Electron glue is verified by focused source/security tests and hidden process E2E rather than artificial branch coverage.

### Package and artifact evidence

- Windows: `client/release/OrbitChat-0.1.0-win-x64.exe`, 105,741,639 bytes, SHA-256 `67233206DC5520FE9DD347889F57E65CE97F4232465F1671DA7D0995A6ED00BE`; Authenticode status `NotSigned`; unpacked executable and `resources/app.asar` present. The artifact was never launched.
- Linux: `client/artifacts/linux-package-final-20260713/OrbitChat-0.1.0-linux-x86_64.AppImage`, 128,034,681 bytes, SHA-256 `c1f0dccd8db372b3a34d8d72b0519a7791c27ce76290e7243b931f5b850b0e29`; deb 104,612,648 bytes, SHA-256 `2bcb0d7f29c342e63bf3d2aa229ae8d0a0165ac6668ea1de6dc62d58216862b1`. The AppImage extracted with `Exec=AppRun %U`, no unconditional `--no-sandbox`, ASAR present; deb metadata/content passed inspection.
- Final Electron evidence: `client/artifacts/docker-electron-final-20260713/electron-e2e/`; Docker image `sha256:82d6e29edb326f2982d8f34890bac1137499f2a68a8a7ad3a36350f6b152435b`, 933,891,985 bytes.
- Successful screen captures: `client/artifacts/screenshots/m1-friends.png`, `m2-direct-message.png`, `m2-text-channel.png`, `m4-call-grid.png`, `m5-appearance-light.png`, and `m5-narrow-desktop.png`; each was visually inspected.
- Final color evidence: `screen-source-color-bars.png` and `screen-received-color-bars.png` under the final Electron result directory. Both were visually inspected; dimensions and seven representative regions passed automated tolerance checks, with no blank/black-only frame, obvious RGB swap, or grayscale conversion.
- Coverage/report paths: `client/artifacts/coverage/`, `client/artifacts/renderer-e2e/report/`, and the final Electron `report/`. Successful runs retain screenshots/reports but not traces under the configured failure-only trace policy. The inspected initial color-regression trace is at `client/artifacts/docker-electron-m5-20260713/electron-e2e/results/secure-startup-starts-a-hi-5fe79-terministic-native-adapters/trace.zip`.
- Preserved inspected diagnostics include the initial renderer switch/narrow-layout failures; the color-bar CSS regression in `docker-electron-m5-20260713`; and Linux package metadata, `xz`, and `ar` failures in `linux-package-failed-20260713`, `linux-package-xz-failed-20260713`, and `linux-package-ar-failed-20260713`. All corresponding causes were corrected before the final runs.

### Platform, contract, and delivery limitations

- Verified Linux GUI execution is Debian 12 container + Xvfb only. The AppImage/deb were structurally inspected, not launched on a physical distro. Ubuntu 24.04 is configured in CI but has not executed remotely. No broad distribution claim is made.
- Windows packaging passed; Windows GUI, notifications, dialogs, camera, microphone, screen capture, loopback/system audio, installer UI, Start-menu entry, and uninstaller were not executed. The package is unsigned.
- X11 evidence is synthetic Xvfb only. Wayland and PipeWire were not mounted or executed. Linux system audio is intentionally unavailable and shares video only. Windows audio loopback is implemented but unverified and is never shown active unless an audio track is actually published.
- LiveKit room state/track publication/disposal and browser device services passed deterministic driver/unit tests, and the production adapter built. No real LiveKit service or remote track, camera, microphone, or device disappearance scenario was executed.
- This statement was true at the M5 handoff commit. The later integration merge supplies backend M1–M3 contracts for CR-001–CR-004 and CR-007–CR-009; see the post-merge checkpoint below. CR-005 uploads and CR-006 media authorization remain open.
- CI jobs are committed and required failures propagate, but GitHub Actions has not run. There is no Git remote, draft PR, or authorization/path to push; no PR was inspected or updated.
- AppImage uses static toolset `1.0.3` and does not force-disable Chromium sandboxing. Runtime sandbox support still depends on target-kernel user namespaces.
- No external skills were installed. Context7 MCP was used for current Electron/electron-builder/LiveKit/Playwright guidance, Docker Hub MCP verified the pinned Node base, and official electron-builder web documentation verified the static AppImage toolset. GitHub and Playwright MCP were not used; reproducible Playwright CLI suites supplied the test evidence.

The client branch is ready for review as a deterministic desktop MVP and integration scaffold, but the full product definition of done is not met until real adapters/cross-service acceptance, uploads, media authorization, a real LiveKit environment, remote CI, signing, and dedicated Windows/Linux real-device checks above are completed.

## Post-handoff integration merge — 2026-07-13

- Merged `integration` commit `30eb91d151766ffcf70f161e75f6d6e8ee55fc55` into `agent/client` in merge commit `e029364b7f9d149a223c4746148a7ecff210aaf5` using Git's `ort` strategy. There were no conflicts and no client-owned source file changed in the merge.
- The merge added OpenAPI `0.4.0`, canonical version-1 realtime client/error/envelope schemas, and backend M1–M3 implementation/coordination. CR-001–CR-004 and CR-007–CR-009 are now substantially answered, subject to the endpoint/event mappings recorded in `client-contract-requests.md`; CR-005 uploads and CR-006 media tokens remain open.
- The renderer still selects deterministic domain/realtime adapters by default. No real HTTP/WebSocket adapter or cross-service client E2E was added or claimed by this synchronization step.
- Integration coordination marks its M3 checkpoint unstable because an intermittent asyncpg connection-lifecycle teardown error made targeted backend acceptance runs non-deterministically exit `1`, despite later full suites passing. Client real-adapter acceptance should wait for a stable integration checkpoint or explicitly reproduce and account for that defect.

### Post-merge client verification

All commands ran after the merge and exited `0`:

| Command                                                        | Result                                                                                         |
| -------------------------------------------------------------- | ---------------------------------------------------------------------------------------------- |
| `npm run format:check`                                         | PASS                                                                                           |
| `npm run lint`                                                 | PASS, 0 warnings/errors                                                                        |
| `npm run typecheck`                                            | PASS                                                                                           |
| `npm run test:unit`                                            | PASS, 44 passed / 0 failed                                                                     |
| `npm run test:component`                                       | PASS, 8 passed / 0 failed                                                                      |
| `npm run test:a11y`                                            | PASS, 4 passed / 0 failed                                                                      |
| `npm run test:security`                                        | PASS, 26 passed / 0 failed                                                                     |
| `npm run test:coverage`                                        | PASS, 82 passed / 0 failed; statements 96.17%, branches 88.83%, functions 96.67%, lines 98.37% |
| `npm run test:e2e:renderer` with required headless environment | PASS, 5 passed / 0 failed in 6.5 s                                                             |

The merge and verification left the worktree clean before this documentation reconciliation. Hidden Electron/package tests were not repeated because the merge changed only backend, contracts, root Compose, and shared coordination files; their pre-merge client-code evidence remains applicable.

## 2026-07-13 — release security, signing, and package lifecycle stabilization

> Security correction (2026-08-01): the manual `sign_windows` design below was unsafe because a
> dispatchable ref's npm scripts received Authenticode secrets. It has been replaced by a dedicated
> trusted-ref workflow: an unprivileged unsigned build feeds a manifest-bound artifact to a
> reviewer-gated `release-signing` Environment job with no checkout or repository script execution.
> See `docs/RELEASE_PROCESS.md`; the historical description below is not current guidance.

- The Linux Electron image moved from pinned Node 22.23.1/Debian 12 to pinned Debian 13. The app is
  built before global npm is removed, and Playwright is invoked directly with Node. The unused
  optional Squirrel/WiX target is also removed; OrbitChat packages Windows only with NSIS.
- A clean Docker Scout 1.22.0 scan improved from 1 critical/17 high findings to 1 critical/2 high.
  The 15 cleared highs were the Debian 12 Xorg/NSS set, global npm sigstore/picomatch, and unused
  WiX files. Final image `7a5d06e72af0…` retains only Debian Perl CVE-2026-12087,
  CVE-2026-48959, and CVE-2026-48962 in layer `sha256:3edb2192497a…`; Scout reports no fixed
  Debian version. They remain unwaived release blockers.
- The Windows workflow now has an explicit manual `sign_windows` input. Normal push/PR/manual runs
  build unsigned; only a manually requested path receives protected `WIN_CSC_LINK` and
  `WIN_CSC_KEY_PASSWORD` secrets, uses `forceCodeSigning`, and requires a valid Authenticode
  result. Missing credentials fail without printing them. No certificate/key/password was created
  or committed.
- Shared package verification now requires non-empty `LICENSE` and `THIRD_PARTY_NOTICES.md` beside
  the ASAR. Windows and Linux workflows exercise package structure plus silent install/uninstall;
  the Linux checks also extract AppImage/deb notices.

Local commands and results on the final client changes:

| Command                                                 | Result                                                                                                     |
| ------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------- |
| locked install, contracts, Prettier, ESLint, TypeScript | PASS                                                                                                       |
| unit/component/accessibility/security suites            | PASS: 50/8/4/26                                                                                            |
| package regression tests                                | PASS: 4/4                                                                                                  |
| coverage                                                | PASS: 88 tests; 94.24% statements, 85.08% branches, 95.20% functions, 96.71% lines                         |
| renderer E2E                                            | PASS: 5/5                                                                                                  |
| final hardened Electron/Xvfb E2E                        | PASS: 1/1 in 30.4 seconds                                                                                  |
| unsigned Windows NSIS                                   | PASS: 106,244,373-byte `.exe`, `NotSigned`, silent custom-path install/uninstall, packaged notices present |
| Linux AppImage/deb                                      | PASS: real non-empty packages, extraction/content checks, notice checks, deb install/remove lifecycle      |
| npm audit at high threshold                             | PASS: 0 vulnerabilities                                                                                    |

The signed path was not run because no production certificate was supplied. SmartScreen,
installer UI, real devices/media, Windows system audio, Wayland/PipeWire, screen readers, and
physical-machine install/upgrade/uninstall remain manual blockers; no claim above resolves them.

Remote run `29285914772` confirmed that electron-builder installs the Debian desktop entry as
`/usr/share/applications/OrbitChat.desktop` (preserving the product-name case). The lifecycle gate
now verifies that exact packaged file, rejects an unconditional `--no-sandbox` flag, and confirms
that the desktop entry, executable alternative, and installed application executable are removed.

## 2026-07-13 — Windows NSIS nested-output correction

Run `29280513961`, job `86920268678`, reached `makensis` but failed with `Can't open output file`
for `dist/windows/OrbitChat-Setup-0.1.0-rc.0.exe`. Windows NSIS now writes the installer to the flat
electron-builder output directory before a tested staging step moves it into `dist/windows`; signing,
verification, smoke-test, checksum, and upload paths remain unchanged. Preparation also removes a
stale flat installer before a retry.

Local headless validation passed: `npm run format:check`, `npm run lint`, `npm run typecheck`,
`npm test` (88/88), `npm run test:packaging` (5/5), and `npm run build`. The Windows-only NSIS
compile and silent install/uninstall remain for the GitHub-hosted `windows-2022` job.

## 2026-07-14 — post-audit documentation reconciliation

Statements in the kickoff and M0–M5 sections describing deterministic mocks as the default
transport, contract gaps blocking all real-adapter work, and the pre-reconciliation WebSocket
protocol are historical and superseded. Current state: the renderer defaults to real services
(`service-mode.ts` resolves `real` unless tests or an explicit non-production `VITE_SERVICE_MODE=mock`
override it, and mock services throw in production builds); CR-001–CR-009 are answered by OpenAPI
0.7.0 and realtime v1; the realtime adapter uses the contracted token-subprotocol/`?after=N`/`op`
command transport. This checkpoint also removed the pre-filled `ada`/`orbit-demo` demo credentials
from the production `AuthScreen`; deterministic mock credentials remain test-only, and the affected
component/accessibility/renderer-E2E tests now type credentials explicitly. Verified headless:
`npm run format:check`, `npm run lint`, `npm run typecheck`, `npm run test:unit` (50/50),
`npm run test:component` (8/8), `npm run test:a11y` (4/4), `npm run test:security` (26/26), and
`npm run test:e2e:renderer` (5/5) all exited 0 on 2026-07-14.

## 2026-09-08 — Issues #15–#18 incorporated into integration

The verified desktop testing, machine-evidence and disposable Linux environment
implementation is incorporated directly into integration, including the production
registration/realtime/server/call/avatar dependencies exercised by its two-account
scenario. Existing integration history and local unrelated edits were preserved.
See [the integration report](integration-issues-15-18.md) for the explicit transferred
file list, source-identity check, rerun tests and structured evidence. #15, #16, #17
and #18 remain PARTIAL; live CI/enforcement and actual GPU execution are not claimed.

## 2026-09-09 — Issues #37–#41

The dedicated `feat/issues-37-41` task branch extends the existing message and
media paths. Owner worktrees are unchanged. See [the task evidence report](issues-37-41.md)
for commands, acceptance status, platform coverage and remaining limitations.

## Issue 37 installed acceptance and CI follow-up

Two installed clients now use native input and passive isolated observations; production permissions and packaged CDP prohibition remain unchanged. The existing Arch CI job runs real start/frames/stop/cancel and service-failure cases. See [issue-37-completion.md](issue-37-completion.md) for evidence and CI status.

## 2026-09-28 — Issues #68–#71

Server moderation (kick, ban, timeout, moderator message deletion) extends the permission
evaluator, membership and message paths; see [the task evidence report](issues-68-71.md) and CR-013.

## 2026-09-28 — Issues #42, #47, #76, #77

Reply references and pinned-message results share a history-reveal path that loads older pages and
focuses/highlights available targets. Message search supports attachment-only queries with bounded
filename/kind summaries. The client exposes channel and DM pinned-message panels and pin actions
against the new scope-authorized API and `message.pin_updated` realtime contract. Drafts are
persistent, device-local, account/scope keyed `localStorage` data, limited to 4,000 characters,
100 scopes per account and 8 accounts; plaintext-at-rest is an explicit MVP decision. No draft is
server-synced, logged, telemetered, or sent as typing payload. See the [acceptance and structured
Test Evidence](../../client/docs/verification/issues-42-47-76-77.md) for local platform results,
corrected failures, and remaining CI/device limitations.

## 2026-09-29 — Issue #78

The client now verifies signed update manifests and staged artifact hashes, exposes updater state
through typed main-owned IPC, and supports controlled NSIS restart or explicit Linux package
handoff. NSIS signature configuration fails closed, unsigned feed metadata cannot request elevation,
and a per-profile single-instance lock protects active staging cleanup. Update sources and trusted
public keys are build-time settings and remain disabled by default. See the
[issue #78 verification report](../../client/docs/verification/issue-78-updater.md) for key rotation,
Windows/Linux local evidence, and hosted CI limitations.

## 2026-09-30 — DDNS production client and deployment handoff

The production renderer defaults to the DDNS HTTPS API, derives WSS realtime, keeps dev/test on
loopback, and uses a secure `orbitchat://app` origin. A hidden production-renderer smoke verified
the actual login URL and origin against a local fixture. The public host currently returns a Caddy
MCP gateway response rather than OrbitChat; backend refresh-cookie/CORS and public LiveKit/storage
endpoints remain unresolved. Automatic port/firewall management is not implemented in this
client-owned branch; no router or host firewall was changed. See [CR-015](client-contract-requests.md)
and the [DDNS verification report](../../client/docs/verification/ddns-production-endpoint.md).

## 2026-10-04 — PR #121 native CI repair

CI-only continuation, with no new product features or backend/production changes.
Native Windows/Arch process checks and artifact publication now have distinct
required gates. Four obsolete NSIS/AppImage/deb package/install jobs were replaced
after actual native local lifecycle checks. Remaining broader legacy
accessibility/updater/device/Wayland/security coverage is retained.
The test-only MinIO image is built from the official SHA-256-verified historical
release; root Compose remains unchanged. See
[the runtime/CI report](../../client/docs/verification/rust-native-runtime.md) and
[the complete legacy mapping](../../client/docs/verification/rust-ci-legacy-map.md).
PR #121 remains draft while final hosted results/publication/parity are incomplete.

## 2026-10-04 — PR #121 switches to local validation

The latest user instruction replaces the hosted final-matrix execution step with
local Windows and Arch/Docker validation. Reuse existing native/service scripts,
preserve earlier generated packages and reports, and keep artifact publication
outside local PASS/FAIL. No workflow dispatch or retry, production operation,
contract change, feature work or further legacy removal is part of this step.
See [local commands and evidence](../../client/docs/verification/rust-local-validation.md).
PR #121 remains draft; broader legacy parity gaps still apply.

## 2026-10-05 — Native release/updater continuation

User explicitly authorized production release tooling and conditional PR121 merge
to integration, replacing the earlier no-merge/draft instruction. Production
credentials are unavailable; all builds/tests remain local. No backend contract,
production service, router, firewall or Caddy change. Native transactions now
serialize installations and require actual restarted app readiness before Complete;
Windows has startup recovery and Arch uses authenticated polkit/pacman handoff.
The existing signing boundary now feeds the canonical local signed metadata/atomic
publication operation. See [release operations/evidence](../../client/docs/verification/rust-production-release.md).

## 2026-10-06 — Windows native Setup

The native Windows installer uses Inno Setup over the canonical signed runtime
ZIP. The per-user root has sibling `runtime` and `uninstall` directories; the
existing updater continues to replace only `runtime`. One signed helper owns
installer preflight/current-marker cleanup. Existing AppData profiles are outside
the managed installation. No backend contract, production server/feed, Caddy or
database change is part of this task. See the
[installation guide](../../client/docs/verification/windows-installation.md) and
[independent review](../../client/docs/verification/windows-installer-review.md).

## 2026-10-07 — Native settings and desktop layout

The user requested full-page categorized settings and real media controls, plus
removal of both locally installed Windows clients. Both registered uninstallers
completed successfully; profiles and historical release files were retained.
Settings now configure application-owned PCM input/output gain, actual device
choices, camera/screen profiles, codecs, Opus bitrate and incoming video layers.
Profile edits use existing API contracts; registration explains the existing
12-character password requirement. No backend contract or production change.
The user deferred code tests until the final phase; development used actual
headless Slint renders. See [behavior](../../client/docs/NATIVE_SETTINGS.md) and
[local evidence](../../client/docs/verification/native-settings-redesign.md).


## 2026-10-07 — Media device repair and 0.1.2 handoff

Mic choices exclude render loopback/monitor endpoints using provider metadata.
Local monitor output negotiates independently from its PCM meter; pending device
selection cannot race mic start, and accepted selections remain durable across
preview invalidation/restart. Native AV1 roundtrips pass alongside VP8/H264/VP9;
H265 is labelled unavailable where absent. Screen sharing adds manual video max
bitrate and actual call Opus bitrate choices. No backend contract changes.

The client/helper version is 0.1.2 for updater monotonicity. Operator handoff uses
existing signing authority plus a static Linux verifier and an explicit, default
dry-run activation script with CAS/signatures/hashes and preserved rollback.
No production deployment is authorized. See
[local evidence](../../client/docs/verification/media-controls-012.md).

## 2026-10-07 — Update progress, explicit restart and Windows directory lock

The user reported repeated 0.1.2 offers after restart. Read-only local diagnosis
found the installed runtime still at 0.1.1 and two rolled-back transactions with
failure at MovingOld. The old Inno shortcut's runtime working directory was
inherited by the independent updater; earlier acceptance launched outside that
directory. Version 0.1.3 selects safe helper/shortcut working directories and
tests the installed-directory launch case.

About reports the compiled running version and OrbitChat copyright. Download
progress counts actual bytes; Install prepares a verified transaction while the
application stays open. Restart now is a separate explicit commit after the last
active-work guard. Cancel/EOF before commit stops only the gated owned worker;
post-commit reply loss retains restart semantics. Deferred metadata is rechecked
before handoff, and rollback remains visible without automatic retry loops.

No backend contract changes. The user authorized integration merge and live
0.1.3 client-feed publication after local Windows/Arch validation. Backend,
database, Caddy and network configuration remain outside this update's scope.
See [the updater evidence](../../client/docs/verification/updater-progress-restart.md).


## 2026-10-07 — 0.1.4 microphone, conversation and runtime reliability

User approved voice-page Opus quality and account-scoped Off/Standard native noise
reduction, then approved in-chat calls/video, image zoom, compact message actions,
five-minute author groups, composer/friend forms and scoped native file drops.
The user explicitly deferred all tests until the entire expanded update is ready.
Earlier preliminary audio checks/failures are retained, not final evidence.

The PCM processor is shared by call capture and the local monitor, preserving
10 ms sample framing, continuous capture timestamps, bounded tails and mute gates.
Direct-call joins use client-internal `Update::MediaJoin {resource,call,epoch}`;
`MediaJoinFailed {resource,call,epoch}` can clear only that exact attempt. Retried
joins require explicit user intent. Protected-storage warnings are independent
of operation errors; outgoing requests never offer recipient-only actions.

Windows includes OpenH264/libav under the existing non-GPL reported-license gate;
Arch adds gst-libav. Package acceptance now requires actual H.264 MP4 frames,
not VP9 in a container with an MP4 suffix. The actual participant UI derives
names/mute/speaking state from LiveKit. Local diagnostics are bounded and exclude
payloads/secrets. Initial live connection failure and random Windows crash cause
remain unconfirmed pending execution/operator evidence.

No backend files, shared contracts, production server/feed or installed host app
were changed. Current feature development remains isolated from integration and
other owner worktrees. All final validation is local/headless; hosted CI is not
used. Final results will be recorded in
`client/docs/verification/native-client-014.md`.

Final local candidate evidence: Windows and Arch matrices passed 8/8 commands each. Both two-account integrations and actual PCM/video receiver assertions passed. Clean code commit `7b64cda2e14f18b2e1ea6381614682f51bcf1ad5` matches 34 tested source hashes. Signed release/installer/native crash reproduction/hardware andproduction acceptance remain unexecuted; no merge/publication was performed.

## 2026-10-08 — 0.1.5 inline cards and explicit update chain

User approved persistent audio/video controls, real video posters in the message
and one explicit Update and restart action, then authorized integration merge and
publication on the existing signed feed after final local validation.

AttachmentRow now carries account-scoped poster pixels/state. Protected video
bytes decode with fake audio output, bounded cache/download/decode time and epoch
cancellation; thumbnails never start the active player. Play/pause/seek/volume
remain within the card. The primary updater action explicitly chains download,
verification, preparation and controlled restart. Background download has no
restart intent; new work/cancel/failure clears consent and existing final helper
ACK, signatures, fresh metadata and rollback remain required. No server contract.

Tests are deferred until both parts and review are complete, per user instruction.
Final results and release provenance will be recorded in the 0.1.5 evidence report.

## 2026-10-08 — 0.1.6 media layout/loading refinement

User approved video aspect-ratio/overlay controls, compact audio, actual progress,
priority loading and shared poster/player bodies, then requested faster loading.
Existing API get/download authorization is reused; no server/contract change.
The account/view-scoped loader coalesces transfers, provides bounded buffering
and reauthorizes retained bytes through uploads/{id} with READY/id/size/SHA256
validation. Preview workers are independent from foreground playback. All
validation is deferred until the complete change and source review are ready.

Final local candidate matrix passed on Windows and Arch: full strict Rust suites,
20 loader regressions, real Slint controls/lifecycle, final card snapshots, both
two-account API/realtime/private upload integrations with actual LiveKit PCM and
video receivers, and dependency audit. A render-only title/icon correction was
verified with targeted UI/compile checks after the full matrix. Earlier Clippy
type-complexity failures are retained. Hosted CI was not used. Exact commands,
source hashes, controlled loading timings and limitations are recorded in
`client/docs/verification/native-media-loading-016.md`. Release acceptance and
publication use the existing private-policy flow after reviewed integration merge.

## 2026-10-08 — 0.1.7 media responsiveness

User reports two-click Play/Pause, intermittent conversation scrolling and slow
4MiB videos. Existing behavior is corrected without adding new features/server
contracts. Focus handling must deliver the first click; accepted transport intent
is revision-fenced against stale native snapshots/errors. Timeline follows real
content-y, including scrollbar wheel changes. Paused GStreamer preroll delivers
video/poster pixels without starting clocks; verified staging/decoder setup moves
off the async actor. Full size/SHA verification and account/view fences remain.

Regression definitions cover real pointer controls, scrollbar/content wheel and
history growth, actual paused/native Play/Pause, and a4MiB synthetic MP4 through
cold/shared/warm protected HTTP load to actual Slint pixels with phase timings.
The fixture pads a real320x180 H264 MP4 with a valid free box and uses controlled
network pacing/fake audio; it does not measure production latency or physical
devices. All execution is deferred to one final local validation phase.

Final local Windows/Arch validation passed11/11 commands per platform, including
86 library tests and38 main tests plus the retained opt-in limitations. First
pointer/keyboard controls, scrollbar/content wheel with history growth, paused
preroll, rapid native controls, attachment replacement, EOS replay and4MiB
verification-to-render timing/tamper assertions passed. Both two-account
HTTP/WebSocket/private-file integrations and real LiveKit PCM/video receivers
passed; unfiltered dependency audits passed. Earlier compiler/lint/helper failures
were retained. Exact commands, source hashes, measured phase timings and limits:
`client/docs/verification/native-media-responsiveness-017.md`.

<!-- playback-startup-018:start -->
## 2026-10-08 — Playback startup and updater preparation candidate

Accepted Play is now distinguished from advancing native playback; saved output
selection, bounded startup/stall errors and sanitized diagnostics are included.
Terminal updater history is preserved without repeated archive verification;
pending recovery and independent integrity boundaries remain unchanged. No server
or contract change. EOS replay and expanded-player pending UI were corrected in
source review before final verification.

Windows/Arch local source matrices passed 6/6 commands each, including the actual
operator MP4 decoded to nonzero PCM/distinct frames and loopback HTTP-to-Slint
controls. Updater core security/rollback regressions and current dependency audits
passed. The physical-device report was not reproduced; physical audio/GPU and
fresh service integrations are not claimed. The Windows workspace suite and Arch
matrix used 0.1.7. Windows actual-file native/Slint tests, check and Clippy compiled
0.1.8 after the version-only bump, as confirmed by their retained compiler logs.
Release package/lifecycle acceptance is separate. Hosted CI was not used.

Exact commands, retained failures/skips, safe numeric observations and source
hashes: `client/docs/verification/native-playback-startup-018.md` and its JSON index.
<!-- playback-startup-018:end -->

## 2026-10-08 — 0.1.8 published after local release acceptance

PR #139 merged as `b7cb377572e93e76ecf3ac76d26568e73aedfdcf`.
Local Windows/Arch release builds, package startup, real signed0.1.7→0.1.8
portable update/forced rollback and Arch install/software WGPU/uninstall passed.
The actual MP4 also passed against verified packaged media DLLs without SDK
fallback. Whole-host isolation remains unverified because of injected host
extensions/shared OS CRT; physical audio/GPU and the reported hardware stall
were not validated. Setup was built and its OS signature verified; interactive
installation into the real user profile was not run.

Signed0.1.8 feed and immutable Setup/Arch downloads were published and read back
over HTTPS. Backend/Caddy/service identity and historical files were preserved.
Automatic GitHub checks were observed once and not used for validation.
Exact commands, retained isolation failure, signatures and deployment evidence:
`client/docs/verification/native-playback-startup-018-release.md` and its JSON.

## 2026-10-08 — Combined 0.1.9 source candidate

Default application file byte ceilings are removed with streaming/disk verification,
independent upload/download/preview jobs, account/scope-fenced attachment drafts,
and priority local call leave. Unknown/unscanned provenance is visibly labelled;
scanner outages remain failures. Backend owns the additive `scan_status` contract,
immutable verified object promotion, database-session release and decoder bounds.

Selectable read-only message text, stable video/timeline geometry, bounded multiline
composer, debounced friend search, contextual errors and compact call navigation
replace the reported awkward flows. Linux uses typed protected-storage diagnostics
and retry plus a URI-list receiver on the existing Wayland connection. It does not
read clipboard contents or create plaintext token persistence.

Local Windows/Arch source matrices, actual MP4, two-account HTTP/WebSocket/private
audio/video, real LiveKit PCM/frames, advisory audit, isolated Wayland protocol and
Secret Service tests passed. Physical Niri/devices and 0.1.9 release/package lifecycle
are separate, NOT RUN acceptance. Hosted CI was not used. See
`client/docs/verification/native-file-and-linux-019.md` and its process/source index;
backend validation and deployment prerequisites are linked there. Production
services and the signed update feed remain unchanged by this source validation.

The final code review also fenced queued Join against priority Leave and added a
bounded per-destination drop FIFO, cancellation and retry regressions. Final native
matrices passed on both platforms after those fixes. A later strict Python audit
found 23 dependency advisories; the backend owner refreshed five packages and
passed 296 tests plus an unfiltered 102-requirement audit with zero advisories/skips.
Fresh native Windows/Arch service integrations passed against the new backend lock.
Native source bytes stayed unchanged during that dependency refresh. PR #141 is
draft; no 0.1.9 package publication or production restart is claimed.

## 2026-10-08 — 0.1.9 client published

PR #141 merged as `118f25f3c18667cb96ab62e486414daf5cd2c69c`. Local Windows/Arch release builds, signatures, actual Windows 0.1.8→0.1.9 update/rollback, clean package runtime, real MP4 with packaged libraries and Arch install/software WGPU/uninstall passed. HTTPS readback confirmed the published bytes and signatures. Backend/Caddy/services and historical artifacts remained unchanged; backend changes in PR #141 were not deployed. Exact evidence and hardware/Setup limits: `client/docs/verification/native-file-and-linux-019-release.md`. Hosted CI was not used.


## 2026-10-09 — 0.1.11 explicit friend navigation and layout

Friends open only through Open; settings fill available window width; Members is
limited to community channels. No server/shared contract changes. Windows and
Arch full source tests, offscreen UI regressions, formatting, strict Clippy and
version checks passed locally. Earlier test-harness and parallel media failures
are retained in [the evidence](../../client/docs/verification/native-navigation-layout-011.md).
Hosted CI is not used. Requested integration merge and signed client-feed delivery
are handled separately; this source record does not claim live publication.

The 0.1.11 release preflight also reproduced a pre-existing --verify-ux traversal
failure in published0.1.10. The verification-only correction and four normal
Windows/Arch regressions passed; see
[follow-up evidence](../../client/docs/verification/native-navigation-ux-011.md).


## 2026-10-09 - Native test suite audit

Current integration base 1c256583f3c42f19f41f18e06b89e10ae3aae307 was audited in an isolated chore/native-test-suite-audit branch. See [complete inventory, performance and structured evidence](../../docs/verification/test-suite-audit.md). Retired metadata/docs were removed after caller inspection; historical evidence remains. Native test dispatch, classified tooling, source-scoped caches, exact package receipts, owned cleanup, source/SHA/image/subnet handling and Windows verification profiles were repaired. Cancelled fixture gates and pin geometry/history oracles have regressions. The canonical schema is unchanged; stale generated OpenAPI client types were refreshed. Backend coverage remains 97.76614756% with the 90% gate. CI/production/hardware/signing acceptance is not inferred from local tests.
## 2026-10-09 — Native0.1.13 voice and message stability candidate

Client-only continuation on `fix/native-stability-013` from integration1c25658.
Published microphone callbacks are owned by Tokio; immediate Slint privacy uses
native disable plus an independent PCM gate. Latest manual/PTT/call/session intent,
decided request revisions and SDK receiver/cleanup state fence transmission/UI.
Capture uses exact10ms PCM and bounded age; legitimate larger device buffers are
reframed, and muted input stays initialized until Leave/device replacement.

Existing system keyring/refresh sessions remain canonical. Profile-local nonsecret
logout markers and conditional-epoch cleanup prevent stale protected restores.
Client-internal `Update::Sent {user,epoch,scope,content}` acknowledges only successful
HTTP send; Slint preserves newly typed input/focus while matching ACK removes sent
prefix. Inline edit, confirmed delete, canonical reaction badges and hover/keyboard
toolbar use existing APIs/permissions. Persistent per-attachment save state uses
the existing authenticated size/SHA path and atomic verified staging.

The current theme choices are Dark/Light/Navy. Backend-absent thread/forward/share/
report actions remain disabled; see CR-020. A live integration exposed pin reveal
after viewport resize; the retained complete timeline now keeps its history anchor
and the verifier checks actual target geometry. No backend/shared contract change.

User authorized reviewed integration PR/merge and signed client updater files on
the existing server after final local checks. Source, synthetic/control/device,
physical hardware and release/publication results are distinct in
[the evidence](../../client/docs/verification/native-stability-013.md).
