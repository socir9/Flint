# PR #121 local validation

Current policy: `HOSTED_CI: NOT USED FOR VALIDATION`. All commands below execute
on the local Windows host or in its owned Linux containers. No workflow dispatch,
retry, artifact upload, production change or historical artifact deletion is part
of this procedure. PR #121 remains draft; broader migration parity is still open.

Use the existing verification scripts from the PR worktree. Run one matrix at a
time when it shares output paths or Cargo volumes. Preserve the previous contents
of `client/native/artifacts/{evidence,distribution,ci-upload}` and top-level native
JSON/PNG reports in a new checkpoint directory before rerunning. Backend fixtures
already create unique owned directories. Do not publish their raw configuration
or service logs.

## Arch on local Docker

Requirements: Docker with Linux containers, Python and Node on the host. No host
display, media devices or desktop session is mounted. Run from the repository
root in PowerShell; check every process exit before proceeding:

```powershell
$env:DISABLE_TELEMETRY = '1'
$env:ORBITCHAT_SOURCE_SHA = (git rev-parse HEAD).Trim()
$env:ORBITCHAT_NATIVE_TARGET_VOLUME = 'orbitchat-rust-ci-target-pr121-20261004'
$env:ORBITCHAT_NATIVE_CARGO_VOLUME = 'orbitchat-rust-ci-cargo-pr121-20261004'
$env:ORBITCHAT_EVIDENCE_SUITE = 'native-platform'
docker build -t orbitchat-slint-arch -f client/native/packaging/Dockerfile.arch client/native/packaging
if ($LASTEXITCODE) { throw 'Arch environment build failed' }
node .github/scripts/test-evidence.mjs run client/native/artifacts/evidence/arch-platform.json -- python client/native/scripts/run-arch-ci.py
if ($LASTEXITCODE) { throw 'Arch local matrix failed; inspect the first failing command' }
python client/native/scripts/prepare-ci-artifact.py arch
if ($LASTEXITCODE) { throw 'Arch evidence staging failed' }
```

The explicit volume names reuse this workstation's existing cache. On a new
workstation Docker creates these named volumes and the first build is cold.
Never prune them as a test step. Cargo still checks current source and lockfile;
the matrix executes tests, package creation and runtime checks on every run.
`prepare-ci-artifact.py` only copies allowlisted local output; it uploads nothing.

The single native matrix includes fmt/check/test/clippy, three theme tests, release
build, actual headless Slint callbacks, synthetic media, pacman package creation,
install/start/dependency checks, CPU Vulkan pixel assertions and uninstall. It
then starts a fresh Compose fixture for real two-account HTTP/WebSocket/private
uploads/playback/LiveKit PCM and changing-frame assertions, plus live headless UI.
CPU Vulkan is software rendering; it is not AMD/Intel hardware evidence.

## Native Windows

Requirements: local Rust/MSVC, Python, Node, PowerShell 7 and the already prepared
private GStreamer SDK under `.tmp/native-deps/gstreamer`. Use the verified SDK
preparation instructions/script for a new machine; no global media installation
is needed. The API runner uses owned native Windows service processes and local
synthetic accounts; it installs no OS services or visible application windows.

From `client/native` in PowerShell:

```powershell
$env:DISABLE_TELEMETRY = '1'
$env:ORBITCHAT_SOURCE_SHA = (git rev-parse HEAD).Trim()
$env:CARGO_INCREMENTAL = '0'
$env:CARGO_PROFILE_DEV_DEBUG = '0'
$env:CARGO_PROFILE_TEST_DEBUG = '0'
$env:CARGO_BUILD_JOBS = '4'
$env:ORBITCHAT_EVIDENCE_SUITE = 'native-quality-runtime'
node ../../.github/scripts/test-evidence.mjs run artifacts/evidence/windows-rust.json -- pwsh -NoProfile -File scripts/verify-windows.ps1
if ($LASTEXITCODE) { throw 'Windows quality/runtime failed' }
$env:ORBITCHAT_EVIDENCE_SUITE = 'native-package'
node ../../.github/scripts/test-evidence.mjs run artifacts/evidence/windows-rust-package.json -- python scripts/package.py windows
if ($LASTEXITCODE) { throw 'Windows package failed' }
$env:ORBITCHAT_EVIDENCE_SUITE = 'native-installed-start'
node ../../.github/scripts/test-evidence.mjs run artifacts/evidence/windows-rust-portable.json -- python scripts/verify-windows-package.py
if ($LASTEXITCODE) { throw 'Extracted Windows runtime failed' }
$env:ORBITCHAT_EVIDENCE_SUITE = 'native-api-rtc'
node ../../.github/scripts/test-evidence.mjs run artifacts/evidence/windows-rust-api.json -- pwsh -NoProfile -File scripts/verify-windows-api.ps1
if ($LASTEXITCODE) { throw 'Windows API/RTC failed' }
python scripts/prepare-ci-artifact.py windows
if ($LASTEXITCODE) { throw 'Windows evidence staging failed' }
```

Keep these Cargo profile settings stable to reuse local intermediates. The first
build after changing them recompiles dependencies. ZIP acceptance extracts into
a fresh temporary directory, removes the development SDK from PATH, checks normal
and delayed PE imports, then starts native Slint/media with synthetic sources.
Startup here means the headless verification entry points, not visible-desktop UX.

## Independent service integration and workflow contracts

From the repository root, use a fresh output path for each run:

```powershell
$env:CI = '1'
$env:DISABLE_TELEMETRY = '1'
$env:ORBITCHAT_VISUAL_PLATFORM = 'linux'
$env:ORBITCHAT_E2E_SUITE = 'integration'
$env:ORBITCHAT_EVIDENCE_SUITE = 'real-service-integration'
docker compose --env-file .env.example -f compose.yaml -f compose.test.yaml config --quiet
if ($LASTEXITCODE) { throw 'Compose validation failed' }
$runId = [DateTime]::UtcNow.ToString('yyyyMMddTHHmmssfffZ')
node .github/scripts/test-evidence.mjs run "client/native/artifacts/local-validation/$runId/integration-process.json" -- node client/scripts/run-visual-stack.mjs
if ($LASTEXITCODE) { throw 'Local service integration failed' }
node --test .github/scripts/test-evidence.test.mjs .github/scripts/verify-machine-evidence.test.mjs client/scripts/workflow-contract.test.mjs client/scripts/windows-services.test.mjs
if ($LASTEXITCODE) { throw 'Evidence/workflow contracts failed' }
```

`CI=1` selects deterministic headless behavior; it does not run hosted CI.
Do not fabricate `GITHUB_ACTIONS`, run/job IDs or artifact identities. Local
manifests retain `source: local-process`, and PR/report prose is self-reported.
The independent nine-test service suite is retained because it covers more
permission/moderation/session behavior than the native core scenario.

## Current execution record

Source: `05a7f1b89e66ca01408d8d9afa93e1b9ca2ef96b` before documentation updates.
Evidence directory: `client/native/artifacts/local-validation/20261004T144945Z`.
Arch: PASS, 81.187s with warm cache, including environment build and staging.
Independent service integration: PASS, 9/9, 202.687s including Compose validation,
image build, service startup and cleanup. Process manifests record actual exit 0.
The repeat Arch run in `20261004T145504Z-arch-repeat` passed in 91.047s with fresh
services/accounts: 153600 nonzero PCM samples and 60 distinct decoded video frames.
Both Arch runs rendered 1024000 offscreen CPU-Vulkan pixels with 1204 colors.
The first Arch run received 150720 PCM samples and 60 distinct frames. Counts are
measured, not deterministic exact-count assertions; nonzero audio and changing
received frames are required. Timings describe this warm workstation only.

Local evidence/workflow contracts: 53/53 PASS. Local static actionlint: PASS.
The first new-report Prettier check requested Markdown formatting; that formatting
was applied and the final check passed. No runtime change resulted.
Retained Windows updater regression tests: 27/27 PASS with canonical owned TEMP/TMP;
these exercise the legacy updater and do not establish native updater parity.
Original owner checkpoint: all 49 source hashes still match.

Windows completed the full matrix in 551.156s on the first run (including the
changed-profile dependency rebuild), then 55.922s on the warm repeat in
`20261004T145954Z-windows-repeat`. Both runs passed all four suites, 22 Rust tests,
three theme tests and extracted-package startup with 58 bundled DLLs and the SDK
removed from PATH. Actual SFU receiver counts: 155520 PCM samples/60 distinct
frames, then 156480 PCM samples/64 distinct frames (81 received frames).
Independent integration repeated 9/9 PASS in 128.750s in
`20261004T145839Z-integration-repeat`. Its lifecycle report confirms complete owned
resource cleanup; the transient Docker stop diagnostic did not leave resources.
No task-owned service/build process remained at the final local inspection.

Additional local Windows offscreen rendering: AMD Radeon RX 9060 XT, Vulkan,
`actual_hardware: true`, 1024000 pixels and 1054 colors. The OS adapter inventory
reported only that AMD adapter; Intel was not tested. Headless Slint screenshots
from both OSes were also inspected; this is not visible-desktop acceptance.

`LOCAL_VALIDATION: PASS` for the requested canonical matrix, twice on each target.
`HOSTED_CI: NOT USED FOR VALIDATION`. Historical publication quota has no role in
these results. Native signing/updater, full accessibility/Wayland/device acceptance,
Intel/Linux physical GPU and comparable RAM benchmarks remain outside this result.
No further legacy gate was removed in this local-only continuation. The four
earlier package/install replacements and all retained gates are mapped in
[the legacy inventory](rust-ci-legacy-map.md).

Latest retained package copies (timestamps can change archive bytes between runs;
bit-for-bit reproducible archives are not claimed):

| Package                                                                                          |    Bytes | SHA-256                                                            |
| ------------------------------------------------------------------------------------------------ | -------: | ------------------------------------------------------------------ |
| `20261004T145954Z-windows-repeat/windows/OrbitChat-Rust-0.1.0-native-runtime-windows-x86_64.zip` | 38591750 | `b9679b91f8834d83c50dd551dc7f829baa903c49835aea1b9a5e0f50b99c7e34` |
| `20261004T145504Z-arch-repeat/arch/orbitchat-rust-0.1.0-2-x86_64.pkg.tar.zst`                    | 28519202 | `38a8af1b63a37ffc0070fe1a422890ee3ac4855155c7bcd3cc0f733389064e7b` |

Paths in the table are relative to `client/native/artifacts/local-validation/`.
Earlier package copies and failed/historical evidence remain preserved.
PR #121: DRAFT; ready to mark ready: NO; merge recommendation: NO.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "node ../../.github/scripts/test-evidence.mjs run artifacts/evidence/windows-rust.json -- pwsh -NoProfile -File scripts/verify-windows.ps1",
      "environment": "Local Windows 11 x86_64; Rust 1.98.0/MSVC; private GStreamer 1.28.7; Node 22.16.0; Python 3.10.11 orchestration; Cargo incremental/dev-debug/test-debug=0; cwd client/native",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/local-validation/20261004T145954Z-windows-repeat/windows/windows-rust.json; verification.json; windows.log; 22 Rust and 3 theme tests; second quality/runtime suite 8.625s"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "node ../../.github/scripts/test-evidence.mjs run artifacts/evidence/windows-rust-package.json -- python scripts/package.py windows; node ../../.github/scripts/test-evidence.mjs run artifacts/evidence/windows-rust-portable.json -- python scripts/verify-windows-package.py",
      "environment": "Local Windows; cwd client/native; sequential commands, each exit checked; new ZIP extraction with SDK removed from PATH",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/local-validation/20261004T145954Z-windows-repeat/windows/; complete 58-DLL closure, notices, extracted Slint/native synthetic media start; both runs passed"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "node ../../.github/scripts/test-evidence.mjs run artifacts/evidence/windows-rust-api.json -- pwsh -NoProfile -File scripts/verify-windows-api.ps1",
      "environment": "Local Windows; cwd client/native; fresh owned native backend/storage/SFU processes and synthetic accounts; no real devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/local-validation/20261004T145954Z-windows-repeat/windows/windows-rust-api.json; windows.log; real HTTP/WS/private Ogg/MP4/PNG, decoded playback, 156480 nonzero PCM samples, 64 distinct frames, headless live UI; process cleanup passed"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker build -t orbitchat-slint-arch -f client/native/packaging/Dockerfile.arch client/native/packaging; node .github/scripts/test-evidence.mjs run client/native/artifacts/evidence/arch-platform.json -- python client/native/scripts/run-arch-ci.py; python client/native/scripts/prepare-ci-artifact.py arch",
      "environment": "Local Docker Arch; sequential commands with exit checks; owned persistent orbitchat-rust-ci-{target,cargo}-pr121-20261004 volumes; no host display/devices; fresh Compose fixture per run",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/local-validation/20261004T145504Z-arch-repeat/arch/ and arch.log; all Cargo/Slint/media/package/install/start/uninstall checks; HTTP/WS/private playback; 153600 PCM samples, 60 distinct frames; 1024000 CPU-Vulkan pixels; second full run 91.047s"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "docker compose --env-file .env.example -f compose.yaml -f compose.test.yaml config --quiet; node .github/scripts/test-evidence.mjs run \"I:\\orbi chat\\.worktrees\\slint-rust-client\\client\\native\\artifacts\\local-validation\\20261004T145839Z-integration-repeat\\integration-process.json\" -- node client/scripts/run-visual-stack.mjs",
      "environment": "Local Docker; CI=1, ORBITCHAT_VISUAL_PLATFORM=linux, ORBITCHAT_E2E_SUITE=integration; owned Compose services and two synthetic clients; no hosted runner",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/local-validation/20261004T144945Z/integration-steps.json; 20261004T145839Z-integration-repeat/integration-process.json and integration.log; 9/9 on both runs; client/artifacts/visual-stack/d864505cd7/public/lifecycle.json confirms cleanup"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "node ../../.github/scripts/test-evidence.mjs run artifacts/local-validation/20261004T144945Z/windows-amd-process.json -- pwsh -NoProfile -Command \"& ./scripts/native-cargo.ps1 -CommandArguments @('target/release/orbitchat.exe','--gpu-probe','artifacts/local-validation/20261004T144945Z/windows-amd.png','amd')\"",
      "environment": "Local Windows AMD Radeon RX 9060 XT; actual offscreen Vulkan hardware render; cwd client/native; no host screen capture/window",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/local-validation/20261004T144945Z/windows-amd-process.json, windows-amd.log and windows-amd.png; 1024000 pixels, 1054 colors, actual_hardware=true"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "node --test .github/scripts/test-evidence.test.mjs .github/scripts/verify-machine-evidence.test.mjs client/scripts/workflow-contract.test.mjs client/scripts/windows-services.test.mjs",
      "environment": "Local Node 22.16.0; no workflow run or GitHub API evidence claim",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/local-validation/20261004T144945Z/contracts.log; 53/53"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": ".tmp/verified-tools/actionlint/v1.7.12/actionlint.exe -shellcheck= -pyflakes= .github/workflows/client.yml .github/workflows/integration.yml",
      "environment": "Local verified actionlint; static workflow syntax/semantics only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Local terminal exit 0, no diagnostics; workflow files unchanged in this continuation"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "node client/node_modules/vitest/vitest.mjs run --root client tests/unit/update-controller-flow.test.ts tests/unit/update-download.test.ts tests/unit/update-version-floor.test.ts",
      "environment": "Local headless Windows; TEMP/TMP resolved to owned .tmp/pr121-canonical-temp; CI=1; legacy reference updater",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/local-validation/20261004T144945Z/legacy-updater.log; 27/27; not native updater equivalence"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "python client/native/scripts/check-checkpoint.py 'I:/orbi chat' 'I:/orbi chat/.tmp/slint-rust-checkpoint-20261003'",
      "environment": "Local source-only original owner checkpoint comparison",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Terminal exit 0; 49 original source files and checkpoint copies matched"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "orbitchat.exe --gpu-probe artifacts/intel.png intel",
      "environment": "Local Windows hardware inventory reports only AMD RX 9060 XT",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none - Intel adapter unavailable",
      "reason": "No Intel GPU is available on this workstation; AMD or software rendering cannot prove Intel execution."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "orbitchat-rust --gpu-probe artifacts/linux-hardware.png amd",
      "environment": "Owned local Arch container uses llvmpipe with no physical GPU passthrough",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none - physical Linux GPU not exposed",
      "reason": "Actual CPU Vulkan was tested; no Linux AMD/Intel hardware result is claimed."
    }
  ],
  "limitations": [
    "All active validation is local. HOSTED_CI: NOT USED FOR VALIDATION. Automatic runs after a ready commit push are not awaited or used to determine these results.",
    "Source/runtime/workflows tested: 05a7f1b89e66ca01408d8d9afa93e1b9ca2ef96b; subsequent changes are documentation only. Local process manifests are not hosted machine proof; this report is self-reported.",
    "First and repeated Windows, Arch and service matrices exited 0. Cache affects duration, not whether the tests execute; these timings are not a cold-build or cross-machine performance benchmark.",
    "Startup and screenshots use actual headless Slint entry points. Visible OS UX, physical media, Wayland portal, full accessibility, native signed updater/signing and comparative RAM acceptance remain unverified/outside this CI-only task.",
    "Historical retained legacy UI/security/audit failures are documented in rust-native-runtime.md. This continuation does not rerun or declare the entire legacy client suite green, and removes no additional legacy coverage.",
    "Historical artifacts, original owner sources and production state are preserved. Fresh disposable fixtures alone initialize their databases. PR #121 remains draft; no merge."
  ]
}
```
