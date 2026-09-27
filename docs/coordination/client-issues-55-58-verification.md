# Issues #55-#58 verification, 2026-09-26

Current verdict (2026-09-27): #55, #56, #57 and #58 are VERIFIED against
their issue checklists; the final Role F local gates PASS on the verified
source snapshot below. Earlier BLOCKED/PARTIAL sections are retained as
historical checkpoints, not the current verdict. GitHub Actions, native
Windows/physical Linux device coverage and postmerge checks remain NOT RUN;
local process evidence is not CI provenance. No merge or issue update is
authorized by this report.

## Generated camera profile security cleanup (2026-09-27)

Closed for the agent-owned camera guest runs only. On the Windows host with
`DISABLE_TELEMETRY=1`, removed the `alice-user-data` and `bob-user-data` directories
from each of these five parent paths under `client/artifacts/camera-guest/`:

- `64ef535a2a/camera-devices-real-camera-a45f8-articipant-in-the-same-room-camera-guest/`
- `e74bb7a4bb/camera-devices-real-camera-a45f8-articipant-in-the-same-room-camera-guest/`
- `ea7880fd74/camera-devices-real-camera-a45f8-articipant-in-the-same-room-camera-guest/`
- `ea880b3e38/camera-devices-real-camera-a45f8-articipant-in-the-same-room-camera-guest/`
- `f7c0bd49cb/camera-devices-real-camera-a45f8-articipant-in-the-same-room-camera-guest/`

All ten exact targets were resolved beneath the workspace artifact root, checked
for reparse points (including ancestors and contents), confirmed Git-ignored and
untracked, then removed with `Remove-Item -LiteralPath $target -Recurse -Force`.
The deleted profiles held 818 files, 35,931,999 bytes and 20 cookie-named files.
Post-deletion inventory: zero profile directories, zero cookie-named files and
zero trace-like attachments under the camera guest root; 83 other files in 23 run
directories remain. Each affected parent retains six evidence files. No other
artifact directory, `.tmp/`, `.vscode/`, tracked file, stage, commit, host media
device or GitHub Actions job was touched.

The newest run, `client/artifacts/camera-guest/b23aebd27d/`, has exactly
`camera-actual-app.json` (allowlisted metrics export), `camera-run.json` (manifest)
and `compose.camera.yaml`. The existing exporter tests passed 4/4. Seven historical
`guest-test.log` files, five `error-context.md` files and older nested camera
measurements remain preserved but were not inspected or certified sanitized; do
not upload them blindly. No raw profile or log contents were read for this cleanup.

### Cleanup Test Evidence

```json
{
  "entries": [
    {"platform":"Windows","kind":"manual","area":"security","command":"Resolve ten listed profile targets; check containment, reparse points, Git tracking and ignore status; Remove-Item -LiteralPath $target -Recurse -Force for each","environment":"Windows PowerShell; local ignored camera artifacts; DISABLE_TELEMETRY=1","result":"PASS","source":"self-reported","artifact":"client/artifacts/camera-guest/","reason":"Ten removed; 818 files and 35,931,999 bytes; post-deletion inventory found zero profiles, cookie-named files or trace-like attachments"},
    {"platform":"Windows","kind":"automated","area":"client","command":"node --test client/scripts/camera-evidence.test.mjs","environment":"headless Windows Node; DISABLE_TELEMETRY=1","result":"PASS","exitCode":0,"source":"self-reported","artifact":"client/scripts/camera-evidence.test.mjs","reason":"4/4 exporter and runner regressions passed"},
    {"platform":"Linux","kind":"automated","area":"client","command":"NOT RUN: node --test client/scripts/camera-evidence.test.mjs","environment":"Linux","result":"NOT RUN","source":"self-reported","artifact":"none - not run","reason":"Security cleanup was local Windows artifact hygiene; no Linux run requested"}
  ],
  "limitations": [
    "Historical nonprofile logs, error-context files and nested measurements were preserved without reading contents; do not upload without a separate sanitization review.",
    "CI/GitHub Actions and full tests NOT RUN for this cleanup; no CI provenance or physical-media claim."
  ]
}
```

## Role E final acceptance gate, 2026-09-27

Decision: **#55 VERIFIED, #56 VERIFIED, #57 VERIFIED, #58 VERIFIED** against
the acceptance checklists in the four open GitHub issues (read-only REST GET on
2026-09-27). This supersedes the earlier PARTIAL/BLOCKED assessments **for issue
acceptance only**. None of those checklists requires a physical browser, a
native Windows device, CI, or one particular test method. This is local
functional evidence plus focused unit/component coverage, not release approval.
Role F (CI/integration/release decision) remains separate and NOT RUN here.

| Issue | Actual acceptance criteria | Evidence and boundary |
| --- | --- | --- |
| #55 microphone selection | List inputs; selected input used by LiveKit/WebRTC; safe in-session changes; disconnected-device fallback; appropriate persistence; selection/fallback tests. | `d6f72fa970` lists Default, ProbeMicA and ProbeMicB; local 440 Hz A to 880 Hz B and remote 440 Hz A to 880 Hz B in one LiveKit call, without a rejoin. Removing B ends old tracks, selects live default/A and maintains one sender/publication with remote A signal. Same-profile Electron restart restores B; per-account preference and hotplug/failure/race tests cover the other paths. |
| #56 output selection | List outputs when exposed; use selected output for remote audio; degrade gracefully when unsupported; safe removal/fallback; appropriate persistence; supported/unsupported tests. | In `d6f72fa970`, capability is true, output A monitor alone has remote 880 Hz before switch and B alone after; the remote audio element's sink ID changes without rejoin. On removing B, the fallback playback element uses default and output A monitor carries 440 Hz while the other monitor stays silent. Same-profile restart restores OutputB. `supportsOutputSelection() === false`, UI disabled state, failed switch/default, and retained preference are covered by focused unit/component tests; unsupported routing is **not** claimed to have been observed on a real unsupported host. |
| #57 camera selection | List cameras; selected local video; safe in-call switch; missing/disconnected fallback; appropriate persistence; selection/fallback tests. | `b23aebd27d` uses two QEMU guest video devices in the actual app: remote red A then green B, with one live video sender/publication; after disconnecting B, UI no longer lists it and remote video returns to red A with a live track. Current adapter, browser-device service, preference helper and camera spec match the built camera image. Per-account stored `cameraId`, ended-publication reacquisition and fallback are covered by focused unit tests; no separate physical-camera restart is asserted or required. |
| #58 local microphone test | Start/stop without a call; currently selected input; clear denied/unavailable states; never publish; release on stop/close; lifecycle/failure tests. | In `d6f72fa970`, after same-profile restart MICB is selected and three local tests measure its 880 Hz signal. Four captured test tracks end after three stops and settings close; before and after close there are zero joins, connected peers, live audio senders and publications. Component tests explicitly cover `NotAllowedError` and `NotFoundError`, late-start close and repeated stop; browser-device unit tests cover failed setup and track/context disposal. No actual denied permission prompt or real unsupported machine is claimed. |

The Linux audio run's public [`audio-e2e-evidence.json`](../../client/artifacts/visual-stack/d6f72fa970/public/visual-e2e/results/audio-devices-real-PulseAu-0e49b-tch-during-one-LiveKit-call-dark-desktop/audio-e2e-evidence.json),
[`lifecycle.json`](../../client/artifacts/visual-stack/d6f72fa970/public/lifecycle.json)
and [`.last-run.json`](../../client/artifacts/visual-stack/d6f72fa970/public/visual-e2e/results/.last-run.json)
record result PASS, one Playwright test passed, destroyed disposable stack and
no source change during the run (captured pre/post hashes matched; child and
wrapper exited 0). Camera [`camera-run.json`](../../client/artifacts/camera-guest/b23aebd27d/camera-run.json)
records child exit 0, image identity, matching guest/spec hash and owned-stack
teardown; [`camera-actual-app.json`](../../client/artifacts/camera-guest/b23aebd27d/camera-actual-app.json)
contains allowlisted pixels and publication/track metrics. The camera profile
cleanup and caution against uploading historical raw logs remain in force above.

**Current source identity:** HEAD `e9fc5a04a391c326b307cf7a8c0e11ce424c25b6`;
`git diff --binary -- client server contracts | git hash-object --stdin` =
`53c36f6b1eb7481e088bba59b750ae788569cf64`. The 17 nonignored,
untracked feature/test files under `client/src`, `client/tests`, `client/scripts`
and `client/testinfra` have aggregate SHA-256
`a3c2f8b1b2a06d96e13dc9057cb8c046931dfeff2b597674dc1b65d4dfe963ab`:
ordinal-sort their `git ls-files --others --exclude-standard` paths, concatenate
`path<TAB>lowercase SHA-256<LF>` in UTF-8, and hash. This includes both new
visual specs, both runners, the preference helper and the virtual-device
fixtures; HEAD or the tracked diff alone would omit them. Current adapter SHA-256
`59341d8eadc7bc231093c0202824a2ab19338722f83cb15cf505d5b7f5bb3a6e`
matches both audio export and camera image; browser device service
`411761ca37829b77ad1e96f9507c9e0aa7a4a7ca9b5f46fec27f3625f95d9138`
matches both. Camera spec `aed04b3db651b1582f6d67f21e101990f3281f382ffe33e4b354ab8d27e885cd`
matches guest and image. Audio spec `aa9d4787dc50d098e6d096aea0ec9f1b63c801af5cabf885602681175ca4f063`
matches the audio export. `git diff --check -- client server contracts` exited 0.

The guest's older boot/start/SSH helper provenance was not independently
retested in this E review; rebuild and attest that helper for F if F depends on
its provenance. That is not a missing media acceptance criterion. Actual model
and effort are UNKNOWN. No GitHub issues were edited, no commits/pushes/PRs or
Actions were run, and no host camera/microphone/audio/GUI was accessed.

## Test Evidence

These are local self-reports backed by the named process outputs, not
machine-authenticated CI. Windows is a Docker host only for the Linux media
guests; native Windows GUI/media is NOT RUN. No assertion counts from overlapping
suites are summed. A focused component run of three relevant cases does not
turn its 13 filtered/skipped cases into passes.

```json
{
  "version": 1,
  "tests": [
    {"platform":"Linux","kind":"automated","area":"visual","command":"node node_modules/@playwright/test/cli.js test --config playwright.visual.config.ts audio-devices.spec.ts --project=dark-desktop","environment":"Child of node client/scripts/run-visual-stack.mjs --project=dark-desktop, via run-audio-e2e.mjs; Debian 13 Docker/Xvfb, PulseAudio A/B virtual microphones and sinks, two authenticated Electron clients and LiveKit; Windows Docker host; DISABLE_TELEMETRY=1","result":"PASS","exitCode":0,"source":"self-reported","artifact":"client/artifacts/visual-stack/d6f72fa970/public/visual-e2e/results/audio-devices-real-PulseAu-0e49b-tch-during-one-LiveKit-call-dark-desktop/audio-e2e-evidence.json","reason":"1/1; runner child and wrapper exit 0; stack destroyed; input and output A/B, same-profile restart, removal and no-call test lifecycle verified"},
    {"platform":"Linux","kind":"automated","area":"visual","command":"node node_modules/@playwright/test/cli.js test --config testinfra/virtual-devices/playwright.camera.config.mjs","environment":"Child of node client/scripts/run-camera-e2e.mjs, under timeout -k 30s 900s xvfb-run -a -s '-screen 0 1280x800x24' in QEMU TCG Linux guest, two video devices, real app and LiveKit; Windows Docker host; DISABLE_TELEMETRY=1","result":"PASS","exitCode":0,"source":"self-reported","artifact":"client/artifacts/camera-guest/b23aebd27d/camera-run.json","reason":"Current guest/spec source; camera A red, B green, B removal and remote A red with one publication"},
    {"platform":"Windows","kind":"automated","area":"client","command":"node node_modules/vitest/vitest.mjs run tests/unit/livekit-adapter.test.ts","environment":"native Windows headless Node/Vitest from client/; DISABLE_TELEMETRY=1; current worktree","result":"PASS","exitCode":0,"source":"self-reported","artifact":"client/tests/unit/livekit-adapter.test.ts","reason":"44 passed, 0 failed; targeted current-source device preference, fallback, unsupported and lifecycle tests"},
    {"platform":"Windows","kind":"automated","area":"client","command":"node node_modules/vitest/vitest.mjs run tests/components/workspace-flows.test.tsx -t 'microphone permission|stops a microphone session|repeatedly starts and stops microphone'","environment":"native Windows headless Node/Vitest from client/; DISABLE_TELEMETRY=1; current worktree","result":"PASS","exitCode":0,"source":"self-reported","artifact":"client/tests/components/workspace-flows.test.tsx","reason":"Three selected cases passed; 13 filtered cases SKIPPED, not counted as passes"},
    {"platform":"Windows","kind":"automated","area":"client","command":"node --test client/scripts/camera-evidence.test.mjs","environment":"native Windows headless Node from repository root; DISABLE_TELEMETRY=1; current worktree","result":"PASS","exitCode":0,"source":"self-reported","artifact":"client/scripts/camera-evidence.test.mjs","reason":"4 passed, 0 failed; allowlisted camera export and no profile/raw output archive"},
    {"platform":"Windows","kind":"manual","area":"visual","command":"NOT RUN: native Windows Electron and physical-device A/B test","environment":"Windows host GUI/media prohibited; Linux guests isolated from host media","result":"NOT RUN","source":"self-reported","artifact":"none - not run","reason":"Not required by #55-#58; no claim of native Windows or physical-device compatibility"},
    {"platform":"Linux","kind":"manual","area":"visual","command":"NOT RUN: physical Linux media, GPU, Wayland/PipeWire or installed-package lifecycle","environment":"Linux proof used disposable software-rendered guests","result":"NOT RUN","source":"self-reported","artifact":"none - not run","reason":"Outside the four issue checklists; no extrapolation from virtual devices"},
    {"platform":"Other","kind":"automated","area":"infrastructure","command":"NOT RUN: GitHub Actions and Role F postmerge gate","environment":"Actions quota exhausted; no PR or integration merge performed","result":"NOT RUN","source":"self-reported","artifact":"none - not run","reason":"CI provenance and release decision belong to F, not issue-media acceptance"}
  ],
  "limitations": ["Linux virtual devices prove actual app/LiveKit functionality in the tested environment, not native Windows or physical hardware", "Unsupported output and denied/unavailable capture are unit/component coverage, not real unsupported-host or denied-prompt recordings", "No GitHub Actions run, CI links, signed package, integration merge or postmerge check; older guest boot/start/SSH helper provenance requires F rebuild if used", "Historical raw profiles and unreviewed nonprofile logs must not be uploaded; only allowlisted metrics exports are cited"]
}
```

## Final after screen fence (current snapshot)

Branch `feat/issues-55-58`, HEAD `e9fc5a04a391c326b307cf7a8c0e11ce424c25b6`. This is local process evidence, not CI or native Windows A/B acceptance. No source, tests, contracts, CI, commits, GitHub writes, host GUI or host media devices were changed or accessed in this pass. `DISABLE_TELEMETRY=1` was set throughout. The earlier checkpoint below is retained for audit only; its older hashes, counts and NOT RUN visual result are superseded by this section.

### Identity and environment

Before and after these runs, 415 files had the same aggregate SHA-256 `E5C026AC0D63AA5D775B971216C37745B2D01835BFC5E2C287F85F9E1454BE6B`. Reproduction: concatenate sorted `path<TAB>lowercase SHA-256<LF>` for existing `git ls-files -z -- client server contracts` plus untracked, nonignored files under `client/src` and `client/tests`, encode UTF-8 and hash with SHA-256. The before/after `git diff --binary -- client server contracts | git hash-object --stdin` was `dc864fbcee99f3bad3a19e77c75c1a2e257523c0`; `git diff --check -- client server contracts` exited 0. Unrelated `.tmp/` and `.vscode/` were left alone.

The graphical image `orbitchat-visual:56b9577979` has ID `sha256:255d14366294c853338d41774514166f91706c8b2f2b7ef9d963f620de60f83d`. A separate `docker run --rm --pull never --network none --cap-drop ALL --security-opt no-new-privileges --entrypoint sha256sum orbitchat-visual:56b9577979 /app/src/renderer/services/livekit/LiveKitCallAdapter.ts /app/tests/unit/livekit-adapter.test.ts /app/tests/e2e/visual/two-account.spec.ts` exited 0 and matched current source: adapter `df31f1c5b321b0eeb0a27470a889970e86dab6cfae447fbcf7e4cb22799b17de`, unit `8ec2e8d5ff551d60cb38228da3ee28bd21b7275cfc873bea67295784b3f31920`, visual spec `4c1b6edf3f0e7e5e2860b7bae731a1558a47b6b2d7fd10c4055e7ab09ef6c0b3`. All three still matched after the tests. The old `06914b8efb` image is not evidence for this revision.

### Current outcomes

On a Windows Docker host with Linux containers, `$env:ORBITCHAT_VISUAL_PLATFORM='linux'; $env:ORBITCHAT_RENDER_PROFILE='software'; node client/scripts/run-visual-stack.mjs --project=dark-desktop` rebuilt the canonical `graphical-e2e` image using Docker's default network, then ran the real API, isolated Xvfb, packaged Electron input smoke, two accounts and LiveKit. Exit 0, dark-desktop 1/1 passed, lifecycle PASS/destroyed; see `client/artifacts/visual-stack/56b9577979/public/`. The new local microphone test observed a live Chromium fake-device track, nonzero input level and stopped track (`local-microphone-evidence.json`). Remote LiveKit inbound audio packets 37 to 43, bytes 9511 to 10993, nonconcealed samples 21600 to 26880 and cumulative energy 0.134508 to 0.142598; flow also increased after unmute (`microphone-evidence.json`). This proves synthetic Electron API/LiveKit transport in this container, not physical input or hardware encoding. No host display/audio/device or Docker socket was mounted into the test containers. The disposable project's containers, volumes and network were removed; unrelated containers were preserved.

The existing `artifacts/issues-55-58/client-gates.mjs` ran all 13 gates with the locked `orbitchat-visual:ff4c44b9b8` image (ID `sha256:05787ba686b66c4f048659569d0ddf5415cf885306335c82169c0e38a146bf5b`). The named read-only mounts were `/source/client`, `/source/contracts`, `/source/AGENTS.md`, `/source/CONTRIBUTING.md`, `/source/LICENSE`, `/source/THIRD_PARTY_NOTICES.md`, `/source/.github/workflows/windows-release-signing.yml` and `/runner/client-gates.mjs`; only `/evidence` was writable. No root `.env` or secrets were mounted. The batch and every child exited 0; exact child commands/exits/logs are in `artifacts/issues-55-58/final-after-fence/client-manifest.json`. Focused 43/43, unit 188/188, component 37/37, accessibility 4/4, security 35/35, coverage 264/264, packaging tests 8/8; suites overlap and must not be summed. Coverage: statements 91.42%, branches 85.38%, functions 92.21%, lines 94.74%; summary retained as `client-coverage-summary.json`.

`linuxPackage` used the same read-only source/policy mounts, `/evidence` under `artifacts/issues-55-58/final-after-fence/package-network/`, and `--network bridge` to allow electron-builder downloads. An initial attempt also bound the package `dist` directory and failed exit 1 with `EACCES` copying client files because Docker made the `/tmp` parent root-owned. It did not reach packaging. The corrected owned-container run, its child `npm run dist:linux`, its package copy and its container removal exited 0. The manifest has the current HEAD/diff and matching image/copied lock hashes. New AppImage: 128010027 bytes, SHA-256 `9B55F6A826FC8C0CAB55C700211881AC729AA0C9FE1025C7DF0B6D941B09C289`; new deb: 106222912 bytes, SHA-256 `13CCBB0E4CFF3F5CC691EF3B25DCAB817332EDFB2FD11B7423639B773C895E55`. Package installation on a physical Linux host was NOT RUN.

The batch commands below reproduce the executed invocations from repository root (the first failed package invocation additionally mounted `package-network/packages` at `/tmp/orbitchat-issues-55-58/dist`; it returned 1 and was not used for the pass). The gate manifests contain each exact child command, exit and log.

```powershell
$env:DISABLE_TELEMETRY='1'
$root=(Get-Location).Path
$head=& git rev-parse HEAD
$diff=& git diff --binary -- client server contracts | git hash-object --stdin
$untracked=(Get-FileHash -LiteralPath client/src/renderer/services/livekit/device-selection.ts -Algorithm SHA256).Hash.ToLowerInvariant()
$mounts=@('client','contracts','AGENTS.md','CONTRIBUTING.md','LICENSE','THIRD_PARTY_NOTICES.md','.github/workflows/windows-release-signing.yml') | ForEach-Object { '--mount'; "type=bind,source=$(Join-Path $root $_),target=/source/$($_ -replace '\\','/'),readonly" }
$metadata=@('-e','DISABLE_TELEMETRY=1','-e',"ORBITCHAT_HEAD=$head",'-e',"ORBITCHAT_DIFF_HASH=$diff",'-e',"ORBITCHAT_UNTRACKED_HASH=$untracked")
docker run --rm --pull never --network none --cap-drop ALL --security-opt no-new-privileges @metadata @mounts --mount "type=bind,source=$(Join-Path $root 'artifacts/issues-55-58/final-after-fence'),target=/evidence" --mount "type=bind,source=$(Join-Path $root 'artifacts/issues-55-58/client-gates.mjs'),target=/runner/client-gates.mjs,readonly" --entrypoint node orbitchat-visual:ff4c44b9b8 /runner/client-gates.mjs focused contracts format lint typecheck unit component accessibility security coverage build livekitBuild packagingTests
docker create --name role-d-55-58-package-1b61734c38 --pull never --network bridge --cap-drop ALL --security-opt no-new-privileges @metadata @mounts --mount "type=bind,source=$(Join-Path $root 'artifacts/issues-55-58/final-after-fence/package-network'),target=/evidence" --mount "type=bind,source=$(Join-Path $root 'artifacts/issues-55-58/client-gates.mjs'),target=/runner/client-gates.mjs,readonly" --entrypoint node orbitchat-visual:ff4c44b9b8 /runner/client-gates.mjs linuxPackage
docker start --attach role-d-55-58-package-1b61734c38
docker inspect --format '{{.State.ExitCode}}' role-d-55-58-package-1b61734c38
docker cp 'role-d-55-58-package-1b61734c38:/tmp/orbitchat-issues-55-58/dist/linux/.' 'artifacts/issues-55-58/final-after-fence/package-network/packages'
docker rm role-d-55-58-package-1b61734c38
```

On Windows, a fresh headless `node.exe node_modules/vitest/vitest.mjs run tests/unit/livekit-adapter.test.ts` passed 43/43, and `npm.cmd run format:check`, `npm.cmd run lint` and `npm.cmd run typecheck` each exited 0. No native Electron window or physical media was opened. Backend is unchanged: the earlier verified 203/203 pytest, 99.50% coverage, Pyright/Ruff checks and successful Alembic retry below were not rerun. The real platform blockers remain: no isolated Windows guest for strict native Windows A/B real-media acceptance; no physical Linux media/Wayland/PipeWire/GPU or installed-package run. Software Xvfb and fake devices do not prove those paths. CI/GitHub Actions were NOT RUN and there are no CI links or machine-authenticated CI results. Actual model reasoning is unknown unless separately exposed; no such claim is inferred from passing tests.

## Test Evidence

The JSON is a local self-report backed by actual runner exits/manifests and public sanitized artifacts, not CI provenance. `L` is Debian 13/Node 22.23.1 Docker, `CI=1`, `ELECTRON_TEST_MODE=1`, `PLAYWRIGHT_HTML_OPEN=never`, offline read-only source mounts; `P` is the same image with bridge network for packaging; `V` is the disposable Linux Xvfb/LiveKit graphical stack built with default network on a Windows Docker host; `W` is native headless Windows Node. Exact child commands for `L`/`P` are also in their manifests.

```json
{
  "version": 1,
  "tests": [
    {"platform":"Linux","kind":"automated","area":"visual","command":"node client/scripts/run-visual-stack.mjs --project=dark-desktop","environment":"V; ORBITCHAT_VISUAL_PLATFORM=linux; ORBITCHAT_RENDER_PROFILE=software; DISABLE_TELEMETRY=1","result":"PASS","exitCode":0,"source":"self-reported","artifact":"client/artifacts/visual-stack/56b9577979/public/visual-e2e/results/.last-run.json","reason":"1/1; local browser mic capture/stop and real LiveKit synthetic audio verified"},
    {"platform":"Linux","kind":"automated","area":"client","command":"node node_modules/vitest/vitest.mjs run tests/unit/livekit-adapter.test.ts","environment":"Debian 13 Docker/Node 22.23.1, offline","result":"PASS","exitCode":0,"source":"self-reported","artifact":"artifacts/issues-55-58/final-after-fence/focused.log","reason":"43 passed"},
    {"platform":"Linux","kind":"automated","area":"client","command":"npm run contracts:check","environment":"Debian 13 Docker/Node 22.23.1, offline","result":"PASS","exitCode":0,"source":"self-reported","artifact":"artifacts/issues-55-58/final-after-fence/contracts.log"},
    {"platform":"Linux","kind":"automated","area":"client","command":"npm run format:check","environment":"Debian 13 Docker/Node 22.23.1, offline","result":"PASS","exitCode":0,"source":"self-reported","artifact":"artifacts/issues-55-58/final-after-fence/format.log"},
    {"platform":"Linux","kind":"automated","area":"client","command":"npm run lint","environment":"Debian 13 Docker/Node 22.23.1, offline","result":"PASS","exitCode":0,"source":"self-reported","artifact":"artifacts/issues-55-58/final-after-fence/lint.log"},
    {"platform":"Linux","kind":"automated","area":"client","command":"npm run typecheck","environment":"Debian 13 Docker/Node 22.23.1, offline","result":"PASS","exitCode":0,"source":"self-reported","artifact":"artifacts/issues-55-58/final-after-fence/typecheck.log"},
    {"platform":"Linux","kind":"automated","area":"client","command":"npm run test:unit","environment":"Debian 13 Docker/Node 22.23.1, offline","result":"PASS","exitCode":0,"source":"self-reported","artifact":"artifacts/issues-55-58/final-after-fence/unit.log","reason":"188 passed"},
    {"platform":"Linux","kind":"automated","area":"client","command":"npm run test:component","environment":"Debian 13 Docker/Node 22.23.1, offline","result":"PASS","exitCode":0,"source":"self-reported","artifact":"artifacts/issues-55-58/final-after-fence/component.log","reason":"37 passed"},
    {"platform":"Linux","kind":"automated","area":"client","command":"npm run test:a11y","environment":"Debian 13 Docker/Node 22.23.1, offline","result":"PASS","exitCode":0,"source":"self-reported","artifact":"artifacts/issues-55-58/final-after-fence/accessibility.log","reason":"4 passed"},
    {"platform":"Linux","kind":"automated","area":"client","command":"npm run test:security","environment":"Debian 13 Docker/Node 22.23.1, offline","result":"PASS","exitCode":0,"source":"self-reported","artifact":"artifacts/issues-55-58/final-after-fence/security.log","reason":"35 passed"},
    {"platform":"Linux","kind":"automated","area":"client","command":"npm run test:coverage","environment":"Debian 13 Docker/Node 22.23.1, offline","result":"PASS","exitCode":0,"source":"self-reported","artifact":"artifacts/issues-55-58/final-after-fence/client-coverage-summary.json","reason":"264 passed; 91.42% statements, 85.38% branches"},
    {"platform":"Linux","kind":"automated","area":"client","command":"npm run build","environment":"Debian 13 Docker/Node 22.23.1, offline","result":"PASS","exitCode":0,"source":"self-reported","artifact":"artifacts/issues-55-58/final-after-fence/build.log"},
    {"platform":"Linux","kind":"automated","area":"client","command":"VITE_MEDIA_ADAPTER=livekit npm run build:renderer","environment":"Debian 13 Docker/Node 22.23.1, offline","result":"PASS","exitCode":0,"source":"self-reported","artifact":"artifacts/issues-55-58/final-after-fence/livekitBuild.log"},
    {"platform":"Linux","kind":"automated","area":"client","command":"npm run test:packaging","environment":"Debian 13 Docker/Node 22.23.1, offline","result":"PASS","exitCode":0,"source":"self-reported","artifact":"artifacts/issues-55-58/final-after-fence/packagingTests.log","reason":"8 passed"},
    {"platform":"Linux","kind":"automated","area":"client","command":"npm run dist:linux (first container invocation)","environment":"P with dist bind into root-owned /tmp parent","result":"FAIL","exitCode":1,"source":"self-reported","artifact":"docs/coordination/client-issues-55-58-verification.md","reason":"EACCES before gate start; corrected without product changes"},
    {"platform":"Linux","kind":"automated","area":"client","command":"npm run dist:linux","environment":"P; owned container role-d-55-58-package-1b61734c38","result":"PASS","exitCode":0,"source":"self-reported","artifact":"artifacts/issues-55-58/final-after-fence/package-network/client-manifest.json","reason":"AppImage and deb built and verified"},
    {"platform":"Windows","kind":"automated","area":"client","command":"node.exe node_modules/vitest/vitest.mjs run tests/unit/livekit-adapter.test.ts","environment":"W; DISABLE_TELEMETRY=1","result":"PASS","exitCode":0,"source":"self-reported","artifact":"docs/coordination/client-issues-55-58-verification.md","reason":"43 passed"},
    {"platform":"Windows","kind":"automated","area":"client","command":"npm.cmd run format:check","environment":"native Windows, headless Node","result":"PASS","exitCode":0,"source":"self-reported","artifact":"docs/coordination/client-issues-55-58-verification.md"},
    {"platform":"Windows","kind":"automated","area":"client","command":"npm.cmd run lint","environment":"native Windows, headless Node","result":"PASS","exitCode":0,"source":"self-reported","artifact":"docs/coordination/client-issues-55-58-verification.md"},
    {"platform":"Windows","kind":"automated","area":"client","command":"npm.cmd run typecheck","environment":"native Windows, headless Node","result":"PASS","exitCode":0,"source":"self-reported","artifact":"docs/coordination/client-issues-55-58-verification.md"},
    {"platform":"Linux","kind":"automated","area":"backend","command":"pytest -q -W error -p no:cacheprovider --junitxml=/c2-reports/backend-junit.xml --cov=orbitchat --cov-branch --cov-report=term --cov-report=xml:/c2-reports/backend-coverage.xml --cov-fail-under=90","environment":"previously verified c2backendreg0926-backend-test; not rerun","result":"PASS","exitCode":0,"source":"self-reported","artifact":"artifacts/issues-55-58/backend-junit.xml","reason":"prior 203 passed, 99.50% coverage"},
    {"platform":"Linux","kind":"automated","area":"visual","command":"GPU passthrough profile","environment":"V software Xvfb","result":"SKIPPED","source":"self-reported","artifact":"client/artifacts/visual-stack/56b9577979/public/lifecycle.json","reason":"No explicit render device; hardware not confirmed"},
    {"platform":"Windows","kind":"manual","area":"visual","command":"NOT RUN: strict native Windows A/B real media","environment":"isolated Windows guest unavailable","result":"NOT RUN","source":"self-reported","artifact":"none - not run","reason":"Host GUI/media prohibited; fake Linux Electron devices are not Windows acceptance"},
    {"platform":"Linux","kind":"manual","area":"visual","command":"NOT RUN: physical Linux media, Wayland/PipeWire, GPU and installed package lifecycle","environment":"physical Linux host unavailable","result":"NOT RUN","source":"self-reported","artifact":"none - not run","reason":"Container-only synthetic media and package structural verification"},
    {"platform":"Other","kind":"automated","area":"infrastructure","command":"NOT RUN: GitHub Actions","environment":"Windows and Linux CI jobs; local-only task","result":"NOT RUN","source":"self-reported","artifact":"none - not run","reason":"GitHub Actions free quota/budget exhausted. Jobs were not assigned a runner."}
  ],
  "limitations": ["No native Windows A/B or physical media acceptance", "Linux A/B with distinct microphone and camera identities/signals and actual remote audio output sink route NOT RUN; fake Electron devices and RTP reception do not prove these paths", "No hardware GPU/Wayland/PipeWire or installed Linux package proof", "No CI run or machine-authenticated CI result; backend results from prior verified snapshot"]
}
```

## Previous checkpoint (historical; superseded above)

Branch `feat/issues-55-58`, HEAD `e9fc5a04a391c326b307cf7a8c0e11ce424c25b6`. This is a local verification report, not a release or current-code native-media acceptance. No source, contracts, tests, or CI configuration were changed by this coordination pass. GitHub Actions, GitHub writes, commits, and host media/GUI access were not performed.

## Source identity

Before and after verification, the SHA-256 of the UTF-8 concatenation of sorted `path<TAB>lowercase SHA-256<LF>` entries was `4777188934D83E11744FCD0A548AA7F742187C8217AD34D2C623DA28DC6D8A1E`. The 415 entries cover `git ls-files -z -- client server contracts` plus untracked, nonignored files under `client/src` and `client/tests`; paths without a file were excluded. `git diff --binary -- client server contracts | git hash-object --stdin` was `9a18386a98491c606bcea810db88f6fd689021f6` for both fresh Linux gate manifests and after verification. `git diff --check -- client server contracts` exited 0. The root `.env` existed but was never mounted into the gate containers.

The following are **all 11 current changed/untracked client source and test files**, with their SHA-256 before the gates; the unchanged aggregate above verifies the same bytes afterward. Other preexisting ignored/untracked `.tmp/` and `.vscode/` paths are outside this source manifest and were not touched.

| Path | SHA-256 |
| --- | --- |
| `client/src/renderer/domain/models.ts` | `5f49031a7c81bd6e65061ac2bbfb345ad4d4acec143df3e23dad61d6f44b4c10` |
| `client/src/renderer/features/calls/CallView.tsx` | `8634cd07aa4cb625f8c60f273931e4eb80fd33ff0a024bc6e551e0d0eabd1e90` |
| `client/src/renderer/features/settings/SettingsView.tsx` | `60193a28ebfd7238a24fcb5f1daa726be8b20ae36525e6d26dfbe77c6aa4061f` |
| `client/src/renderer/services/context.tsx` | `e0ce4220ecb4bed5e5812115bb9c0248a24f1756aaedbbfb085a309a3ece8789` |
| `client/src/renderer/services/livekit/BrowserMediaDevicesService.ts` | `411761ca37829b77ad1e96f9507c9e0aa7a4a7ca9b5f46fec27f3625f95d9138` |
| `client/src/renderer/services/livekit/device-selection.ts` (untracked) | `0834572a6b2b74b83c8bd0ea75efe760b485c8376f456cec6b401d8704ac4d62` |
| `client/src/renderer/services/livekit/LiveKitCallAdapter.ts` | `6089a61c433979ec7cd319174d42663aed21e0cc785bf823c1e88aab7e25e3aa` |
| `client/src/renderer/services/ports.ts` | `85f581509379f6a59cdda4e6e8e68cba9ff4763bb50b5f4e19d6eaf31daf27d9` |
| `client/src/renderer/state/workspace.tsx` | `1256c21d6d47d686e799ea1f5a103909ce9a1373ce0d663658def93f13b19413` |
| `client/tests/e2e/visual/two-account.spec.ts` | `4c1b6edf3f0e7e5e2860b7bae731a1558a47b6b2d7fd10c4055e7ab09ef6c0b3` |
| `client/tests/unit/livekit-adapter.test.ts` | `20556a2956466a5271fb15a7f5484d0f8a59d2eb6cdd610b036947764c0df5fe` |

## Results and boundaries

The existing `artifacts/issues-55-58/client-gates.mjs` copied the current read-only client/contracts/policy inputs into a disposable Debian 13, Node 22.23.1 container with the locked image `orbitchat-visual:ff4c44b9b8` (`sha256:05787ba686b66c4f048659569d0ddf5415cf885306335c82169c0e38a146bf5b`). Thirteen gates ran with `docker run --rm --pull never --network none --cap-drop ALL --security-opt no-new-privileges --entrypoint node orbitchat-visual:ff4c44b9b8 /runner/client-gates.mjs focused contracts format lint typecheck unit component accessibility security coverage build livekitBuild packagingTests`; only `/source/client`, `/source/contracts`, four named root policy/notice files, the named workflow, the runner, and the distinct evidence directory were mounted. All 13 child exits and the batch exit were 0. Fresh focused adapter tests: 42/42; unit: 187; component: 37; accessibility: 4; security: 35; coverage: 263/263. Coverage: statements 91.37%, branches 85.34%, functions 92.21%, lines 94.73%. Counts from overlapping suites must not be added together.

The same runner's `linuxPackage` gate ran separately with `--network bridge` only in a disposable package container, with the same narrow mounts and no host devices, root `.env`, or signing material. `npm run dist:linux` and both package verifiers exited 0. The earlier package attempt in `final-client` exited 1 with `EAI_AGAIN` because it used `--network none`; that self-imposed offline failure is superseded by this actual network-enabled package pass. Retained outputs under `artifacts/issues-55-58/final-linux-after-screen/package-network/packages/`: `orbitchat_0.1.0-rc.0_x86_64.AppImage` (128010034 bytes, SHA-256 `4779EBFA69FFD179C3AEF8BC57F39B1DA9A892E1C06A9F8BACF44C9EA1ECC8B4`) and `orbitchat_0.1.0-rc.0_amd64.deb` (106223500 bytes, SHA-256 `54AE284D4CA8C368811852275B4EB6B429D04DF7A455B95B55C1B839426DEEB8`). Package installation on a physical Linux host was not run.

Recovered backend image `c2backendreg0926-backend-test` (`sha256:d792f420190a431ac304d890771821c7f135ecfbafc420e1947ac1bbbd2b953b`): retained pytest container exit 0, JUnit 203 tests/0 failures/0 errors/0 skipped, 99.50% coverage; Pyright exit 0, 0 errors/0 warnings/0 information. The first detached `alembic check` container exited 130; its retry `rolec-55-58-migration-retry` exited 0 with `No new upgrade operations detected`. No retained Ruff process was found; fresh `ruff check .` and `ruff format --check .` ran with current server source/tests/migrations mounted read-only, no network, and exited 0 (130 files already formatted). Existing database/media service containers were left untouched.

The recovered completed PowerShell job `role-d-electron-visual-55-58` reported runner exit 0 and a dark-desktop visual test pass (1/1); its sanitized `client/artifacts/visual-stack/06914b8efb/public/` has `.last-run.json` status `passed`, lifecycle `PASS`/destroyed, and microphone evidence showing remote LiveKit inbound RTP packets, bytes, nonconcealed samples, and cumulative audio energy rising across the call, with mute and resumed observations. This is **not current-code E2E**: that visual image contains test/adapter/unit SHA-256 prefixes `326fcc12`/`1574a839`/`a201c4ab`, while the current files have `4c1b6edf`/`6089a61c`/`20556a29`. In particular, the new local microphone selection/test/stop assertion in the current visual spec was not executed by that image. A fresh `docker build --network none --build-context repository=. --target graphical-e2e -f client/Dockerfile.e2e ...` failed at `apt-get update` (exit 1, missing Debian repository resolution); the canonical runner rebuilds this stage, so no current-code visual run was started. This is a bounded offline-build limitation, not evidence of a product defect or an irremediable Linux/package failure. Current-code real LiveKit transport and local mic E2E remain NOT RUN. No real physical microphone, camera, system audio, screen, GPU, or Windows native media was accessed. Hardware GPU encoding/decoding was not confirmed by the older synthetic run.

## Previous checkpoint Test Evidence (superseded)

The entries below are self-reported local process observations backed by the named process-produced manifests/logs or retained container status. `L` in an environment means Debian 13 Docker/Node 22.23.1, `CI=1`, `ELECTRON_TEST_MODE=1`, `PLAYWRIGHT_HTML_OPEN=never`, `DISABLE_TELEMETRY=1`, no network and read-only source mounts as described above; `P` means the identical disposable package runner with bridge networking. Commands for gate entries are the exact child command from each manifest, executed under the full runner invocation above. No entry claims CI provenance.

```json
{
  "version": 1,
  "tests": [
    {"platform":"Linux","kind":"automated","area":"client","command":"node node_modules/vitest/vitest.mjs run tests/unit/livekit-adapter.test.ts","environment":"L","result":"PASS","exitCode":0,"source":"self-reported","artifact":"artifacts/issues-55-58/final-linux-after-screen/focused.log","reason":"42 passed"},
    {"platform":"Linux","kind":"automated","area":"client","command":"npm run contracts:check","environment":"L","result":"PASS","exitCode":0,"source":"self-reported","artifact":"artifacts/issues-55-58/final-linux-after-screen/contracts.log"},
    {"platform":"Linux","kind":"automated","area":"client","command":"npm run format:check","environment":"L","result":"PASS","exitCode":0,"source":"self-reported","artifact":"artifacts/issues-55-58/final-linux-after-screen/format.log"},
    {"platform":"Linux","kind":"automated","area":"client","command":"npm run lint","environment":"L","result":"PASS","exitCode":0,"source":"self-reported","artifact":"artifacts/issues-55-58/final-linux-after-screen/lint.log"},
    {"platform":"Linux","kind":"automated","area":"client","command":"npm run typecheck","environment":"L","result":"PASS","exitCode":0,"source":"self-reported","artifact":"artifacts/issues-55-58/final-linux-after-screen/typecheck.log"},
    {"platform":"Linux","kind":"automated","area":"client","command":"npm run test:unit","environment":"L","result":"PASS","exitCode":0,"source":"self-reported","artifact":"artifacts/issues-55-58/final-linux-after-screen/unit.log","reason":"187 passed"},
    {"platform":"Linux","kind":"automated","area":"client","command":"npm run test:component","environment":"L","result":"PASS","exitCode":0,"source":"self-reported","artifact":"artifacts/issues-55-58/final-linux-after-screen/component.log","reason":"37 passed"},
    {"platform":"Linux","kind":"automated","area":"client","command":"npm run test:a11y","environment":"L","result":"PASS","exitCode":0,"source":"self-reported","artifact":"artifacts/issues-55-58/final-linux-after-screen/accessibility.log","reason":"4 passed"},
    {"platform":"Linux","kind":"automated","area":"client","command":"npm run test:security","environment":"L","result":"PASS","exitCode":0,"source":"self-reported","artifact":"artifacts/issues-55-58/final-linux-after-screen/security.log","reason":"35 passed"},
    {"platform":"Linux","kind":"automated","area":"client","command":"npm run test:coverage","environment":"L","result":"PASS","exitCode":0,"source":"self-reported","artifact":"artifacts/issues-55-58/final-linux-after-screen/coverage.log","reason":"263 passed; summary: client-coverage-summary.json"},
    {"platform":"Linux","kind":"automated","area":"client","command":"npm run build","environment":"L","result":"PASS","exitCode":0,"source":"self-reported","artifact":"artifacts/issues-55-58/final-linux-after-screen/build.log"},
    {"platform":"Linux","kind":"automated","area":"client","command":"VITE_MEDIA_ADAPTER=livekit npm run build:renderer","environment":"L","result":"PASS","exitCode":0,"source":"self-reported","artifact":"artifacts/issues-55-58/final-linux-after-screen/livekitBuild.log"},
    {"platform":"Linux","kind":"automated","area":"client","command":"npm run test:packaging","environment":"L","result":"PASS","exitCode":0,"source":"self-reported","artifact":"artifacts/issues-55-58/final-linux-after-screen/packagingTests.log","reason":"8 passed"},
    {"platform":"Linux","kind":"automated","area":"client","command":"npm run dist:linux","environment":"older disposable client gate run, --network none","result":"FAIL","exitCode":1,"source":"self-reported","artifact":"artifacts/issues-55-58/final-client/client-manifest.json","reason":"Self-imposed offline EAI_AGAIN downloading electron-builder assets; superseded by network-enabled pass below"},
    {"platform":"Linux","kind":"automated","area":"client","command":"npm run dist:linux","environment":"P","result":"PASS","exitCode":0,"source":"self-reported","artifact":"artifacts/issues-55-58/final-linux-after-screen/package-network/client-manifest.json","reason":"AppImage and deb built and verified; hashes above"},
    {"platform":"Linux","kind":"automated","area":"backend","command":"pytest -q -W error -p no:cacheprovider --junitxml=/c2-reports/backend-junit.xml --cov=orbitchat --cov-branch --cov-report=term --cov-report=xml:/c2-reports/backend-coverage.xml --cov-fail-under=90","environment":"c2backendreg0926-backend-test with isolated test services","result":"PASS","exitCode":0,"source":"self-reported","artifact":"artifacts/issues-55-58/backend-junit.xml","reason":"203 passed, 99.50% coverage; container c2backendreg0926-pytest"},
    {"platform":"Linux","kind":"automated","area":"backend","command":"pyright","environment":"c2backendreg0926-backend-test","result":"PASS","exitCode":0,"source":"self-reported","artifact":"docker logs c2backendreg0926-pyright","reason":"0 errors, warnings or information"},
    {"platform":"Linux","kind":"automated","area":"backend","command":"ruff check .","environment":"c2backendreg0926-backend-test, current server mounted read-only, --network none","result":"PASS","exitCode":0,"source":"self-reported","artifact":"docs/coordination/client-issues-55-58-verification.md","reason":"All checks passed"},
    {"platform":"Linux","kind":"automated","area":"backend","command":"ruff format --check .","environment":"c2backendreg0926-backend-test, current server mounted read-only, --network none","result":"PASS","exitCode":0,"source":"self-reported","artifact":"docs/coordination/client-issues-55-58-verification.md","reason":"130 files already formatted"},
    {"platform":"Linux","kind":"automated","area":"backend","command":"alembic check","environment":"rolec-55-58-migration-check container","result":"FAIL","exitCode":130,"source":"self-reported","artifact":"docker inspect rolec-55-58-migration-check","reason":"Initial detached check interrupted; successful retry follows"},
    {"platform":"Linux","kind":"automated","area":"backend","command":"alembic check","environment":"rolec-55-58-migration-retry container with isolated PostgreSQL","result":"PASS","exitCode":0,"source":"self-reported","artifact":"docker logs rolec-55-58-migration-retry","reason":"No new upgrade operations detected"},
    {"platform":"Linux","kind":"automated","area":"visual","command":"recovered role-d-electron-visual-55-58 dark-desktop job","environment":"older Debian 13/Xvfb disposable two-account Electron/LiveKit image","result":"PASS","exitCode":0,"source":"self-reported","artifact":"client/artifacts/visual-stack/06914b8efb/public/visual-e2e/results/.last-run.json","reason":"Historical 1/1 pass only; image hashes do not match current source"},
    {"platform":"Linux","kind":"automated","area":"visual","command":"GPU passthrough profile","environment":"older software-rendered Xvfb visual run","result":"SKIPPED","source":"self-reported","artifact":"client/artifacts/visual-stack/06914b8efb/public/lifecycle.json","reason":"No explicit GPU device; hardware encode/decode not confirmed"},
    {"platform":"Linux","kind":"automated","area":"visual","command":"docker build --network none --build-context repository=. --target graphical-e2e -f client/Dockerfile.e2e -t orbitchat-visual:rolec-offline-screen client","environment":"Docker BuildKit, external downloads disallowed for visual build","result":"FAIL","exitCode":1,"source":"self-reported","artifact":"docs/coordination/client-issues-55-58-verification.md","reason":"apt-get could not resolve deb.debian.org; current visual image unavailable offline"},
    {"platform":"Linux","kind":"automated","area":"visual","command":"NOT RUN: node scripts/run-visual-stack.mjs --project=dark-desktop with current source","environment":"current source, isolated Xvfb/LiveKit","result":"NOT RUN","source":"self-reported","artifact":"none - not run","reason":"Offline prebuild failed; canonical runner would rebuild same stage and no further download-enabled graphical build was authorized"},
    {"platform":"Windows","kind":"automated","area":"client","command":".\\node_modules\\.bin\\vitest.cmd run tests/unit/livekit-adapter.test.ts","environment":"headless Windows jsdom; prior role B task","result":"PASS","exitCode":0,"source":"self-reported","artifact":"artifacts/issues-55-58/screen-cancel-20260926-f7d05bfb74dc4dcc9c38182d1b23331d.md","reason":"42/42; fake media, same adapter and unit file hashes as above; not native media"},
    {"platform":"Windows","kind":"manual","area":"visual","command":"NOT RUN: native Windows Electron and real media","environment":"Windows host hardware and desktop","result":"NOT RUN","source":"self-reported","artifact":"none - not run","reason":"No isolated Windows guest; host GUI, screen, camera, microphone and audio access prohibited"},
    {"platform":"Linux","kind":"manual","area":"visual","command":"NOT RUN: real Linux host microphone, screen, Wayland/PipeWire, GPU and package install","environment":"physical Linux host","result":"NOT RUN","source":"self-reported","artifact":"none - not run","reason":"Only containerized synthetic media and package structural checks were available; no hardware proof"}
  ],
  "limitations": [
    "Current-code Electron/LiveKit transport and new local microphone E2E assertion NOT RUN; the completed dark-desktop image has different source hashes.",
    "Fresh offline graphical Docker build FAILED for lack of Debian downloads; this does not invalidate the successful network-enabled disposable package build.",
    "Windows real media, Linux physical devices, Wayland/PipeWire, GPU hardware and installed package lifecycle NOT RUN.",
    "CI/GitHub Actions NOT RUN by request; no CI links or machine-authenticated CI manifest. All entries are local self-reports."
  ]
}
```

## Final integrator gate (blocked preflight, 2026-09-26)

Decision: **BLOCKED; no integration or release authorization.** This is a handoff of local evidence, not exact #55-#58 acceptance. The orchestrator did not authorize commit, push, PR creation/update, issue checkbox/closure, merge, or postmerge verification. None was performed in this preflight. Source branch `feat/issues-55-58` is local and unpushed; HEAD and remote `integration` are both `e9fc5a04a391c326b307cf7a8c0e11ce424c25b6`; remote `main` is `402ccfb2dc37b8b452752bd6a4b65c63b1e04211` and was untouched. Read-only authenticated GitHub REST lookup for all PR states with head `socir9:feat/issues-55-58` returned zero matches: PR number **NONE**. No PowerShell verification jobs were running; unrelated containers/services were not stopped.

| Gate | Final state |
| --- | --- |
| A: source and integration identity | Local-only uncommitted feature diff. HEAD `e9fc5a04a391c326b307cf7a8c0e11ce424c25b6`; reviewed tracked source diff `dc864fbcee99f3bad3a19e77c75c1a2e257523c0`; untracked device-selection SHA-256 `0834572a6b2b74b83c8bd0ea75efe760b485c8376f456cec6b401d8704ac4d62`. No integration or postmerge run. |
| B: synthetic Linux client evidence | Local Debian 13 Docker gates: focused adapter 43, unit 188, component 37, security 35, accessibility 4, coverage 264, packaging tests 8; overlapping suites. All 13 gates and the corrected Linux package gate exited 0 on the same HEAD/diff; current-code dark-desktop Xvfb/LiveKit 1/1 exited 0. Backend 203 passed, 99.50% coverage in a prior verified run, not rerun here. |
| C: native Windows A/B acceptance | **NOT RUN**: no isolated Windows guest; no native Electron A/B physical microphone/camera/speaker proof. Headless Windows adapter 43/43, format, lint and typecheck passed earlier, but do not satisfy media acceptance. |
| D: physical Linux and output route | **NOT RUN**: distinct A/B microphone/camera identities and signals, actual remote audio output sink route, hardware GPU/Wayland/PipeWire and physical installed-package lifecycle. Synthetic input, RTP reception and package builds are partial evidence only. |
| E: code/security review | Orchestrator reports scoped code/security E review cleared against actual tracked diff `dc864fbcee99f3bad3a19e77c75c1a2e257523c0`; this is not acceptance of unrun native/device/output routes. Redacted current-input secret scan: **PASS**, exit 0, zero findings (see below). |
| F: CI and release decision | **NOT RUN / BLOCKED**: GitHub Actions budget exhausted and jobs not assigned; no CI links or machine-authenticated results. No PR, commit, push, issue write, merge, or postmerge verification. |

Tool provenance: prior Serena use was help-only, not actual symbol analysis; CodeAct discovery only, with backend missing; Graphite unavailable; `gh` unavailable. This preflight used read-only git and GitHub REST for remote/PR identity and the existing local evidence manifests. Requested model for roles A-F: GPT-6 Sol; actual model for each: **UNKNOWN**; effort for each: **UNKNOWN** (no selector exposed). Do not infer model/effort from test results.

Secret scan scope: ten modified client source/test files from `git diff --name-only -- client`, the untracked `client/src/renderer/services/livekit/device-selection.ts`, and this report (12 inputs). On the Windows Docker host, pinned `zricethezav/gitleaks:v8.24.2` ran in a Linux container with no network, read-only individual input mounts, no root `.env`, no other source directories, and `DISABLE_TELEMETRY=1`. The first invocation failed before scanning (exit 125: malformed PowerShell path conversion made duplicate `/scan/` mounts); the corrected scan exited 0, zero findings, artifact `artifacts/issues-55-58/final-after-fence/gitleaks-final-gate.json` (empty JSON array, 3 bytes). Rescan of the finished report: exit 0, zero findings, artifact `artifacts/issues-55-58/final-after-fence/gitleaks-final-report.json`. Only counts, paths, and exits were printed, not findings or tokens. Exact reproducible final-rescan command from repository root:

```powershell
$env:DISABLE_TELEMETRY='1'
$root=(Get-Location).Path
$files=@(git diff --name-only -- client) + @('client/src/renderer/services/livekit/device-selection.ts','docs/coordination/client-issues-55-58-verification.md')
$files=@($files | Sort-Object -Unique)
$mounts=@()
for($index=0; $index -lt $files.Count; $index++) { $mounts+=@('--mount',"type=bind,source=$(Join-Path $root $files[$index]),target=/scan/$index,readonly") }
docker run --rm --pull never --network none --cap-drop ALL --security-opt no-new-privileges --read-only --tmpfs /tmp:rw,noexec,nosuid,size=16m -e DISABLE_TELEMETRY=1 @mounts --mount "type=bind,source=$(Join-Path $root 'artifacts/issues-55-58/final-after-fence'),target=/evidence" --entrypoint gitleaks zricethezav/gitleaks:v8.24.2 dir --no-banner --no-color --log-level error --redact=100 --report-format json --report-path /evidence/gitleaks-final-report.json /scan
```

Existing local test commands, environment, artifact references, failed attempts, Windows/Linux limitations and structured `## Test Evidence` remain above; no acceptance claim is promoted to CI proof.

## 2026-09-27 final Role E handoff before F

The [Role E acceptance matrix](#role-e-final-acceptance-gate-2026-09-27) and
[Role E Test Evidence](#test-evidence) above are the current
decision: **#55 VERIFIED; #56 VERIFIED; #57 VERIFIED; #58 VERIFIED** against
their actual issue checklists using the specified mixed evidence. The
2026-09-26 integrator preflight and its C/D BLOCKED or PARTIAL judgments
predate the new real audio/camera A/B and local microphone lifecycle runs;
they are not the current issue acceptance decision. **Role F remains NOT RUN**:
CI provenance, integration/release authorization, native Windows/physical
platform coverage and any helper rebuild or attestations needed for F are
separate. No issue checkbox or state was changed on GitHub.

## Role F local final gate, 2026-09-27

Decision for the four issue checklists: **#55 VERIFIED, #56 VERIFIED, #57 VERIFIED,
#58 VERIFIED** as documented in the Role E matrix above. This is a local
**READY_TO_COMMIT** assessment after the final secret scan and source
stability check; it is not integration, release, native Windows
device, physical Linux device or CI approval. No commit, GitHub write, Actions
job, PR, push or merge was performed. Actual model and effort: **UNKNOWN**.

HEAD `e9fc5a04a391c326b307cf7a8c0e11ce424c25b6`, branch
`feat/issues-55-58`; `git diff --binary -- client server contracts infra |
git hash-object --stdin` = `58923e45ae587a175d719991198b42bda3e20195`.
The [post-lint before/after manifests](../../artifacts/final-regression-20260927-rolef/post-lint/)
both record 435 files and SHA-256
`c00e6760e2abadfa9cefc3d7274d9b52eb3c9f6c0728fe75e4c1fd1f4357eaa8`;
every file still matched on this pass, including nonignored untracked client
sources and all camera guest helpers. A broader before fingerprint of 438
client/server/contracts/infra and two CI workflow files is
`338ad5bdf5f41ab2f8a899e1cc8f4c70caf3a71750fcb5ad24ec6120637285b0`;
the [after fingerprint](../../artifacts/final-regression-20260927-rolef/full-source-after.json)
is identical, all 438 entries unchanged. The 151 server/contract/infra entries
in the backend baseline are unchanged. `git diff --check -- client server
contracts infra` exited 0. The coordination report is outside the source
fingerprint and was rescanned after this final edit.

### Executed local gates

From the [post-lint client manifest](../../artifacts/final-regression-20260927-rolef/post-lint/client-manifest.json),
Debian 13/Node 22.23.1 in `orbitchat-visual:ff4c44b9b8`, with read-only
source mounts and `DISABLE_TELEMETRY=1`: all 13 child exits are numeric 0,
signals null; the [package manifest](../../artifacts/final-regression-20260927-rolef/post-lint/package/client-manifest.json)
records one `linuxPackage` child exit 0, signal null, and its wrapper exit 0.
These are local process records, not CI provenance. Exact commands and logs:

| Gate | Exact child command | Outcome |
| --- | --- | --- |
| focused | `node node_modules/vitest/vitest.mjs run tests/unit/livekit-adapter.test.ts` | 44 passed, 0 failed |
| contracts | `npm run contracts:check` | exit 0 |
| format | `npm run format:check` | exit 0 |
| lint | `npm run lint` | exit 0 |
| typecheck | `npm run typecheck` | exit 0 |
| unit | `npm run test:unit` | 189 passed, 0 failed |
| component | `npm run test:component` | 40 passed, 0 failed |
| accessibility | `npm run test:a11y` | 4 passed, 0 failed |
| security | `npm run test:security` | 35 passed, 0 failed |
| coverage | `npm run test:coverage` | 268 passed, 0 failed; statements 91.36%, branches 85.29%, functions 92.24%, lines 94.68% |
| build | `npm run build` | exit 0 |
| livekitBuild | `VITE_MEDIA_ADAPTER=livekit npm run build:renderer` | exit 0 |
| packagingTests | `npm run test:packaging` | 8 passed, 0 failed, 0 skipped |
| linuxPackage | `npm run dist:linux` | exit 0; AppImage and deb built and copied |

The packaged [AppImage](../../artifacts/final-regression-20260927-rolef/post-lint/package/orbitchat_0.1.0-rc.0_x86_64.AppImage)
is 128010073 bytes, SHA-256 `fc207564b6847b6662c323048822130ff6a89d409bc3d58332197561ef5441b4`;
the [deb](../../artifacts/final-regression-20260927-rolef/post-lint/package/orbitchat_0.1.0-rc.0_amd64.deb)
is 106224156 bytes, SHA-256 `4fc6cb2ade431dc7033e367a6059b2b3261584e0fa52c9f5a59db07e955b698c`.

The suite counts overlap; do not add them. The earlier
[client manifest](../../artifacts/final-regression-20260927-rolef/client/client-manifest.json)
recorded `format` exit **1** before the formatting correction; it is historical,
not a post-lint pass. Backend [manifest](../../artifacts/final-regression-20260927-rolef/backend/backend-manifest.json)
records six numeric-zero migration/pytest exits (upgrade, check, pytest,
downgrade, reupgrade, final check); JUnit reports 203 tests, 0 failures,
0 errors and 0 skipped. Ruff check/format and Pyright exited 0. The current
backend files match that tested baseline; no backend rerun was needed.

Audio [public evidence](../../client/artifacts/visual-stack/2a0c3a5e50/public/)
reports one Playwright test passed in the current disposable Linux Xvfb/LiveKit
stack, child exit 0 with no signal and destroyed stack; the retained
[stack process record](../../artifacts/final-regression-20260927-rolef/audio-stack.json)
also reports exit 0. The post-lint wrapper rerun log independently records
one Playwright pass and child exit 0; six exported source
hashes match the post-lint snapshot. The current `node
client/scripts/run-camera-e2e.mjs` wrapper exited 0 on the Windows Docker host;
the new [camera manifest](../../client/artifacts/camera-guest/bb43640948/camera-run.json)
reports guest Playwright exit 0, all preparation/transfer/cleanup exits 0,
matching guest/current camera-spec hash and an owned private stack destroyed.
The [allowlisted camera export](../../client/artifacts/camera-guest/bb43640948/camera-actual-app.json)
contains only RGB and bounded track/sender metrics: remote red A (253,0,0),
green B (0,254,1), then red A (253,0,0) after B removal in the same call;
one live video sender/publication throughout. The export directory contains
only the metrics, runner manifest and compose override: no profile or raw
Playwright output. The guest's current start/probe helpers match their
[pre-boot attestation](../../artifacts/final-regression-20260927-rolef/guest-running-attestation.json).
The camera exporter regression suite passed 4/4 in the post-lint run.

Pinned `zricethezav/gitleaks:v8.24.2` ran `gitleaks dir --no-banner
--no-color --log-level error --redact=100 --report-format json --report-path
/evidence/gitleaks-rolef-final.json /scan` in a `docker run --rm --pull never
--network none --cap-drop ALL --security-opt no-new-privileges --read-only`
container with a private `/tmp` tmpfs, `DISABLE_TELEMETRY=1`, individual
read-only `/scan/0` through `/scan/32` mounts, and only `/evidence` writable.
The input set was `git diff --name-only -- client` plus `git ls-files --others
--exclude-standard -- client` plus this report (sorted unique): 33 files,
including ten `client/testinfra` helpers. Final rescan: numeric exit **0**,
[redacted JSON report](../../artifacts/final-regression-20260927-rolef/gitleaks-rolef-final.json)
an empty array, **0 findings**. No `.env`, secret,
profile, host GUI or host media device was mounted or accessed by these gates.
Windows native physical-device/GUI validation, Linux physical media,
Wayland/PipeWire, GPU and installed-package lifecycle remain NOT RUN;
GitHub Actions remains NOT RUN, with no CI run URL or machine provenance.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {"platform":"Linux","kind":"automated","area":"client","command":"docker run --rm --pull never --network none --cap-drop ALL --security-opt no-new-privileges --entrypoint node orbitchat-visual:ff4c44b9b8 /runner/client-gates.mjs focused contracts format lint typecheck unit component accessibility security coverage build livekitBuild packagingTests","environment":"Debian 13 Docker, Node 22.23.1, Windows Docker host, read-only source mounts, DISABLE_TELEMETRY=1","result":"PASS","exitCode":0,"source":"self-reported","artifact":"artifacts/final-regression-20260927-rolef/post-lint/client-manifest.json","reason":"13/13 current child exits 0, no signals; exact child commands and logs in manifest"},
    {"platform":"Linux","kind":"automated","area":"client","command":"npm run dist:linux","environment":"Debian 13 disposable package container, DISABLE_TELEMETRY=1","result":"PASS","exitCode":0,"source":"self-reported","artifact":"artifacts/final-regression-20260927-rolef/post-lint/package/client-manifest.json"},
    {"platform":"Linux","kind":"automated","area":"backend","command":"alembic upgrade head; alembic check; pytest -q -W error -p no:cacheprovider --junitxml=/reports/backend-junit.xml --cov=orbitchat --cov-branch --cov-report=term --cov-report=xml:/reports/backend-coverage.xml --cov-fail-under=90; alembic downgrade base; alembic upgrade head; alembic check","environment":"previous current-source backend baseline, isolated Linux Docker test services","result":"PASS","exitCode":0,"source":"self-reported","artifact":"artifacts/final-regression-20260927-rolef/backend/backend-manifest.json","reason":"6 separate child exits 0; 203 pytest tests, zero failures/errors/skips"},
    {"platform":"Linux","kind":"automated","area":"visual","command":"node client/scripts/run-visual-stack.mjs --project=dark-desktop (audio child: node node_modules/@playwright/test/cli.js test --config playwright.visual.config.ts audio-devices.spec.ts --project=dark-desktop)","environment":"ORBITCHAT_AUDIO_E2E=1, disposable Linux Xvfb/LiveKit with synthetic PulseAudio A/B devices; Windows Docker host","result":"PASS","exitCode":0,"source":"self-reported","artifact":"artifacts/final-regression-20260927-rolef/audio-stack.json","reason":"Stack exit 0; post-lint rerun 1/1 Playwright child exit 0, destroyed stack, six matching source hashes"},
    {"platform":"Linux","kind":"automated","area":"visual","command":"node client/scripts/run-camera-e2e.mjs (child: guest xvfb-run Playwright camera-devices.spec.ts)","environment":"QEMU TCG Linux guest, two synthetic video devices, real app and LiveKit; Windows Docker host; DISABLE_TELEMETRY=1","result":"PASS","exitCode":0,"source":"self-reported","artifact":"client/artifacts/camera-guest/bb43640948/camera-run.json","reason":"1/1; wrapper and guest exit 0, all cleanup exits 0; allowlisted red/green/red remote RGB"},
    {"platform":"Linux","kind":"automated","area":"client","command":"npm run format:check (initial pre-correction gate)","environment":"previous Role F client manifest","result":"FAIL","exitCode":1,"source":"self-reported","artifact":"artifacts/final-regression-20260927-rolef/client/client-manifest.json","reason":"Historical formatting failure corrected and rerun exit 0 in post-lint manifest"},
    {"platform":"Windows","kind":"automated","area":"infrastructure","command":"docker run --rm --pull never --network none --cap-drop ALL --security-opt no-new-privileges --read-only --tmpfs /tmp:rw,noexec,nosuid,size=16m -e DISABLE_TELEMETRY=1 @mounts --mount type=bind,source=<local-evidence>,target=/evidence --entrypoint gitleaks zricethezav/gitleaks:v8.24.2 dir --no-banner --no-color --log-level error --redact=100 --report-format json --report-path /evidence/gitleaks-rolef-final.json /scan","environment":"Windows Docker host, pinned Linux scanner, 33 individually mounted read-only changed client/report inputs; no .env or network","result":"PASS","exitCode":0,"source":"self-reported","artifact":"artifacts/final-regression-20260927-rolef/gitleaks-rolef-final.json","reason":"Final report rescan exit 0 and zero findings"},
    {"platform":"Windows","kind":"manual","area":"visual","command":"NOT RUN: native Windows GUI and physical media A/B","environment":"Windows host media/GUI prohibited","result":"NOT RUN","source":"self-reported","artifact":"none - not run","reason":"No isolated native Windows media environment"},
    {"platform":"Linux","kind":"manual","area":"visual","command":"NOT RUN: physical media, GPU, Wayland/PipeWire and installed package","environment":"virtual-device Linux guests only","result":"NOT RUN","source":"self-reported","artifact":"none - not run","reason":"No physical Linux device/platform coverage"},
    {"platform":"Other","kind":"automated","area":"infrastructure","command":"NOT RUN: GitHub Actions, PR or postmerge checks","environment":"local-only, authorization pending","result":"NOT RUN","source":"self-reported","artifact":"none - not run","reason":"No CI budget or orchestrator authorization for GitHub writes"}
  ],
  "limitations": ["Local-process evidence is self-reported and not CI proof", "No native Windows/physical Linux media or installed-package lifecycle", "No authorized integration merge, PR, GitHub Actions or postmerge execution"]
}
```