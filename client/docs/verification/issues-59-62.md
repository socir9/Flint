# Issues #59-#62: microphone processing and sensitivity

## Acceptance review

The current client implementation meets the local acceptance checks for #59-#62.
This is not a claim of CI provenance, physical-device support, or release approval.
No backend contract changed. Android remains deferred.

| Issue                 | Local acceptance evidence                                                                                                                                                                                                                                                                                                                                                                                       |
| --------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| #59 input meter       | The Settings preview and connected-call meter sample the selected live track; the private PulseAudio fixture produced full/quiet/silent levels, with no captured PCM written to client storage. Component and media tests cover no signal, denied/unavailable input, repeated starts/stops, late completion, and ended tracks. Meter and activation have accessible labels/status and reduced-motion rendering. |
| #60 suppression       | Per-account setting requests actual capture constraints; support checks both constraints and track capabilities. Effective `getSettings()` is verified, with fresh capture/serialized restart and rollback on mismatch. Real-media evidence records ON/OFF/ON and rejects the unsupported noise-OFF/echo-ON combination.                                                                                        |
| #61 echo cancellation | The same constraints, effective verification, per-account persistence, fallback, and cleanup apply. Real media records ON/OFF/ON; a capability-only claim cannot mark an ineffective setting as enabled.                                                                                                                                                                                                        |
| #62 sensitivity       | Automatic gate and manual 1%-50% threshold, visible activation status, mute/deafen behavior, and account-scoped persistence are tested. Real media measured zero remote RMS while gated at 50%, then positive RMS at 1%, with a live sender only when open. Threshold adjustments keep the preview capture alive.                                                                                               |

The follow-up for Security Review finding `4116767989` replaces the unsafe
LiveKit input-switch restart: the old sender is muted and paused, the new
capture is disabled before sender replacement, and upstream is re-paused before
local metering can unmute. Manual selection and automatic hot-plug both fence
queued gate updates, reset the gate snapshot, and reattach monitoring. Unit
regressions cover capture in flight, stop-on-mute reacquisition, failed capture,
failed pause, manual switching, and automatic fallback.

### Final local media artifacts

- `client/artifacts/visual-stack/3b7f431ef0/public/visual-e2e/results/audio-devices-real-PulseAu-0e49b-tch-during-one-LiveKit-call-dark-desktop/audio-e2e-evidence.json`: allowlisted local metrics, real capture settings (ON/ON, ON/OFF, OFF/OFF, ON/OFF, ON/ON), local full/quiet/silent meter, and remote RMS 0 -> 0.018085.
- `client/artifacts/visual-stack/3b7f431ef0/public/lifecycle.json`: `PASS`, `destroyed: true`, `cancelled: false`, no command failure. The Playwright child passed 1/1 and exited 0; the outer wrapper also exited 0.
- `client/artifacts/visual-stack/cb3e586c4e/public/lifecycle.json`: reviewed-source rerun `PASS`, `destroyed: true`, `cancelled: false`; Playwright 1/1 and outer wrapper exited 0.
- `client/artifacts/visual-stack/ed7deb54ae/public/lifecycle.json`: security-fix rerun `PASS`, `destroyed: true`, `cancelled: false`; Playwright 1/1 and outer wrapper exited 0.
- `client/artifacts/visual-stack/fd37a1fb5b/public/lifecycle.json`: final guarded-source rerun `PASS`, `destroyed: true`, `cancelled: false`; Playwright 1/1 and outer wrapper exited 0.
- `client/artifacts/visual-stack/0512a0b673/public/lifecycle.json`: input-switch fix initial run `FAIL`, `cancelled: true`, `destroyed: true`; Playwright 1/1 passed, but Docker received SIGTERM during cleanup. Preserved as a failed wrapper result.
- `client/artifacts/visual-stack/c79e0542c8/public/lifecycle.json`: input-switch fix retry `PASS`, `cancelled: false`, `destroyed: true`; Playwright 1/1 and outer wrapper exited 0. Its allowlisted `audio-e2e-evidence.json` records remote RMS 0 / zero live senders when closed at 50%, then remote RMS 0.0183356 / one live sender when open at 1%, followed by successful manual mic change and unplug fallback.
- `client/artifacts/visual-stack/383aabb1cd/public/lifecycle.json`: current source Linux integration `PASS`, `cancelled: false`, `destroyed: true`; 3/3 tests and outer wrapper exited 0.
- Other local disposable-stack lifecycle PASS records: integration `8daca6147b`, visual `ef762ca907`. These artifacts are Git-ignored and are **not** CI reports. Do not publish entire run directories, raw logs, browser profiles, cookies, or traces.

## Test Evidence

All entries below are **self-reported local process observations**, not `ci-produced`.
Commands were run from the repository root unless stated otherwise. Environment:
Windows PowerShell host, Docker Desktop Linux containers with isolated Xvfb,
private PulseAudio, LiveKit and disposable Compose networks/volumes. Host camera,
microphone, screen, audio and visible GUI were never used.

GitHub created Actions runs `36339779395` and `36339779356` automatically on
push. Inspected quality and evidence-format jobs both completed with `failure`
after a few seconds and **zero steps**; they contain no executed test results.
GitHub Actions free quota/budget is exhausted: CI **NOT RUN** (jobs were not
assigned a runner). A Codex Code Review on `6ba9e8e` reported five suggestions;
the subsequent client changes address the four code findings with regressions.
A Security Review on `53188a5` found a pre-publication audio disclosure; the
follow-up change captures and publishes an initially muted track, pauses the
upstream before unmuting for local metering, and tests the in-flight publish.
The new commit's `Test-Evidence:` trailer references this report. Review of the
new HEAD is not implied by earlier reviews. Do not interpret created runs as
successful CI or merge readiness.

On the input-switch follow-up source, the first `npm run test:release` stopped at
ESLint errors in the new tests (subsequently fixed). A second run passed
contracts, format, lint and typecheck, then failed 1/300 coverage tests due to
an unrelated server-management heading timeout under parallel load. That
component's 2/2 tests passed in isolation with coverage (the isolated run fails
global coverage thresholds by design); the complete coverage suite then passed
300/300 with `--maxWorkers=1`. These failed attempts are not reclassified as
PASS. Security Review on `9c1634f` identified the additional input-switch
finding; the follow-up commit requires a new review on its exact SHA.

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cd client; npm run test:release",
      "environment": "Windows PowerShell, Node, npm; input-switch follow-up working tree",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "local terminal result",
      "reason": "First attempt: lint failed on new test mocks (corrected). Second attempt: contracts, format, lint and typecheck passed; coverage 299/300, unrelated server-management setup timeout in parallel run"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cd client; npx vitest run tests/components/server-management.test.tsx --coverage --maxWorkers=1",
      "environment": "Windows PowerShell, isolated component test with V8 coverage",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "local terminal result",
      "reason": "The previously timed-out component passed 2/2; the isolated run exited 1 because full-project global coverage thresholds cannot be met by one test file"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cd client; npx vitest run --coverage --maxWorkers=1",
      "environment": "Windows PowerShell, Node, npm; input-switch follow-up source",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/artifacts/coverage/ (local, ignored)",
      "reason": "34 files, 300/300; statements 91.47%, branches 86.17%, functions 92.05%, lines 94.83%; exit 0"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cd client; npm run contracts:check; npm run format:check; npm run lint; npm run typecheck",
      "environment": "Windows PowerShell, Node, npm; input-switch follow-up source",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local terminal result",
      "reason": "All four checks exited 0 in the second release-gate run"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cd client; CI=1 ELECTRON_TEST_MODE=1 PLAYWRIGHT_HTML_OPEN=never npm run test:e2e:renderer",
      "environment": "Windows headless Chromium with synthetic fixtures; input-switch follow-up source",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/artifacts/ (local, ignored)",
      "reason": "5/5 renderer E2E passed; command exited 0"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cd client; CI=1 ELECTRON_TEST_MODE=1 PLAYWRIGHT_HTML_OPEN=never npm run test:e2e:electron",
      "environment": "Windows hidden Electron with synthetic fixtures; input-switch follow-up source",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/artifacts/ (local, ignored)",
      "reason": "One passed, one Linux-only test skipped; build:test and runner exited 0"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cd client; npm run build; npm run test:packaging; npm audit --omit=dev --audit-level=high",
      "environment": "Windows PowerShell, headless build and npm; input-switch follow-up source",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local terminal result",
      "reason": "Production build exited 0, packaging 8/8, zero production dependency vulnerabilities"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "ORBITCHAT_AUDIO_E2E=1 ORBITCHAT_VISUAL_PLATFORM=linux node client/scripts/run-visual-stack.mjs --project=dark-desktop",
      "environment": "Windows host, Docker Desktop Linux private PulseAudio, Xvfb, hidden Electron and LiveKit; input-switch follow-up source",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client/artifacts/visual-stack/0512a0b673/public/lifecycle.json",
      "reason": "Playwright passed 1/1, but Docker received SIGTERM on teardown; cancelled true, destroyed true; wrapper exited nonzero"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "ORBITCHAT_AUDIO_E2E=1 ORBITCHAT_VISUAL_PLATFORM=linux node client/scripts/run-visual-stack.mjs --project=dark-desktop",
      "environment": "Windows host, Docker Desktop Linux private PulseAudio, Xvfb, hidden Electron and LiveKit; input-switch follow-up source",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/artifacts/visual-stack/c79e0542c8/public/lifecycle.json",
      "reason": "Fresh retry: 1/1 Playwright, wrapper exit 0, cancelled false, destroyed true; sender and remote RMS gate evidence in allowlisted audio-e2e-evidence.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "ORBITCHAT_E2E_SUITE=integration ORBITCHAT_VISUAL_PLATFORM=linux node client/scripts/run-visual-stack.mjs",
      "environment": "Windows host, Docker Desktop Linux isolated API, WebSocket, LiveKit and hidden Electron; input-switch follow-up source",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/artifacts/visual-stack/383aabb1cd/public/lifecycle.json",
      "reason": "3/3 tests, wrapper exit 0, cancelled false, destroyed true"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cd client; npm run contracts:check; npm run format:check; npm run lint; npm run typecheck; npx vitest run --coverage --maxWorkers=1",
      "environment": "Windows PowerShell, Node, npm; final source",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/artifacts/coverage/ (local, ignored)",
      "reason": "Final guarded source: 34 files, 294/294 tests; statements 91.2%, branches 85.65%, functions 92.01%, lines 94.54%; all preceding checks exited 0"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cd client; CI=1 ELECTRON_TEST_MODE=1 PLAYWRIGHT_HTML_OPEN=never npm run test:e2e:renderer",
      "environment": "Windows, headless Chromium with synthetic fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/artifacts/ (local, ignored)",
      "reason": "5/5 renderer E2E passed"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cd client; CI=1 ELECTRON_TEST_MODE=1 PLAYWRIGHT_HTML_OPEN=never npm run test:e2e:electron",
      "environment": "Windows, hidden Electron, synthetic fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/artifacts/ (local, ignored)",
      "reason": "1 passed; 1 Linux-only test skipped on Windows"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cd client; npm run test:packaging; npm audit --omit=dev --audit-level=high",
      "environment": "Windows, headless Node/npm",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local terminal result",
      "reason": "8/8 packaging checks; 0 production dependency vulnerabilities"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker compose --project-name orbitchat-issue-5962-51950c8c -f compose.test.yaml --profile test run --build --rm backend-test; docker compose --project-name orbitchat-issue-5962-51950c8c -f compose.test.yaml --profile test down --volumes --remove-orphans",
      "environment": "Docker Desktop Linux; private new project; project volumes/network removed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/backend-sync/ (local)",
      "reason": "203/203 backend tests passed, runner exit 0, project cleaned"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "ORBITCHAT_E2E_SUITE=integration ORBITCHAT_VISUAL_PLATFORM=linux node client/scripts/run-visual-stack.mjs",
      "environment": "Docker Desktop Linux; hidden Electron, Xvfb, real API, WebSocket, LiveKit",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/artifacts/visual-stack/8daca6147b/public/lifecycle.json",
      "reason": "Earlier published source: 3/3 tests; lifecycle PASS, destroyed true"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "ORBITCHAT_E2E_SUITE=integration ORBITCHAT_VISUAL_PLATFORM=linux node client/scripts/run-visual-stack.mjs",
      "environment": "Windows PowerShell host; Docker Desktop Linux, hidden Electron, Xvfb, real API, WebSocket and LiveKit; reviewed client source",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/artifacts/visual-stack/56dc939f0d/public/lifecycle.json",
      "reason": "Final reviewed source: 3/3 tests, wrapper exit 0; lifecycle PASS, destroyed true"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "ORBITCHAT_E2E_SUITE=integration ORBITCHAT_VISUAL_PLATFORM=linux node client/scripts/run-visual-stack.mjs",
      "environment": "Windows PowerShell host; Docker Desktop Linux, hidden Electron, Xvfb, real API, WebSocket and LiveKit; security-fix source",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/artifacts/visual-stack/594b27fdda/public/lifecycle.json",
      "reason": "Security-fix source: 3/3 tests, wrapper exit 0; lifecycle PASS, destroyed true"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "ORBITCHAT_E2E_SUITE=integration ORBITCHAT_VISUAL_PLATFORM=linux node client/scripts/run-visual-stack.mjs",
      "environment": "Windows PowerShell host; Docker Desktop Linux, hidden Electron, Xvfb, real API, WebSocket and LiveKit; final guarded source",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/artifacts/visual-stack/bb88f63209/public/lifecycle.json",
      "reason": "Final guarded source: 3/3 tests, wrapper exit 0; lifecycle PASS, destroyed true"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "ORBITCHAT_VISUAL_PLATFORM=linux node client/scripts/run-visual-stack.mjs --project=dark-desktop",
      "environment": "Docker Desktop Linux; isolated Xvfb, software renderer",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/artifacts/visual-stack/ef762ca907/public/lifecycle.json",
      "reason": "1/1 applicable two-account spec passed; dedicated audio spec skipped without private audio fixture, camera spec skipped without guest camera; lifecycle PASS, destroyed true"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "ORBITCHAT_AUDIO_E2E=1 ORBITCHAT_VISUAL_PLATFORM=linux node client/scripts/run-visual-stack.mjs --project=dark-desktop",
      "environment": "Docker Desktop Linux; real virtual PulseAudio capture/output, Xvfb, two hidden Electron clients, LiveKit",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/artifacts/visual-stack/3b7f431ef0/public/lifecycle.json; client/artifacts/visual-stack/3b7f431ef0/public/visual-e2e/results/audio-devices-real-PulseAu-0e49b-tch-during-one-LiveKit-call-dark-desktop/audio-e2e-evidence.json",
      "reason": "Earlier published source: 1/1 Playwright, child and outer exit 0; lifecycle PASS and destroyed true"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "ORBITCHAT_AUDIO_E2E=1 ORBITCHAT_VISUAL_PLATFORM=linux node client/scripts/run-visual-stack.mjs --project=dark-desktop",
      "environment": "Windows PowerShell host; Docker Desktop Linux, private PulseAudio, Xvfb, hidden Electron and LiveKit; reviewed client source",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client/artifacts/visual-stack/1ab90730af/public/lifecycle.json",
      "reason": "Playwright 1/1 passed, but audio fixture cleanup raised ENOTEMPTY and the wrapper exited 1; lifecycle FAIL, destroyed true"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "ORBITCHAT_AUDIO_E2E=1 ORBITCHAT_VISUAL_PLATFORM=linux node client/scripts/run-visual-stack.mjs --project=dark-desktop",
      "environment": "Windows PowerShell host; Docker Desktop Linux, private PulseAudio, Xvfb, hidden Electron and LiveKit; reviewed client source before final review repairs",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/artifacts/visual-stack/deeeac4690/public/lifecycle.json",
      "reason": "Retry: Playwright 1/1, child and wrapper exit 0; lifecycle PASS, destroyed true"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "ORBITCHAT_AUDIO_E2E=1 ORBITCHAT_VISUAL_PLATFORM=linux node client/scripts/run-visual-stack.mjs --project=dark-desktop",
      "environment": "Windows PowerShell host; Docker Desktop Linux, private PulseAudio, Xvfb, hidden Electron and LiveKit; final reviewed source",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/artifacts/visual-stack/cb3e586c4e/public/lifecycle.json",
      "reason": "Playwright 1/1, child and outer wrapper exit 0; lifecycle PASS, destroyed true"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "ORBITCHAT_AUDIO_E2E=1 ORBITCHAT_VISUAL_PLATFORM=linux node client/scripts/run-visual-stack.mjs --project=dark-desktop",
      "environment": "Windows PowerShell host; Docker Desktop Linux, private PulseAudio, Xvfb, hidden Electron and LiveKit; security-fix source",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client/artifacts/visual-stack/7a6b06522e/public/lifecycle.json",
      "reason": "Wrapper docker child received SIGTERM while Playwright was running, before any test result; lifecycle FAIL, cancelled true, destroyed true. Fresh retry below completed"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "ORBITCHAT_AUDIO_E2E=1 ORBITCHAT_VISUAL_PLATFORM=linux node client/scripts/run-visual-stack.mjs --project=dark-desktop",
      "environment": "Windows PowerShell host; Docker Desktop Linux, private PulseAudio, Xvfb, hidden Electron and LiveKit; security-fix source",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/artifacts/visual-stack/ed7deb54ae/public/lifecycle.json",
      "reason": "Security-fix source: 1/1 Playwright, child and outer wrapper exit 0; lifecycle PASS, destroyed true"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "ORBITCHAT_AUDIO_E2E=1 ORBITCHAT_VISUAL_PLATFORM=linux node client/scripts/run-visual-stack.mjs --project=dark-desktop",
      "environment": "Windows PowerShell host; Docker Desktop Linux, private PulseAudio, Xvfb, hidden Electron and LiveKit; final guarded source",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client/artifacts/visual-stack/d2dba7fef3/public/lifecycle.json",
      "reason": "Playwright 1/1 and child exit 0, but docker received SIGTERM during teardown; lifecycle FAIL, cancelled true, destroyed true. Fresh retry below completed"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "ORBITCHAT_AUDIO_E2E=1 ORBITCHAT_VISUAL_PLATFORM=linux node client/scripts/run-visual-stack.mjs --project=dark-desktop",
      "environment": "Windows PowerShell host; Docker Desktop Linux, private PulseAudio, Xvfb, hidden Electron and LiveKit; final guarded source",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/artifacts/visual-stack/fd37a1fb5b/public/lifecycle.json",
      "reason": "Final guarded source: 1/1 Playwright, child and outer wrapper exit 0; lifecycle PASS, destroyed true"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "ORBITCHAT_AUDIO_E2E=1 ORBITCHAT_VISUAL_PLATFORM=linux node client/scripts/run-visual-stack.mjs --project=dark-desktop",
      "environment": "Docker Desktop Linux; earlier attempt on same final source",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client/artifacts/visual-stack/d286288039/public/lifecycle.json",
      "reason": "Playwright 1/1 and child exit 0, but outer docker child received SIGTERM during teardown; lifecycle FAIL, cancelled true. Fresh final attempt above passed"
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "visual",
      "command": "NOT RUN: exercise physical Windows microphone and speaker in a visible desktop",
      "environment": "Physical Windows media device",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none - not run",
      "reason": "Host device and visible GUI access prohibited"
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "visual",
      "command": "NOT RUN: test physical microphone and desktop audio on a Linux workstation",
      "environment": "Physical Linux media device",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none - not run",
      "reason": "Only private Docker virtual media devices were exercised"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "NOT RUN: GitHub Actions Windows/Linux platform evidence gates",
      "environment": "GitHub-hosted CI",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "https://github.com/socir9/OrbitChat/actions/runs/36339779395 (failed job metadata; zero steps)",
      "reason": "GitHub Actions free quota/budget exhausted; jobs were created but were not assigned a runner and executed zero steps. Do not claim CI provenance"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "NOT RUN: GitHub Actions Windows/Linux platform evidence gates",
      "environment": "GitHub-hosted CI",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "https://github.com/socir9/OrbitChat/actions/runs/36339779356 (failed job metadata; zero steps)",
      "reason": "GitHub Actions free quota/budget exhausted; inspected evidence-format job was not assigned a runner and executed zero steps"
    }
  ],
  "limitations": [
    "No physical Windows or Linux media device validation; no host camera, audio, screen or visible GUI access.",
    "No native Wayland/GPU/media hardware result is claimed; container renderer is software and Xvfb-based.",
    "Self-reported local tests are not machine-proven CI gates; merge requires any applicable protected checks and review.",
    "Two visual specs are intentionally gated by private audio fixture and guest camera, respectively; the dedicated real-audio run covers the former.",
    "An earlier reviewed-source audio run failed only during fixture cleanup (ENOTEMPTY); both the retry and reviewed-source run passed with complete teardown.",
    "The first security-fix audio run was interrupted by SIGTERM before test results; the fresh retry passed with complete teardown.",
    "On final guarded source Playwright passed but the first wrapper received SIGTERM during teardown; a fresh rerun passed with full teardown."
  ]
}
```

No credentials, raw PCM, account profiles or authentication traces are included
in this report. The failed teardown and skipped checks remain visible rather
than being reclassified as passing.
