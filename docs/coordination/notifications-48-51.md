# Notifications #48-#51: local acceptance report

Date: 2026-09-26. Branch: `feat/issues-48-51`, based on integration
`1aa6e5f`. This report covers the client source, tests and visual baselines
in the commit that references it. No server, HTTP/realtime contract, migration,
shared CI policy or release branch changes are included.

## Selection and acceptance

The live GitHub issue list was fetched before selection; exactly #48, #49,
#50 and #51 were selected because they share one notification/read-state path
and can be verified with local services. #17 remains OPEN/BLOCKED, unchanged.

| Issue | Initial code classification | Implemented acceptance and evidence |
| --- | --- | --- |
| #48 | PARTIAL: native API existed; no click target, focus gate or privacy policy | Background-only configured events; safe default content and opt-in previews; typed notification click restores/focuses its owner; event/message dedup across reconnect. Native Linux D-Bus activation, Windows/Linux native boundary tests and hidden Electron security tests passed. |
| #49 | PARTIAL: server unread state existed, no application/OS badge | Aggregate unread badge, Windows overlay and Linux supported dock API; title/in-app fallback; new/read/delete/reconnect refreshes and logout reset. Workspace tests and two-real-account E2E passed. |
| #50 | PARTIAL: substring/display-name/reply heuristic | Exact username matching with false-positive boundaries; separate @N state and first-mention navigation; mute/privacy policy and exact-message click target; unread mention hydration on restart/reconnect. Domain, workspace, real-backend and native activation tests passed. |
| #51 | PARTIAL: unused nonpersistent global switches | Per-account, device-local global/DM/server/channel policy; master off and mute win, channel > server > global, DM > global; inherit deletes override. Persistence/reload, account isolation, malformed/write-failure storage and precedence tests passed. |

All listed issue ACs are covered within their platform qualifications. This is
not a claim that an actual Windows toast or taskbar was exercised. The explicit
device-local policy decision below defines where synchronization is appropriate.

## Behavior and interfaces

- New defaults: desktop notifications off, message previews off. Preview off
  uses only OrbitChat and New message/You were mentioned, never sender/content.
- Native notifications require an unfocused owning window. Self messages,
  deleted messages, edits, muted scopes and disabled policy do not notify.
- Policy keys are `dm:<id>`, `server:<id>`, `channel:<id>`. A channel override
  can override a server mode; the master switch and existing mute cannot be
  overridden. `inherit` removes a stored override.
- `orbitchat.notification-policies.v1` stores validated, nonsensitive settings
  by account on this device. Preferences intentionally do not follow an account
  to a different OS/device with different notification/privacy expectations.
  Existing server unread/read-state and mute synchronization remains authoritative.
  No cross-device policy synchronization or new backend setting is claimed.
- Snapshot loading follows older pages until unread incoming messages are
  hydrated, using existing bounded request concurrency and repeated-cursor
  protection. Messages are chronologically ordered before read marking. Large
  unread histories cost additional startup requests; no new performance SLA.
- IPC adds validated `setUnreadBadge(count)` and an unsubscribe-returning
  `onNotificationClick(listener)`. Targets contain account/scope/message IDs and
  optional server ID, not arbitrary URLs. The renderer verifies current account
  and scope membership before constructing an internal route. Main retains
  notification objects, closes them on activation/logout, and deduplicates the
  most recent 4096 account/message pairs; existing event dedup retains 2048 IDs.
- Windows overlay visually caps at 99; exact counts remain in the accessible
  description, title and in-app badge (99+ visual cap). Linux uses Electron's
  supported badge API; unsupported desktops retain the in-app/title fallback.
- The isolated native test uses actual Electron notifications and Dunst's
  D-Bus default action, verifying exact-message highlight and restored focus.
  It uses fixture messages. Real HTTP/WebSocket/two-account unread behavior is
  exercised separately; these are complementary tests, not one combined native
  OS plus real-backend end-to-end test.

## Review and tools

Local review covered IPC sender/payload validation, account-switch isolation,
privacy defaults, native ownership/lifetime, dedup, read-state restoration,
override precedence and generated-contract stability. No blocking local finding
remains. No new dependencies or server migrations were introduced.

Used: Git/GitHub REST, Graphify query, Serena symbol overview through MCP,
Hyperlight CodeAct discovery/read operations, Context7 Electron documentation,
Docker, Vitest, Playwright and Gitleaks. Graphite/gh were unavailable; no agent
delegation or external skill installation was used. Automated platform tests do
not substitute for an independent human review or an unavailable Codex review.

## Test Evidence

Every PASS below is an executed exit-0 command. PR/report text is self-reported,
not CI-produced evidence. Commands run from the repository root in PowerShell
unless the command explicitly starts a Linux container. Artifacts remain local
and ignored; no raw profiles, tokens, cookies or unsanitized traces are published.

```json
{
  "version": 1,
  "tests": [
    {"platform":"Windows","kind":"automated","area":"client","command":"& { $env:CI='1'; $env:ELECTRON_TEST_MODE='1'; $env:PLAYWRIGHT_HTML_OPEN='never'; npx --yes --package=node@22.23.1 --call \"npm --prefix client run test:e2e:electron\" }","environment":"Windows 11; Node 22.23.1; hidden Electron 43.1.0; native effects suppressed","result":"PASS","source":"self-reported","artifact":"client/artifacts/electron-e2e/","reason":"Secure startup/preload test passed; the separate Linux-only D-Bus test was skipped on Windows."},
    {"platform":"Windows","kind":"automated","area":"integration","command":"test:e2e:electron: native-notifications.spec.ts","environment":"Windows, no isolated Linux notification marker","result":"SKIPPED","source":"self-reported","artifact":"client/artifacts/electron-e2e/","reason":"Native D-Bus test intentionally requires Linux container marker; actual Linux execution passed separately."},
    {"platform":"Windows","kind":"automated","area":"client","command":"& { $env:CI='1'; $env:ELECTRON_TEST_MODE='1'; $env:PLAYWRIGHT_HTML_OPEN='never'; npx --yes --package=node@22.23.1 --call \"npm --prefix client run test:e2e:renderer\" }","environment":"Windows 11; Node 22.23.1; headless Chromium","result":"PASS","source":"self-reported","artifact":"client/artifacts/renderer-e2e/","reason":"5/5 renderer regressions passed."},
    {"platform":"Windows","kind":"automated","area":"client","command":"npx --yes --package=node@22.23.1 --call \"npm --prefix client run test:packaging\"","environment":"Windows 11; Node 22.23.1","result":"PASS","source":"self-reported","artifact":"local terminal result","reason":"8/8 package-output/metadata tests passed."},
    {"platform":"Windows","kind":"automated","area":"client","command":"npx --yes --package=node@22.23.1 --call \"npm --prefix client run test:release\"","environment":"Windows 11 x64; Node 22.23.1; Electron 43.1.0; local","result":"PASS","source":"self-reported","artifact":"client/artifacts/coverage/; local terminal result","reason":"Contracts current; format, lint, both TypeScript projects; 228/228 tests. Coverage statements 92.11%, branches 85.22%, functions 92.88%, lines 95.09%."},
    {"platform":"Linux","kind":"automated","area":"client","command":"docker run --rm --entrypoint node orbitchat-notifications:local node_modules/vitest/vitest.mjs run --coverage --maxWorkers=2","environment":"Docker Desktop Linux; Debian trixie; Node 22.23.1; current source image","result":"PASS","source":"self-reported","artifact":"local terminal result; disposable container coverage","reason":"228/228 tests; same coverage percentages; native Linux badge fallback branch executed."},
    {"platform":"Linux","kind":"automated","area":"client","command":"docker build --target notification-e2e -f client/Dockerfile.e2e -t orbitchat-notifications:local client","environment":"Docker Desktop Linux; pinned Node base; Electron sandbox retained","result":"PASS","source":"self-reported","artifact":"orbitchat-notifications:local","reason":"Current source build:test plus isolated dunst/openbox image."},
    {"platform":"Linux","kind":"automated","area":"integration","command":"docker run --rm --init --security-opt \"seccomp=client/scripts/chromium-seccomp.json\" --shm-size=1g -v \"${PWD}/client/artifacts/notifications-native-final:/app/artifacts\" orbitchat-notifications:local","environment":"Container-only D-Bus/Xvfb/Dunst/Openbox; no host device/display mounts","result":"PASS","source":"self-reported","artifact":"client/artifacts/notifications-native-final/","reason":"2/2 Electron tests: real notification, duplicate rejection, default-action activation, exact-message highlight/focus, foreground suppression, secure preload."},
    {"platform":"Linux","kind":"automated","area":"integration","command":"& { $env:ORBITCHAT_VISUAL_PLATFORM='linux'; $env:ORBITCHAT_E2E_SUITE='integration'; node client/scripts/run-visual-stack.mjs }","environment":"Disposable real API/Postgres/Redis/MinIO/LiveKit and headless clients; Linux Node 22.23.1","result":"PASS","source":"self-reported","artifact":"client/artifacts/visual-stack/64b4a24d39/public/","reason":"3/3; two real accounts exercise mention/nonmention, unread 0/1/2/3/0, offline/reconnect/reload, persisted per-DM policy; existing real stack and synthetic media regressions."},
    {"platform":"Linux","kind":"automated","area":"backend","command":"docker compose --project-name orbitchat-verify-3841 -f compose.test.yaml run --rm --no-deps -v \"${PWD}/server/src:/app/src:ro\" -v \"${PWD}/server/tests:/app/tests:ro\" -v \"${PWD}/server/migrations:/app/migrations:ro\" -e PYTHONPATH=/app/src backend-test sh -ec 'alembic upgrade head && ruff check . && ruff format --check . && pyright && alembic check && pytest -q'","environment":"Existing isolated test services; mounted current backend source/tests/migrations","result":"PASS","source":"self-reported","artifact":"local terminal result","reason":"203 tests; lint, format, types and migration drift check passed. Existing head migration applied; no migration added by this change."},
    {"platform":"Linux","kind":"automated","area":"visual","command":"& { $env:ORBITCHAT_VISUAL_PLATFORM='linux'; Remove-Item Env:ORBITCHAT_E2E_SUITE -ErrorAction SilentlyContinue; node client/scripts/run-visual-stack.mjs }","environment":"Production Electron; isolated Xvfb/software rendering; three viewport/theme/scale profiles","result":"PASS","source":"self-reported","artifact":"client/artifacts/visual-stack/74591fdede/public/","reason":"3/3 without snapshot updates; includes Linux unpacked graphical package smoke; lifecycle cleanup PASS."},
    {"platform":"Windows","kind":"automated","area":"visual","command":"& { $env:ORBITCHAT_VISUAL_PLATFORM='win32'; Remove-Item Env:ORBITCHAT_E2E_SUITE -ErrorAction SilentlyContinue; npx --yes --package=node@22.23.1 --call \"node client/scripts/run-visual-stack.mjs\" }","environment":"Windows 11; Node 22.23.1; hidden production Electron; disposable native services; fake media","result":"PASS","source":"self-reported","artifact":"client/artifacts/visual-stack/df3f22f037/public/","reason":"3/3 without snapshot updates; new settings checkpoint and unread separator; lifecycle PASS/destroyed=true."},
    {"platform":"Windows","kind":"automated","area":"client","command":"npx --yes --package=node@22.23.1 --call \"npm --prefix client run dist:win\"","environment":"Windows 11 x64; Node 22.23.1; electron-builder 26.15.3; no installer launch","result":"PASS","source":"self-reported","artifact":"dist/windows/OrbitChat-Setup-0.1.0-rc.0.exe","reason":"Production build, NSIS artifact and package verifier passed; no signing trust or installation acceptance is claimed."},
    {"platform":"Linux","kind":"automated","area":"client","command":"docker build --target visual-e2e -f client/Dockerfile.e2e -t orbitchat-notification-packaging:local client; docker run --rm -v \"${PWD}/LICENSE:/LICENSE:ro\" -v \"${PWD}/THIRD_PARTY_NOTICES.md:/THIRD_PARTY_NOTICES.md:ro\" -v \"${PWD}/client/artifacts/notifications-linux-packages:/dist\" orbitchat-notification-packaging:local npm run dist:linux","environment":"Docker Linux x64; Node 22.23.1; electron-builder 26.15.3","result":"PASS","source":"self-reported","artifact":"client/artifacts/notifications-linux-packages/linux/","reason":"Both separate commands exited 0; AppImage/deb and package-content verifier passed."},
    {"platform":"Linux","kind":"automated","area":"infrastructure","command":"git diff --cached --no-ext-diff | docker run --rm -i -v \"${PWD}/client/artifacts:/reports\" zricethezav/gitleaks:v8.24.2 stdin --redact --report-format json --report-path /reports/notifications-staged-gitleaks.json","environment":"PowerShell pipe; pinned Linux Gitleaks 8.24.2; exact staged patch","result":"PASS","source":"self-reported","artifact":"client/artifacts/notifications-staged-gitleaks.json","reason":"No leaks; no scanner rules disabled."},
    {"platform":"Windows","kind":"manual","area":"visual","command":"Inspect Linux notifications-800x600.png, Windows light-compact/client-B-notification-settings.png and dark-scaled/client-B-private-chat.png","environment":"Read-only image inspection; Playwright-generated screenshots","result":"PASS","source":"self-reported","artifact":"client/artifacts/visual-stack/64b4a24d39/public/; client/tests/e2e/visual/baselines/","reason":"Settings controls readable; no observed overlap; changed chat separator intentional."},
    {"platform":"Windows","kind":"automated","area":"client","command":"npx --yes --package=node@22.23.1 --call \"npm --prefix client run test:release\" (earlier attempt)","environment":"Local Windows with concurrent tool workloads","result":"FAIL","source":"self-reported","artifact":"local terminal result","reason":"One existing server-management lazy-route assertion timed out at 1s; 227 other tests passed. Isolated npm --prefix client test -- tests/components/server-management.test.tsx passed 2/2, then unmodified full release gate passed 228/228."},
    {"platform":"Windows","kind":"automated","area":"client","command":"npx --yes --package=node@22.23.1 --call \"npm --prefix client run test:release\" (earlier typecheck attempt)","environment":"Local Windows","result":"FAIL","source":"self-reported","artifact":"local terminal result","reason":"New test env allowed undefined and event helper inferred string; both types corrected. Focused typecheck and final release gate passed."},
    {"platform":"Linux","kind":"automated","area":"infrastructure","command":"docker run --rm -v \"${PWD}/client/src:/scan/src:ro\" -v \"${PWD}/client/tests:/scan/tests:ro\" -v \"${PWD}/client/artifacts:/reports\" zricethezav/gitleaks:v8.24.2 dir /scan --redact --report-format json --report-path /reports/notifications-gitleaks.json","environment":"Whole existing client source/test scan, not only this patch","result":"FAIL","source":"self-reported","artifact":"client/artifacts/notifications-gitleaks.json","reason":"Three verified synthetic redacted.signature examples in unchanged generated/openapi.ts at 2334/2639/2758; existing .gitleaksignore documents the historical examples. Exact staged patch scan passed; no real secret finding."},
    {"platform":"Windows","kind":"manual","area":"integration","command":"Actual Windows toast activation and taskbar overlay inspection","environment":"Interactive host desktop prohibited by AGENTS.md","result":"NOT RUN","source":"self-reported","artifact":"none","reason":"No host notification or visible GUI access. Mocked native API tests and hidden Electron tests are not physical toast/overlay evidence."},
    {"platform":"Linux","kind":"manual","area":"integration","command":"Physical pointer click on OS toast; desktop launcher badge display","environment":"Isolated Dunst/Xvfb; no supported launcher/dock","result":"NOT RUN","source":"self-reported","artifact":"none","reason":"Default action was activated through real D-Bus, not a physical pointer. Dock API fallback tested; actual launcher presentation not available."},
    {"platform":"Windows","kind":"automated","area":"backend","command":"Native Windows backend pytest/lint/type suite","environment":"Windows host","result":"NOT RUN","source":"self-reported","artifact":"none","reason":"Backend unchanged; full backend suite ran in Linux Docker. Windows real-service visual integration passed separately."},
    {"platform":"Windows","kind":"automated","area":"infrastructure","command":"GitHub Actions client/release workflows","environment":"GitHub-hosted Windows runners","result":"NOT RUN","source":"self-reported","artifact":"none","reason":"GitHub Actions free quota/budget exhausted. Jobs were not assigned a runner."},
    {"platform":"Linux","kind":"automated","area":"infrastructure","command":"GitHub Actions backend/client/integration workflows","environment":"GitHub-hosted Linux runners","result":"NOT RUN","source":"self-reported","artifact":"none","reason":"GitHub Actions free quota/budget exhausted. Jobs were not assigned a runner."}
  ],
  "limitations": [
    "Local evidence is not GitHub CI evidence. GitHub CI: NOT RUN; GitHub Actions free quota/budget exhausted; jobs were not assigned a runner.",
    "No host notifications, visible GUIs or host camera/microphone/screen/audio were used. Windows toast and actual taskbar presentation remain unverified.",
    "Native Linux fixture activation and two-real-account server integration are separate tests, not one combined native/backend scenario.",
    "Notification policies persist per account/device; no cross-device synchronization is claimed. Server unread/mute state remains shared.",
    "Dedup is bounded/in-memory and is not guaranteed across process restarts. Large unread histories require additional hydration requests.",
    "No installer execution, package signing trust, explicit hardware GPU profile, or new Wayland/Arch verification in this notification batch.",
    "Early Windows checks used Node 24; the final release, visual and package gates used supported Node 22.23.1."
  ]
}
```

## Earlier diagnostic attempts

- Linux visual comparison initially failed in three profiles because the intended
  unread separator changed two screenshots per profile. Inspected differences;
  update run `73f045d7a4` passed, then independent comparison `74591fdede` passed.
- Windows baseline update run `f90dd0c09d` passed, followed by independent
  comparison `df3f22f037`. Only new settings screenshots and the same two chat
  screenshots per profile changed.
- Native Linux attempts first exposed Playwright dynamic-import transport and
  Dunst activation not closing the notification. The test now loads the built
  module through createRequire; production explicitly closes on activation.
  Final `notifications-native-final` passed both tests.
- The first backend drift check used a stale preexisting test database without
  current search indexes. Mounting current migrations and upgrading the isolated
  database fixed it; full 203-test validation passed. No production DB touched.
- Earlier coverage was below the unchanged 85% branch threshold. Added focused
  notification-policy/workspace/storage tests; final coverage exceeded it.
- Earlier lint/type/format defects in new tests were fixed, not waived.
- Windows Electron skips the Linux-only native D-Bus scenario by design.

## CI status

GitHub CI: NOT RUN
Reason: GitHub Actions free quota/budget exhausted.
Jobs were not assigned a runner.

No Actions reruns were requested. Merge/issue outcomes and post-merge checks are
recorded in the PR after publication; this pre-commit report does not claim them.