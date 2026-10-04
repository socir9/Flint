# Rust native runtime acceptance — 2026-10-04

The executable now owns the authenticated API, session management, WebSocket v1,
application/chat state, transfers and native media in Rust. It compiles the supplied
Slint UI. This report covers the latest requested runtime transfer; it does not
close every broader migration/hardware/updater requirement.

The default-feature build executes 15 Rust unit/security tests, 7 real HTTP/WS
fixture tests, 3 theme tests, canonical all-target/all-feature Clippy, release build and
actual headless UI/native pipeline checks. Synthetic media uses test sources,
fakesink and dummy ADM; real LiveKit transport carries PCM and changing video.
Final Ogg/Opus bytes/hash, private MP4/VP9 receiver decode and PNG avatar dimensions
are checked against the unchanged owned backend. No mock transport replaces SFU
or private object storage in that acceptance.

The optional no-default/desktop-only configurations remain available through
`python scripts/verify.py --feature-matrix`; neither is an additional shipped client.

## PR #121 CI matrix and legacy retirement

Canonical CI has one Windows and one Arch native job, plus a two-platform
GitHub API evidence gate. Test commands never continue on error. Only package/
evidence upload can continue, and its separate required publication gate fails
closed. This exposes quota as BLOCKED while preserving native process outcomes.
New artifacts retain three days; no historical GitHub artifact is deleted.

Four obsolete package-format jobs and their machine-policy entries were retired:
`windows-package`, `linux-package`, `windows-installer`, `linux-package-smoke`.
Native replacements have actually passed locally, including fresh ZIP extraction
and pacman install/start/uninstall. See [every legacy job and its coverage](rust-ci-legacy-map.md).
Retained accessibility, updater, single-instance, visual/device/PTT, Wayland and
optional physical GPU gates have incomplete native equivalence and remain enabled.

Hosted intermediate head `b5f00b6a7242d60e3946b931307579e122e35bbc`:

- [Windows native job](https://github.com/socir9/OrbitChat/actions/runs/37194455413/job/111413301944)
  completed all four native process suites successfully, including 148320 decoded
  nonzero PCM samples and 58 distinct video frames. Only artifact upload failed
  with the explicit storage-quota error; the cache post-step was consequently skipped.
- [Arch native job](https://github.com/socir9/OrbitChat/actions/runs/37194455413/job/111413301946)
  completed Cargo/UI/media/package/install/render/uninstall, then failed the service
  fixture because Docker Hub denied `minio/mc`. Upload also hit quota. Final runner
  disk had 889 MB free (99% used), so disk pressure remained a material concern.
- [Integration job](https://github.com/socir9/OrbitChat/actions/runs/37194455376/job/111413301747)
  failed pulling `minio/minio`, before service tests; upload quota is separate.

The test-only storage override now builds the official historical MinIO Linux
release with SHA-256 `7c5bd8512c6e966455b1d198209358b2d191c77a83ab377c4073281065fb855f`;
its bucket initializer uses the unchanged backend's real MinIO SDK. Root Compose,
backend CI and production images are unchanged. Linux synthetic RTC stays entirely
inside the owned test network, with loopback signaling/storage relays; it does not
bind Docker Desktop's internal bridge IP as a Windows host interface. On fresh
GitHub-hosted Linux only, unused preinstalled Android/Haskell SDKs are removed to
reserve build space; test artifacts, caches and historical results are preserved.

Final local process verification before the next hosted run: Windows's four
native suites exited 0; Arch's complete outer wrapper exited 0; service integration
exited 0 with 9/9 tests; evidence/workflow/service contracts passed 53/53.
Latest synthetic SFU counters: Windows 149760 samples/56 distinct frames, Arch
153120 samples/59 distinct frames. All media outputs are synthetic/dummy/fakesink.
A local Arch makepkg attempt emitted fakeroot diagnostics but returned 0 and passed
actual pacman install/start/dependency/uninstall checks; this is not hidden as a
hosted result. Normal visible desktop startup and physical Intel/Linux GPU/device/
portal behavior remain outside these headless checks.

Latest local Windows ZIP: 38591750 bytes, SHA-256
`0880bc2dfbfe07334cd09d935ce3747e7f0261eadabbfca9d9b2cd007d48a669`.
Latest Arch package: 28519355 bytes, SHA-256
`1dfa6c300935953844d6cf969bcfb93782d212a30b3ae3ac7865e8923945078a`.
The next hosted revision is NOT RUN at this checkpoint. PR #121 remains DRAFT.

## Historical first CI repair checkpoint

The completed hosted runs on `59b55abbd39b06af3152e62f0f2d2b23aba91937`
failed for different reasons. Integration
[job 111350014128](https://github.com/socir9/OrbitChat/actions/runs/37173127100/job/111350014128)
failed the Vite production HTTPS guard before tests began. Windows
[job 111350014283](https://github.com/socir9/OrbitChat/actions/runs/37173127150/job/111350014283)
passed the 22 Rust tests and all lint variants, then hit the 60-minute limit during
cold release compilation; package/start did not execute. Arch
[job 111350014384](https://github.com/socir9/OrbitChat/actions/runs/37173127150/job/111350014384)
has a GitHub check-run annotation explicitly reporting `No space left on device`
in the runner Worker log. Its unfinished step metadata is not a test result.
Legacy quality jobs also failed Prettier on this report before artifact upload.

Artifact-storage-quota failures followed the Integration/Windows build/test failures.
They are separate publication failures. No historical artifact was deleted.

The repair uses one shipped feature set, zero CI debug symbols/incremental state,
owned Cargo cache directories and a 120-minute cold-build allowance. Windows gets
an owned native-service fixture; Arch builds outside the image writable layer and
runs actual Rust service acceptance after package lifecycle checks. Existing
service/permission/UI integration tests stay enabled, with explicit `integration`
Vite mode and the fixture-only TLS media CSP origin. Production HTTPS/origin
validation is unchanged. No product feature is added.

Local Windows canonical verification, complete ZIP extraction/DLL inspection and
native startup/media exited 0. The new native-service fixture also exited 0 with
second-client voice decode/seek, private MP4 playback, 156000 nonzero decoded SFU
samples and 63 distinct decoded video frames. ZIP SHA-256:
`8db92b397cbd0e4761022e9a5615cffdeaab0125a4a0746fe38c7b811ac62b04`.
Prior package files are preserved in `client/native/artifacts/checkpoints/59b55ab`.

The revised hosted matrix is **NOT RUN** at this checkpoint. Local Arch cold
verification is running. The first repaired legacy integration run passed 8/9
tests and exposed the missing fixture media CSP origin. Its corrected rerun
`989874c09d` passed all 9 tests and exited 0. The 52 evidence/workflow/service
contract tests also exited 0. Pending hosted/Arch checks are not PASS. PR #121 stays DRAFT.

Actual live Slint callbacks register a user, create/select a community/channel,
send from the keyboard, pin/reveal a message and change the displayed clock. The
rendered screenshot was visually inspected. Source intent/epoch tests ensure old
accepted-call replay cannot enable a microphone or end a new attempt.

The original 49-file source checkpoint was rechecked and matched. Work is isolated
in feat/slint-rust-client. Backend, production and original owner worktree remain
unchanged. Serena performed real Rust symbol edits; Graphify was rebuilt from Rust
AST (456 nodes, 1244 edges after runtime changes). CodeAct's actual inventory
and the official GitHub MCP bridge are described in the earlier migration report.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "node ../../.github/scripts/test-evidence.mjs run artifacts/evidence/windows-rust.json -- pwsh -NoProfile -File scripts/verify-windows.ps1; node ../../.github/scripts/test-evidence.mjs run artifacts/evidence/windows-rust-package.json -- python scripts/package.py windows; node ../../.github/scripts/test-evidence.mjs run artifacts/evidence/windows-rust-portable.json -- python scripts/verify-windows-package.py; node ../../.github/scripts/test-evidence.mjs run artifacts/evidence/windows-rust-api.json -- pwsh -NoProfile -File scripts/verify-windows-api.ps1; python scripts/prepare-ci-artifact.py windows",
      "environment": "Windows 11 Rust 1.98.0; owned native services; actual ZIP extraction; no physical media or visible GUI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/evidence/windows-rust*.json; ci-upload/windows; PCM 149760/video distinct frames 56"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "ORBITCHAT_NATIVE_TARGET_VOLUME=orbitchat-rust-ci-target-pr121-20261004 ORBITCHAT_NATIVE_CARGO_VOLUME=orbitchat-rust-ci-cargo-pr121-20261004 node .github/scripts/test-evidence.mjs run client/native/artifacts/evidence/arch-platform.json -- python client/native/scripts/run-arch-ci.py; python client/native/scripts/prepare-ci-artifact.py arch",
      "environment": "Arch Rust 1.99.0 in Docker Desktop Linux; owned volume caches; canonical zero-debug/incremental CI settings; internal fixture RTC",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/evidence/arch-platform.json; ci-upload/arch; PCM 153120/video distinct frames 59"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "ORBITCHAT_VISUAL_PLATFORM=linux ORBITCHAT_E2E_SUITE=integration node .github/scripts/test-evidence.mjs run client/artifacts/integration-process.json -- node client/scripts/run-visual-stack.mjs",
      "environment": "Owned Linux services/browser fixture; verified official MinIO release image and real SDK bucket creation",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/artifacts/integration-process.json; client/artifacts/visual-stack/4a7b0b37f6/public; 9/9 tests"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "node --test .github/scripts/test-evidence.test.mjs .github/scripts/verify-machine-evidence.test.mjs client/scripts/workflow-contract.test.mjs client/scripts/windows-services.test.mjs",
      "environment": "Windows Node 22.16.0; actual negative/positive provenance and workflow tests",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/ci-diagnostics/contracts-stage2-green.log; 53/53"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "ORBITCHAT_VISUAL_PLATFORM=linux ORBITCHAT_E2E_SUITE=integration node client/scripts/run-visual-stack.mjs",
      "environment": "Docker Desktop Linux Compose/browser fixture; integration Vite mode and explicit TLS media CSP; no host devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/artifacts/visual-stack/989874c09d/public; 9/9 tests; own fixture cleanup completed"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "node --test .github/scripts/test-evidence.test.mjs .github/scripts/verify-machine-evidence.test.mjs client/scripts/workflow-contract.test.mjs client/scripts/windows-services.test.mjs",
      "environment": "Windows 11 Node 22.16.0; deterministic evidence/workflow and owned-service safety tests",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/ci-diagnostics/contracts-stage1-final.log; 52/52 tests"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -File scripts/verify-windows.ps1; python scripts/package.py windows; python scripts/verify-windows-package.py",
      "environment": "PR121 repair worktree; Windows 11; Rust 1.98.0; private SDK/MSVC runtime; headless/synthetic only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/verification.json; portable-verification.json; ZIP SHA256 8db92b397cbd0e4761022e9a5615cffdeaab0125a4a0746fe38c7b811ac62b04"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "pwsh -NoProfile -File scripts/verify-windows-api.ps1",
      "environment": "Owned native Windows services; fresh synthetic accounts; dummy ADM/fakesink; no production or physical devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Native fixture d7bcb9a982; decoded samples 156000; video frames/distinct hashes 63; second-client voice/video playback; services stopped"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "python client/native/scripts/run-arch-ci.py",
      "environment": "New owned Docker volumes; Arch Rust 1.99.0; CI flags; cold build in progress",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none - full revised matrix has not completed",
      "reason": "Docker Desktop bind-cache extraction failed ENOMEM; volume-based verification is running"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "ORBITCHAT_VISUAL_PLATFORM=linux ORBITCHAT_E2E_SUITE=integration node client/scripts/run-visual-stack.mjs",
      "environment": "Disposable Linux Compose/browser fixture; repaired Vite mode; no host devices",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client/artifacts/visual-stack/86b3014254/public",
      "reason": "8 passed; direct media timed out because fixture CSP lacked its explicit TLS media origin; corrected rerun pending"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "& scripts/native-cargo.ps1 -CommandArguments @('python','scripts/verify.py','--output','artifacts/windows-native-runtime.json')",
      "environment": "Windows 11 x86_64; Rust 1.98.0; MSVC 14.44; official private GStreamer 1.28.7 SDK; headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/windows-native-runtime.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker start -a orbitchat-rust-runtime-arch-20261004 (owned Arch container runs bash scripts/verify-arch.sh)",
      "environment": "Arch Linux x86_64, Rust 1.99.0, clang, Docker; no host devices/display; named Cargo/target volumes",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/arch-verification.json; client/native/artifacts/evidence/arch-*.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "& scripts/native-cargo.ps1 -CargoArguments @('run','--locked','--','--verify-api','artifacts/backend-test/owner.json')",
      "environment": "Owned orbitchat-rust-919f4720eb Docker backend/MinIO/LiveKit; synthetic accounts/media, dummy ADM; no production",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/docs/verification/rust-native-runtime.md; private Ogg/MP4/PNG and actual RTC receiver assertions"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "& scripts/native-cargo.ps1 -CommandArguments @('target/debug/orbitchat.exe','--verify-live-ui','artifacts/backend-test/owner.json')",
      "environment": "Real Slint software event loop and callbacks, actual owned backend, ephemeral preferences; no visible host window",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/live-rust-ui-windows.png"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "docker run --rm --network container:orbitchat-rust-919f4720eb-api-1 -v \"I:/orbi chat/.worktrees/slint-rust-client:/workspace\" -v orbitchat-slint-arch-target-20261003:/build -w /workspace/client/native -e DISABLE_TELEMETRY=1 -e CARGO_TARGET_DIR=/build orbitchat-rust-media-arch:20261004 python scripts/verify-backend-linux.py",
      "environment": "Owned API network namespace; temporary loopback relays to owned MinIO/LiveKit; Arch native executable; dummy ADM",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/docs/verification/rust-native-runtime.md; real API and live headless UI assertions"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "& scripts/native-cargo.ps1 -CommandArguments @('target/release/orbitchat.exe','--gpu-probe','artifacts/runtime-amd.png','amd')",
      "environment": "Actual AMD Radeon RX 9060 XT, Vulkan, offscreen Slint FemtoVG/WGPU30; no desktop capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/runtime-amd.png; 1024000 pixels, actual_hardware=true"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "python scripts/verify-windows-package.py (initial complete ZIP)",
      "environment": "Extracted complete package; development SDK removed from PATH",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client/docs/verification/rust-native-runtime.md",
      "reason": "Headless UI passed; media initialization incorrectly treated registry_scan_path=false as failure even when registry was unchanged. Corrected using actual factory availability; final package rerun recorded below."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "--verify-api with native VP8/WebM upload fixture",
      "environment": "Unchanged owned backend; actual valid generated WebM and native local decoder",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/coordination/client-contract-requests.md",
      "reason": "Backend returned 422 content_type_mismatch. Strict validation remains enabled; native private video acceptance uses MP4/VP9."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "Initial --verify-live-ui keyboard-first-character assertion",
      "environment": "Headless live Slint UI after dynamic channel creation",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client/docs/verification/rust-native-runtime.md",
      "reason": "Composer was not materialized/focused before first key. UI initialization/focus and test rendering were corrected; the full live flow subsequently passed."
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "integration",
      "command": "Physical microphone/camera/speaker/screen sharing, Intel hardware and native OS/DPI/IME/PTT acceptance",
      "environment": "Not exercised: automation is restricted to headless/synthetic; no Intel adapter available",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "docs/migration/requirements-map.md",
      "reason": "No physical device, capture or visible-host-GUI access; compiled capabilities are not hardware proof."
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "integration",
      "command": "Physical AMD/Intel, microphone/camera/output, Wayland portal and hotplug/device preview acceptance",
      "environment": "Isolated Arch container without host device/display/session passthrough",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "docs/architecture/media-playback.md",
      "reason": "No physical devices/desktop portal in this test environment."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "& scripts/native-cargo.ps1 -CommandArguments @('python','scripts/package.py','windows'); & scripts/native-cargo.ps1 -CommandArguments @('python','scripts/verify-windows-package.py')",
      "environment": "Actual complete extracted ZIP; PATH contains only extracted package and System32; private registry",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/portable-verification.json; native runtime ZIP; 26 selected plugins / 32 DLLs / no JS/Python runtime"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "bash scripts/verify-arch.sh: makepkg, pacman -U, /usr/bin/orbitchat-rust --verify-ui, --verify-media, --gpu-probe artifacts/arch-wgpu-software.png cpu, ldd, pacman -R",
      "environment": "Owned Arch container; real pacman package; no host graphics/media/display devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/distribution/arch/orbitchat-rust-0.1.0-2-x86_64.pkg.tar.zst; artifacts/evidence/arch-*.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "& scripts/native-cargo.ps1 -CommandArguments @('target/release/orbitchat.exe','--verify-api','artifacts/backend-test/owner.json'); --verify-live-ui artifacts/backend-test/owner.json",
      "environment": "Final release binary; actual owned backend/MinIO/LiveKit; synthetic sources only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/live-rust-ui-windows.png; actual RTC nonzero samples 154080, decoded frames 57, distinct hashes 57; private MP4/PNG passed"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "docker run --rm --network container:orbitchat-rust-919f4720eb-api-1 -v \"I:/orbi chat/.worktrees/slint-rust-client:/workspace\" -v orbitchat-slint-arch-target-20261003:/build -w /workspace/client/native -e DISABLE_TELEMETRY=1 -e CARGO_TARGET_DIR=/build orbitchat-rust-media-arch:20261004 python scripts/verify-backend-linux.py",
      "environment": "Final Arch release binary; owned API namespace; no host devices; dummy ADM",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/live-rust-ui-linux.png; RTC nonzero samples 150720, decoded frames/distinct hashes 59; private MP4/PNG and real UI passed"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "python client/native/scripts/check-checkpoint.py 'I:/orbi chat' 'I:/orbi chat/.tmp/slint-rust-checkpoint-20261003'",
      "environment": "Original owner checkout and allowlisted source backup; source-only SHA-256 comparison",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Original 49 files and checkpoint copies matched; no user data copied"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "Prior Client workflow run 37160294927 on df58dc86e420197776c90608f96dfcd6e93a533f",
      "environment": "GitHub Actions; prior UI/build milestone, not the new runtime branch head",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "https://github.com/socir9/OrbitChat/actions/runs/37160294927",
      "ci": "https://github.com/socir9/OrbitChat/actions/runs/37160294927",
      "reason": "Hosted run completed with failure. Previously observed artifact-storage quota and legacy updater checks are not silently treated as green; new runtime run is recorded after push."
    }
  ],
  "limitations": [
    "Local commands and exit codes are process evidence, not hosted CI authority; PR text is self-reported.",
    "Rust owns API, realtime and media runtime; native C/C++ libraries are dependencies. Neither package ships Node/Electron/Python runtime.",
    "WebM local decoding works, but the existing backend detector rejects the generated WebM. MP4 is used for private end-to-end video.",
    "No production/backend code change, automatic merge/review, branch deletion, historical artifact deletion, host GUI or physical media access.",
    "Protected OS vault adapters, source/device selection, camera/sharing and transfer UI are implemented; actual OS protected-store/device/portal/hotplug acceptance is narrower than synthetic tests.",
    "Comparable OS RAM benchmark, persistent encrypted drafts, complete remote-tile UX, system audio sharing, native signed updater and legacy removal are separate broader migration gates.",
    "AMD Windows Vulkan was executed; Intel and Linux physical GPU capability are not verified."
  ]
}
```

## Historical 59b55ab local artifacts

| Platform | Artifact                                                                                                                  |    Bytes | SHA-256                                                            |
| -------- | ------------------------------------------------------------------------------------------------------------------------- | -------: | ------------------------------------------------------------------ |
| Windows  | `client/native/artifacts/checkpoints/59b55ab/distribution/windows/OrbitChat-Rust-0.1.0-native-runtime-windows-x86_64.zip` | 38591569 | `c0fc736d1d5522f395a4d5e8ec3cad6b1ee2f4ed566affff283a670398fc1c26` |
| Arch     | `client/native/artifacts/checkpoints/59b55ab/distribution/arch/orbitchat-rust-0.1.0-2-x86_64.pkg.tar.zst`                 | 28532481 | `4c3cc5bc41dd928c0d18174c21cda73b94cab4bf4cc77a1d53f828cd8cdc22cb` |

The complete Windows ZIP passed real extracted native UI/media without the SDK. The Arch package passed install, native media, offscreen CPU WGPU, dependency inspection and removal. The final synthetic SFU counters are sampled after observers are drained. Windows AMD hardware rendered 1024000 actual offscreen pixels through Vulkan; Intel was not available. The earlier source-only package checkpoints remain on disk.
