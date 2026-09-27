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

### Final local media artifacts

- `client/artifacts/visual-stack/3b7f431ef0/public/visual-e2e/results/audio-devices-real-PulseAu-0e49b-tch-during-one-LiveKit-call-dark-desktop/audio-e2e-evidence.json`: allowlisted local metrics, real capture settings (ON/ON, ON/OFF, OFF/OFF, ON/OFF, ON/ON), local full/quiet/silent meter, and remote RMS 0 -> 0.018085.
- `client/artifacts/visual-stack/3b7f431ef0/public/lifecycle.json`: `PASS`, `destroyed: true`, `cancelled: false`, no command failure. The Playwright child passed 1/1 and exited 0; the outer wrapper also exited 0.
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
The other required checks are failing or skipped, and no review has been
submitted. Do not interpret created runs as successful CI or merge readiness.

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cd client; npm run contracts:check; npm run format:check; npm run lint; npm run typecheck; npx vitest run --coverage --maxWorkers=1",
      "environment": "Windows PowerShell, Node, npm; final source",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/artifacts/coverage/ (local, ignored)",
      "reason": "34 files, 285/285 tests; statements 91.17%, branches 85.37%, functions 92.14%, lines 94.47%; all preceding checks exited 0"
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
      "reason": "3/3 tests; lifecycle PASS, destroyed true"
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
      "reason": "Final attempt: 1/1 Playwright, child and outer exit 0; lifecycle PASS and destroyed true"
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
      "reason": "Workflow created automatically on push; inspected jobs failed before executing tests; do not claim CI provenance"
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
      "reason": "Workflow created automatically on push; inspected evidence-format job failed before executing any steps"
    }
  ],
  "limitations": [
    "No physical Windows or Linux media device validation; no host camera, audio, screen or visible GUI access.",
    "No native Wayland/GPU/media hardware result is claimed; container renderer is software and Xvfb-based.",
    "Self-reported local tests are not machine-proven CI gates; merge requires any applicable protected checks and review.",
    "Two visual specs are intentionally gated by private audio fixture and guest camera, respectively; the dedicated real-audio run covers the former."
  ]
}
```

No credentials, raw PCM, account profiles or authentication traces are included
in this report. The failed teardown and skipped checks remain visible rather
than being reclassified as passing.
