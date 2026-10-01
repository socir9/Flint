# Stabilization #99-#103: Local Evidence And Acceptance Gaps

Only #99-#103 are in scope. #104-#117 and #17 are not implemented or started.
#117 already exists and remains open: [issue #117](https://github.com/socir9/OrbitChat/issues/117);
it is not a future draft. This report is not issue-closure or deployment approval.

## Identity And Safety

- Private `socir9/OrbitChat`, branch `fix/stabilization-99-103`, base `integration`
  `44fe2c59f73612db8c61586368c6c3a7111ff267`, confirmed after fetch.
- Executable source SHA: `5fb3feb8af9b9bfbbe0c342b632db98af4bbbd7d`.
  The final report-only commit will not change executable files.
- Windows Node 22.16.0; Docker Linux engine 29.8.0; container Node 22.23.1;
  Electron 43.7.6, Playwright 1.61.1, Vitest 4.1.11, TypeScript 6.0.3.
- Linux uses private Xvfb/PulseAudio, synthetic accounts, disposable real API,
  Postgres/Redis/MinIO/LiveKit. Windows native Electron is hidden/muted, mock-only.
  No visible host test GUI or physical mic/camera/speaker/screen/audio access.
- Production unchanged: no restarts, migrations, image replacement, production.env,
  firewall/router/Caddy/Compose mutation. Read-only SSH alias `jointhefuture` did
  not resolve; server SHA is unknown. No guessed address or disabled host checks.
- Existing `.tmp/`, `.vscode/`, unrelated `client.7z` are not modified or staged.
- Local manifests record child-process exit codes, not authenticated CI. PR text is
  self-reported. CI for the dedicated branch has not yet executed.

## #99 Media Join

Root cause: the real adapter's development origin rejected production WSS 9447 after
token issuance. It now receives exact validated build configuration; staging does not
inherit production, and storage HTTPS 9443/stale WSS 9445 are excluded. Development CSP
includes its existing media default. Accepted invitation TTL is 24h, not the 90s ringing
TTL, so no speculative TTL change was made. Endpoint policy regressions: 14 PASS.

Linux run `a8ecaf1893`: two actual synthetic Electron clients and real API/LiveKit;
300127ms connected call, three joins to `wss://media.orbitchat.example`, receiver RMS
0.0746003 with measured 440Hz energy. This is isolated transport, not production proof.
Final integration: 9/9 PASS. Windows hidden native mock call/hang-up/re-entry: PASS.
Windows two-real-client RTC, native incoming accept/reject/cancel/busy/channel matrix
and production external probes: NOT RUN. Do not close #99 based on mock results.

## #100 Session And Realtime

Single-flight refresh prevents concurrent rotation. Transport/login/register/profile
hydration keep abort generations, preventing late old authentication restoring logout.
Logout clears tokens/account caches. Explicit disconnect resets the replay cursor;
ordinary same-account reconnect retains it. Focused API/realtime: 31 PASS.

Historical Linux `a8ecaf1893`: one successful 31.0-minute real-clock run, 1852654ms,
26 rounds, once-only delivery, actual expiry refresh, two refresh requests per account.
It predates final slowmode/harness refinements and is not relabeled final-SHA long proof.
Windows 30-minute native real transport, backend restart, full real account-switch/relogin
matrix and safe close-code/reason instrumentation remain NOT RUN/incomplete.

## #101 Voice Messages

Root causes: estimated 1024-byte metadata versus actual 37-byte mock Blob, and real
Chromium WebM without Duration, correctly rejected by unchanged backend metadata checks.
Exact-pinned MIT `fix-webm-duration@1.0.6` finalizes WebM before preview/upload. Final Blob
supplies exact size, normalized MIME and bytes; ApiClient computes SHA-256 on those same
bytes and validates size before prepare. Backend checksum/metadata validation is intact.

Generation/stop/send guards reject late permission/finalization, empty data and duplicate
operations. Cleanup stops tracks/recorder/timers/source/context; discard/unmount aborts
upload. Message retry retains the successful upload ID. Late receiver download cannot
allocate an object URL after unmount; the strict regression failed before and passed after
the guard. Real isolated test services use actual MediaRecorder, not the mock Blob.

Strict storage scenario: 1 PASS in 24.6s. Real 2s/12s final Blob equals prepare metadata
and actual multipart POST FormData file size/SHA-256; two successful complete responses;
receiver playback currentTime >0.1; forced first message POST 503 then retry without another
upload (three message POSTs); recording cancel before prepare with tracks ended. Evidence
contains metadata only, not audio bodies. Historical long run independently uploaded/played
14714/186258-byte voices. Delayed-final-chunk and full interrupted-storage failure matrix
remain incomplete, not silently accepted.

## #102 Images

Root cause: authenticated content exists but thumbnail URL does not. PNG/JPEG/WebP/GIF
use authenticated download, signature/actual-size checks, thumbnail and expanded dialog.
SVG unsupported. WebP requires `.webp`, Pillow validation and existing dimension limits;
avatars remain PNG/JPEG. No OpenAPI shape, event or migration change.

Account-scoped leases share in-flight/mounted consumers within the uploads service, bounded
to 16 entries/32MiB expected bytes. Last release revokes/removes; no retained cache after
unmount. Eight focused tests cover signatures/denials/bounds/account isolation/early release,
idempotent cleanup, one fetch for concurrent leases and two after final unmount/re-entry.
Actual initial PNG/JPEG/WebP receiver fetches: one each across rerender/resize/dialog.
Historical whole-session totals: 11/11/12 after navigation/remount, not one throughout.
Responsive expanded height fixes zoom clipping. Actual-PNG BEFORE: `546d78fdbb`;
TXT-picker `81149e008d` is invalid image baseline. Real GIF/deleted/invalid/large and
landscape/square matrix, full real account-switch isolation: NOT RUN/incomplete.

## #103 Microphone Test

Root cause: analyzer-only capture had no monitoring path. Explicit opt-in local audio
element now routes to selected output at default 0.25/max 0.5 volume, never a LiveKit
publication. Unsupported output selection fails rather than silently choosing another
sink. Actual supported constraints/capabilities and applied getSettings remain truthful.

Linux `5d188bb03c`: 1 PASS in 23.2s; input A 440Hz on output A, reroute 440Hz only to B,
switch input to B with explicit restart/monitoring and 880Hz only on output B. Other outputs
silent. Supported DSP disabled for raw-tone measurement without weakening PCM thresholds.
Capabilities/settings, zero peers/publications, old tracks ended, route-unmount cleanup
within 1500ms, silence and logout asserted. Stop/hidden/unmount/device changes release
tracks/timers/context/playback. Windows hidden mock meter/control/navigation/logout PASS;
Windows real monitoring NOT RUN: no approved private Windows two-client virtual-media
fixture. Physical hardware NOT RUN on both platforms under host safety restrictions.

## Slowmode Regression

Full suite initially failed 547/548. Deterministic BEFORE proves the new 30-second deadline
was compared with the previous render's older clock, displaying 31. Workspace captures
`receivedAt` with deadline; pure render uses `max(clock, receivedAt)`. Server wait and ceil
rounding unchanged. Strict regression asserts 30 immediately, 29 after one second, enabled
send at deadline. No threshold/lint rule weakened. Final release: 550/550 PASS in 57 files;
contracts/format/lint/renderer+Electron types/coverage all exit 0. Coverage: statements
90.96%, branches 85.58%, functions 91.00%, lines 94.03% on final source.

## Final Frozen-Source Results

Final source `5fb3feb8af9b9bfbbe0c342b632db98af4bbbd7d` includes two additional #101
pixel-driven fixes: compact voice preview wraps so discard/send remain visible at 800x600;
strict bounds check covers audio/speed/discard/send at 800x600, 1280x800 and zoom 1.25.
Recorder retry retains one message nonce and reconciles the existing optimistic row,
preventing a stale failed action from sending an already delivered voice again.

- Final Windows release: 550/550 in 57 files, contracts/format/lint/types/coverage exit 0.
- Final Windows security 43 PASS; packaging 20 PASS; renderer 5 PASS on port 3501;
  hidden mock native Electron 4 PASS/2 platform SKIP. All final manifests bind source SHA.
- Final Linux integration run `0a29d02797`: 9/9 PASS, lifecycle PASS/destroyed true.
- Final real-media run `c717ea12f3`: 3/3 PASS in 50.8s, lifecycle PASS/destroyed true;
  private synthetic fixture, software rendering (GPU/hardware explicitly SKIPPED).
- Final 2s/12s blobs: 23426/188190 bytes. Exact Blob/prepare/multipart POST checksums
  match, two complete responses, three message POSTs, zero prepare on capture cancel,
  all tracks ended, actual receiver playback. First/retry request nonce is identical;
  next recording has a different nonce. Exactly one sender/receiver attachment per
  recording and zero failed actions after retry, not just a retained upload ID.
- Real mic input/output/440-to-880Hz switch, actual capabilities/settings, no RTC
  publication and route/logout silence/cleanup pass on this final source.
- Final source-bound image dialog portrait is fully visible at the three viewports.
  Actual opened pixels include the final 800x600/zoom voice retry states, image and mic;
  earlier full three-viewport sets and hidden Windows captures were also inspected.
- Historical 31-minute `a8ecaf1893` is preserved, not relabeled final-SHA acceptance.
  Final backend 258 PASS and scoped Ruff/source Pyright apply to unchanged server files.

Reviewer export: [issues-99-103-evidence.zip](issues-99-103-evidence.zip), containing
only synthetic PNGs, sanitized metadata and local-process PASS/FAIL manifests with hashes.
ZIP: 1154587 bytes, 80 entries including the index, 19 PNGs. SHA256:
`BC66BEA4FD0535BBE3F05ACAB4D51D647A238C7F5923F233598FB89F15EF8C03`.
Structured archive verification checked every indexed byte count/hash and final source/run
identity. Final curated-directory Gitleaks scan exited 0 with zero leaks; runtime dependency
audit `node C:/Users/scr/AppData/Roaming/npm/node_modules/npm/bin/npm-cli.js audit --omit=dev --audit-level=high`
in cwd `client` previously exited 0 with zero vulnerabilities.
No profiles, cookies, auth tokens, raw voice/PCM, videos or traces. It does not authenticate
CI. Intermediate logical commits were not individually certified; final combined source
is identified above. The PR head adds only report/coordination/archive changes.

Editor/disk divergence also affected initial preview-bounds/nonce patches. Their first
PASS commands ran the old tree and are not proof of the new assertions; guarded physical
Serena persistence preceded actual strict reruns. Final source manifests supersede these
old-tree PASS records without deleting them. No assertion, server metadata check or
threshold was weakened to obtain success.

## Test Evidence

Installed npm CLI is invoked with Node because wrapper spawn of npm.cmd fails EINVAL.
All commands use DISABLE_TELEMETRY=1. The curated archive exports selected local evidence;
Docker wrappers are Windows processes but pytest/media children run in Linux.

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "node .github/scripts/test-evidence.mjs run artifacts/stabilization-99-103/gitleaks-final-bundle-process.json -- docker run --rm --pull never --network none --read-only --tmpfs /tmp -v \"${PWD}/artifacts/stabilization-99-103/review-bundle-final:/review:ro\" -v \"${PWD}/artifacts/stabilization-99-103:/evidence\" zricethezav/gitleaks:v8.24.2 dir /review --redact --exit-code 1 --report-format json --report-path /evidence/gitleaks-final-bundle.json",
      "environment": "Windows Docker Linux; PowerShell cwd I:\\orbi chat; DISABLE_TELEMETRY=1; network disabled, review read-only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Local gitleaks-final-bundle-process.json and gitleaks-final-bundle.json; archive integrity/hash recorded above",
      "reason": "Executed exit 0, zero leaks; local scanner provenance only"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "node .github/scripts/test-evidence.mjs run artifacts/stabilization-99-103/client-release-frozen-final-windows.json -- node C:/Users/scr/AppData/Roaming/npm/node_modules/npm/bin/npm-cli.js --prefix client run test:release",
      "environment": "Windows Node 22.16.0; ORBITCHAT_SOURCE_SHA=5fb3feb8af9b9bfbbe0c342b632db98af4bbbd7d; locked headless dependencies",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "issues-99-103-evidence.zip: process-client-release-frozen-final-windows.json; 550/550",
      "reason": "Final committed executable source; contracts/format/lint/types/coverage exit 0"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "node .github/scripts/test-evidence.mjs run artifacts/stabilization-99-103/security-frozen-windows.json -- node C:/Users/scr/AppData/Roaming/npm/node_modules/npm/bin/npm-cli.js --prefix client run test:security; node .github/scripts/test-evidence.mjs run artifacts/stabilization-99-103/packaging-frozen-windows.json -- node C:/Users/scr/AppData/Roaming/npm/node_modules/npm/bin/npm-cli.js --prefix client run test:packaging",
      "environment": "Windows locked headless suites; CI=1; source SHA 5fb3feb8af9b9bfbbe0c342b632db98af4bbbd7d",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "issues-99-103-evidence.zip: process-security-frozen-windows.json, process-packaging-frozen-windows.json; 43/20 tests",
      "reason": "Each command executed exit 0; not a physical install or production penetration test"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "node .github/scripts/test-evidence.mjs run artifacts/stabilization-99-103/renderer-frozen-windows.json -- node C:/Users/scr/AppData/Roaming/npm/node_modules/npm/bin/npm-cli.js --prefix client run test:e2e:renderer",
      "environment": "Windows headless sandboxed Chromium; CI=1; ORBITCHAT_RENDERER_E2E_PORT=3501; source 5fb3feb",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "issues-99-103-evidence.zip: process-renderer-frozen-windows.json; 5/5",
      "reason": "Exact final source, supported alternate loopback port, no host media"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "node .github/scripts/test-evidence.mjs run artifacts/stabilization-99-103/electron-frozen-windows.json -- node C:/Users/scr/AppData/Roaming/npm/node_modules/npm/bin/npm-cli.js --prefix client run test:e2e:electron",
      "environment": "Native hidden/muted sandboxed Electron mocks; CI=1 ELECTRON_TEST_MODE=1 PLAYWRIGHT_HTML_OPEN=never; source 5fb3feb",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "issues-99-103-evidence.zip: process-electron-frozen-windows.json, windows-native-mock PNGs; 4 passed/2 skipped",
      "reason": "Final source; platform-specific skips; mocks are not Windows real RTC or monitoring"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "node .github/scripts/test-evidence.mjs run artifacts/stabilization-99-103/integration-frozen-linux.json -- node client/scripts/run-visual-stack.mjs",
      "environment": "Private fresh Linux real API/storage/LiveKit; ORBITCHAT_VISUAL_PLATFORM=linux ORBITCHAT_E2E_SUITE=integration; source 5fb3feb",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "issues-99-103-evidence.zip: process-integration-frozen-linux.json, 0a29d02797-lifecycle.json; 9/9",
      "reason": "Current committed source; sandbox true, isolated cleanup verified"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "node .github/scripts/test-evidence.mjs run artifacts/stabilization-99-103/media-frozen-final-linux.json -- node client/scripts/run-visual-stack.mjs --project=dark-desktop -g 'stabilization final storage|stabilization local monitoring|stabilization image visual'",
      "environment": "Private Linux Xvfb/PulseAudio real storage/API, actual recorder, synthetic two-client fixture, trace/video off; ORBITCHAT_VISUAL_PLATFORM=linux ORBITCHAT_AUDIO_E2E=1; source 5fb3feb8af9b9bfbbe0c342b632db98af4bbbd7d",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "issues-99-103-evidence.zip: process-media-frozen-final-linux.json, c717ea12f3 metadata/lifecycle/12 PNGs; 3/3 in 50.8s",
      "reason": "Exact Blob checksum, same nonce retry and one sender/receiver row, cancel, playback, mic routing/logout, image and voice strict bounds; cleanup verified"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "node .github/scripts/test-evidence.mjs run artifacts/stabilization-99-103/client-release-complete-windows.json -- node C:/Users/scr/AppData/Roaming/npm/node_modules/npm/bin/npm-cli.js --prefix client run test:release",
      "environment": "Windows Node 22.16.0, locked dependencies, headless jsdom",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/stabilization-99-103/client-release-complete-windows.json; 550/550, 57 files",
      "reason": "Contracts, format, lint, renderer/Electron typecheck and coverage executed exit 0"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "node .github/scripts/test-evidence.mjs run artifacts/stabilization-99-103/security-windows.json -- node C:/Users/scr/AppData/Roaming/npm/node_modules/npm/bin/npm-cli.js --prefix client run test:security; node .github/scripts/test-evidence.mjs run artifacts/stabilization-99-103/packaging-windows.json -- node C:/Users/scr/AppData/Roaming/npm/node_modules/npm/bin/npm-cli.js --prefix client run test:packaging",
      "environment": "Windows locked headless security/packaging contract suites",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "security-windows.json 43 PASS; packaging-windows.json 20 PASS",
      "reason": "Existing security and packaging gates, not production/physical installation acceptance"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "CI=1 ORBITCHAT_RENDERER_E2E_PORT=9731 node .github/scripts/test-evidence.mjs run artifacts/stabilization-99-103/renderer-windows-port.json -- node C:/Users/scr/AppData/Roaming/npm/node_modules/npm/bin/npm-cli.js --prefix client run test:e2e:renderer",
      "environment": "Headless sandboxed Chromium, test-mode mocks, supported free-loopback-port override",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "renderer-windows-port.json; 5 PASS",
      "reason": "Port override after default 5173 EACCES; no elevation or reservation workaround"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "CI=1 ELECTRON_TEST_MODE=1 PLAYWRIGHT_HTML_OPEN=never node .github/scripts/test-evidence.mjs run artifacts/stabilization-99-103/electron-final-windows.json -- node C:/Users/scr/AppData/Roaming/npm/node_modules/npm/bin/npm-cli.js --prefix client run test:e2e:electron",
      "environment": "Native Electron hidden/muted deterministic mocks, sandbox/context isolation, no host media",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "electron-final-windows.json; 4 passed, 2 skipped; four native capturePage PNGs",
      "reason": "Platform-specific skips are not PASS; mock evidence is not real Windows RTC or monitoring"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker compose -p orbitchat-stabilization-99103 --profile test -f compose.test.yaml build backend-test migrate-test; node .github/scripts/test-evidence.mjs run artifacts/stabilization-99-103/backend-final-linux.json -- docker compose -p orbitchat-stabilization-99103 --profile test -f compose.test.yaml run --rm backend-test; docker compose -p orbitchat-stabilization-99103 --profile test -f compose.test.yaml down --volumes --remove-orphans",
      "environment": "Fresh Docker Linux Python 3.12.13-alpine3.23 test image, isolated services, cleanup executed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "backend-final-linux.json; 258 tests in 144.11s",
      "reason": "Current server source; production untouched"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker run --rm --network none --read-only --tmpfs /tmp orbitchat-stabilization-99103-backend-test:latest ruff check --no-cache src/orbitchat/uploads/validation.py tests/unit/test_upload_validation.py; docker run --rm --network none --read-only --tmpfs /tmp orbitchat-stabilization-99103-backend-test:latest ruff format --check --no-cache src/orbitchat/uploads/validation.py tests/unit/test_upload_validation.py; docker run --rm --network none --read-only --tmpfs /tmp orbitchat-stabilization-99103-backend-test:latest pyright src",
      "environment": "Docker Linux current image, offline read-only, cache disabled",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "ruff-upload-linux.json; ruff-upload-format-nocache-linux.json; pyright-linux.json",
      "reason": "Touched Ruff PASS and full source Pyright zero errors; full Ruff baseline FAIL retained separately"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "ORBITCHAT_VISUAL_PLATFORM=linux ORBITCHAT_E2E_SUITE=integration node .github/scripts/test-evidence.mjs run artifacts/stabilization-99-103/integration-final-linux.json -- node client/scripts/run-visual-stack.mjs",
      "environment": "Fresh isolated real API/storage/LiveKit Linux stack, headless sandboxed Chromium",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "integration-final-linux.json; run 9ef51839c2; 9/9",
      "reason": "Final executable tree; disposable cleanup, not production probe"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "ORBITCHAT_VISUAL_PLATFORM=linux ORBITCHAT_AUDIO_E2E=1 node client/scripts/run-visual-stack.mjs --project=dark-desktop -g 'stabilization AFTER'",
      "environment": "Private Linux Xvfb/PulseAudio, real API/storage/LiveKit, two synthetic Electron clients, real clock",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/artifacts/visual-stack/a8ecaf1893/public/; 1 PASS 31.0m; lifecycle PASS destroyed true",
      "reason": "Historical pre-final-slowmode/harness source: 1852654ms, 26 rounds, expiry refresh and five-minute RTC; not final-SHA long proof"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "ORBITCHAT_VISUAL_PLATFORM=linux ORBITCHAT_AUDIO_E2E=1 node .github/scripts/test-evidence.mjs run artifacts/stabilization-99-103/voice-storage-linux-post.json -- node client/scripts/run-visual-stack.mjs --project=dark-desktop -g 'stabilization final storage'; ORBITCHAT_VISUAL_PLATFORM=linux ORBITCHAT_AUDIO_E2E=1 node .github/scripts/test-evidence.mjs run artifacts/stabilization-99-103/microphone-linux-ready.json -- node client/scripts/run-visual-stack.mjs --project=dark-desktop -g 'stabilization local monitoring'",
      "environment": "Private Linux Xvfb/PulseAudio, fresh real storage/API, actual recorder, trace/video off",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "voice-storage-linux-post.json 24.6s; microphone-linux-ready.json, run 5d188bb03c, 23.2s",
      "reason": "Blob equals prepare/multipart file, retry/cancel/playback; output/input switch, zero peers, silence/logout"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "npm --prefix client run test:release",
      "environment": "Earlier Windows headless baseline attempt",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client-release-final-windows.json; 547/548",
      "reason": "Stale render clock displayed 31 seconds; deterministic strict receivedAt regression and final 550/550 recorded separately"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "npm --prefix client run test:e2e:renderer; npm --prefix client run test:e2e:electron",
      "environment": "Earlier Windows headless/hidden mock attempts",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "renderer-windows.json; electron-windows.json",
      "reason": "Default 5173 EACCES before renderer tests; wrong Profile selector in native test. Correct supported port/My account and final successful suites retained separately"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker run --rm --network none --read-only --tmpfs /tmp orbitchat-stabilization-99103-backend-test:latest ruff check --no-cache src tests",
      "environment": "Full Docker Linux baseline static gate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "ruff-linux.json",
      "reason": "Pre-existing unrelated config.py:119 E501, 106>100. Not fixed; scoped Ruff/source Pyright PASS separately"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "Windows native two-real-client RTC, 30-minute realtime and virtual local monitoring acceptance",
      "environment": "Windows private virtual-media real-service fixture",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Safe native test build forces mocks; Linux real fixture relies on private Xvfb/PulseAudio. Approved isolated Windows two-client media harness unavailable; host GUI/media prohibited"
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "visual",
      "command": "Physical microphone/output/camera/screen acceptance",
      "environment": "Windows physical hardware",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Physical media and visible host test GUI prohibited"
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "visual",
      "command": "Physical microphone/output acceptance and production external probes",
      "environment": "Linux physical/production hardware",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Only private synthetic fixture authorized; SSH alias unresolved and no production mutation authorized"
    }
  ],
  "limitations": [
    "Local-process evidence is not authenticated CI",
    "Windows real transport/30-minute/media NOT RUN",
    "Physical hardware NOT RUN on both platforms",
    "Full Ruff baseline FAIL is not a scoped PASS",
    "Historical 31-minute run predates final slowmode/harness refinements",
    "Per-issue acceptance incomplete; no issue closure or deployment approval"
  ]
}
```

## Failed Attempts And Tools

Retain failures separately, never overwrite with PASS. Earlier real runs: `ce8c701226`
production-mode HTTP build; `eca85a9b26` packaged startup; `a6e424f1f9`/`46edd90059` preview;
`f16f889aa2`/`efecb21536`/`3e13385493` selector/drop timing; `dc3015405f` WebP 422;
`d3a392918b` Stop selector; `e5620cc79b` WebM Duration 422; `db8fc12629` async checkbox;
`cad59fc2ed` raw-tone PCM with DSP on; `573ca1c11e` DSP track gap; `6321ffd381` navigation;
`3341576f18` caller join; `ddf7742ceb` diagnostic field; `ea3e7550f2` correct-origin CSP failure.

Strict `voice-storage-linux*.json` attempts: stale-disk no tests, duplicate registration,
describe-level trace config, CSP-blocked fetch(blob:), wrong message route, mistaken PUT
observation. Storage is multipart POST. `microphone-linux*.json` attempts: replacement
gaps, missing helper deviceId, premature unmount read and async openOrCreate overriding
settings. Fixture now awaits both actual DM composers; product navigation and strict
PCM/cleanup thresholds unchanged.

`client-release-root-fixed-windows.json`, `client-release-pure-final-windows.json`, and
`client-release-final-pass-windows.json` retain purity/await-thenable/unbound-method/format
failures. Pure timestamp fix, guarded physical persistence of intended async act edits and
formatting passed the final full suite once. Editor-buffer/disk divergence was verified
using actual physical Serena reads and new regression counts, not presumed fixed.

Earlier npm exec lost cwd/config/filter; not scoped evidence. npm.cmd spawn EINVAL did not
execute the gate. Ruff format initially wrote a read-only cache; no-cache command PASS.
Pyright including existing private unit helpers reported six private-usage errors; actual
source gate has zero errors. No baseline assertions or snapshots were blindly updated.

Actually used: Serena instructions/search/guarded edits; CodeAct real discovery and
read-only Hyperlight manifest aggregation; existing stale Graphify query, not rebuilt;
GitHub REST with in-memory credential, no secrets written; Context7/upstream docs;
Docker/Playwright and actual screenshot pixel inspection. Graphite gt and gh unavailable.
No subagents, Codex requests, production changes or merges.

## Git And Production

All logical conventional commits reference this report with `Test-Evidence:`. Final code
SHA, last short-media run and curated safe visual export are recorded above.
One draft PR targets `integration`; acceptance gaps keep #99-#103 open. Do not merge.
Production untouched; operator deployment/probes require separate approval. Preserve
Matrix Caddy, API `/api/v1`, storage 9443, LiveKit 9447, RTC TCP 7883/UDP 7882; TURN disabled.
No #104-#117/#17 work in this batch.
