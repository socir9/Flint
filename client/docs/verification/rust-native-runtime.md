> Private release continuation (2026-10-06): explicit private-self-signed trust,
> actual RSA3072/CNG certificate and DPAPI Ed25519 provider, OS verification and
> credential-separated native release flow. Public-production policy stays strict.
> See client/docs/verification/private-self-signed-release.md. Final SHA/acceptance
> derive from final local process manifests; second physical host is not inferred.

# Rust native runtime acceptance — 2026-10-05

## Production release continuation - 2026-10-05

Rust/Slint remains canonical; the 08e1889 acceptance below is historical after
these release/updater changes. Production PFX/certificate and Ed25519 material
are unavailable by operator confirmation. No substitute production PFX exists.
The canonical local flow, public configuration, signing/key rotation, atomic
publication, startup/rollback recovery and actual native two-version acceptance
are documented in [native production release](rust-production-release.md).

HOSTED_CI: NOT USED FOR VALIDATION. The final clean-source Windows x2, Arch x2
and Integration x2 receipts are written to
`client/native/artifacts/production-final-20261005/{platform}-{run}/manifest.json`;
actual updater receipts use `updater-final-windows` and `updater-final-arch`.
Only recorded process exits determine PASS; the final PR report binds them to
the exact merged HEAD. Physical device/Intel/Linux physical GPU/Wayland and real
production certificate acceptance remain distinct from controlled software tests.


## Final migration readiness phase

**LOCAL_VALIDATION: PASS - Windows 2/2, Arch 2/2, Integration 2/2.**
Validated implementation/retirement: `e4e7d06e9ab92a43da140bc4a25fc9fd0760d2c7`; clean committed source, all process
exits 0. HOSTED_CI: NOT USED FOR VALIDATION. The final readiness HEAD is repeated locally
again before push, with exact final SHA/exits in
`client/native/artifacts/final-readiness-reported-20261005/` and PR #121 evidence.
The older checkpoints below are historical, not substitutes for this final matrix.

Native persistent drafts/profile/account isolation, canonical moderation/admin UI
and realtime refresh, visibility-gated unread, focused physical-key PTT and
synthetic live device/failure cleanup have required Rust/Slint replacements.
Drafts and corruption quarantine are plaintext at rest with bounds/atomic saves;
account-scoped paths/epochs and logout cleanup prevent cross-account state.
Headless accessibility covers keyboard/modal/Escape/labels/contrast/scale/disabled
and visible focus. Actual physical devices, screen readers/IME and host Wayland
portal permission/frames remain NOT RUN; focused native portal contracts remain.

The exact 417-row inventory retired 259 obsolete physical files and 18 old CI
sections. Sixty historical PNGs and three shared generated types were relocated
with SHA256 verification. Shared contracts/generator, backend/server/Compose,
deployment and relevant fixture/security/provenance tools were preserved.
Minimal npm supports developer tools only. Both final packages pass namespace/
dependency/start audits with no Electron/React/Vite/Node/application JS or browser
media runtime. Windows and Arch repeat quality/tests/release/package/start plus
real API/WS/private voice/video/SFU; Arch includes pacman install/uninstall,
private guest desktop protocols, updater transactions and CPU Vulkan/WGPU.
Integration independently runs real two-account native/API/UI/media assertions.

All 33 final Slint PNGs (11 views x 3 sizes) were actually opened; no blocking
layout issue found. Exact commands/exits/hashes/artifact paths, old/new job map,
retained-group reasons and limitations are in the final coverage report.
VAD #122 (POST-MERGE FEATURE), detailed RTC #123 (POST-MERGE DIAGNOSTICS)
and preview #124 (POST-MERGE OPTIONAL UX/PRIVACY FEATURE) are explicitly deferred;
compact reference vectors remain, without the whole legacy client.

Actual Authenticode release, production updater trust/feed and external branch/
protected environment settings are not verified locally. Physical Intel/Linux
GPU/audio/camera/hotplug/host Wayland/shell/assistive/IME remain NOT RUN. Hardware
unavailability alone does not block Ready under the operator's rule. No hosted
workflow dispatch/retry, GitHub artifact cleanup, historical host-report deletion, merge or production action.

[Final matrix, runtime audit and Test Evidence](rust-final-coverage.md).

Quantitative Rust line/branch coverage is **NOT MEASURED**; the operator deferred
measurement and the historical85%/critical-branch numerical gate to
[#125](https://github.com/socir9/OrbitChat/issues/125), preserving every required
behavior/security test. The shared Arch gate now requires unfiltered RustSec for
the entire Windows/Linux Cargo.lock and both retained npm tool audits (dev included,
high/critical blocking). Actual audit exits:0/0/0; RustSec0vulnerabilities with3
visible unmaintained warnings. Generator brace-expansion2.1.4 HIGH was fixed with
a targeted2.1.7 lock update. C/C++ SDK/OS advisories are outside these auditors.

## Historical P9–P11 local acceptance

**Validated code: `df91dd8087708869cd14fdd410205aeba2d0e9b5`. LOCAL_VALIDATION: PASS — Windows 2/2,
Arch 2/2, Integration 2/2.** The six final matrices ran after eligible cleanup.
Windows: 67.844s / 65.687s. Arch: 95.656s / 93.672s. Integration: 9/9 tests in
120.688s / 101.703s. Quality, 62 regular Rust tests, native Slint/control/media,
Release packages, clean package/install/start/uninstall and actual two-account
HTTP/WS/private uploads/voice/video/SFU PCM-frame assertions executed locally.
Arch additionally exercised private D-Bus/Xvfb protocols and CPU Vulkan/WGPU.

[Final exact commands, process manifests, package hashes and limitations](rust-final-local.md).
Report-only commits after this code checkpoint do not change executable/test inputs.
The earlier failed final attempt is preserved: local Docker subnet-pool exhaustion
prevented a backend fixture, then exact-owner empty-network cleanup was fixed and
all six matrices were rerun. No historical artifacts or volumes were deleted.

P9 U01–U11/U13 software and headless/synthetic acceptance PASS. U12 now has
[27 Release measurements per OS](rust-performance.md); metrics remain separately labelled and
support no faster/lighter-than-Electron claim. P10 native signed updater and its
independent helper pass local security/transaction/UI/package tests; no production
feed/key or real update was published. Both native packages have no Electron,
React, Vite, Node, browser media element/runtime or application JavaScript payload.

[Coverage-gated legacy cleanup](rust-ci-legacy-map.md) removed 23 replaced TypeScript prototype
runtime/tooling files and native npm runtime dependencies. The durable-draft
reference/test was relocated and retained. Broader React/Electron reference code,
remaining profile/moderation/device/portal/signing gates, backend, server tests,
Compose, contracts and deployment/security coverage remain where equivalence is NO.

Intel Windows, physical Linux GPU, physical microphone/camera/output, hotplug,
host Wayland portal/PipeWire, physical Windows shell/assistive consumers/IME:
**NOT RUN**. Software/synthetic evidence does not establish physical support.

**HOSTED_CI: AUTO-TRIGGERED, NOT USED AS VALIDATION SOURCE.** No workflow dispatch,
rerun, hosted build/test validation or artifact deletion was used. GitHub was used
for PR metadata, historical/automatic metadata observation and ready-commit push.
No production restart, migration, Caddy, firewall or router change occurred.

PR #121 remains **DRAFT**. Ready to mark Ready: **NO**. Merge recommendation: **NO**
while the explicitly retained broader parity/platform/signing acceptance is open.

## Historical checkpoints (not the current validation result)

Current work has advanced to the explicitly requested P9–P11 batches. See
[the active plan](pr121-p9-p11-plan.md) and [current regression/visual evidence](rust-p9-p11.md).
The CI-only and earlier native acceptance records below are preserved history;
the final cleaned-source matrices have not yet been run for this continuation.

P9 batches A1–A8 are published at `d71e31ff5c6ee2e4d505d43535d303aaddd8f741`.
The latest intermediate Windows and Arch suites each passed 38 Rust tests and
strict Clippy, with actual controller/media regressions and inspected Slint PNGs.
This is not the final release/package/integration matrix. PR #121 is still draft.
One metadata read observed automatic Client/Integration/evidence runs after the
ready-commit push: `HOSTED_CI: AUTO-TRIGGERED, NOT USED AS VALIDATION SOURCE`.
No run was dispatched, retried, awaited or used to change a local result.

## Current validation policy: local only

The user's latest instruction supersedes hosted final-matrix execution. Build,
test, package, startup, media and integration work runs locally. Do not dispatch
or retry GitHub workflows, wait for automatic runs, or use them as validation of
this continuation. `HOSTED_CI: NOT USED FOR VALIDATION`.

The repeatable commands, preserved local artifacts and current results are in
[PR #121 local validation](rust-local-validation.md). The hosted sections below
are historical evidence and root-cause records. PR #121 stays draft; new product
features and wider migration parity are outside this CI-only continuation.

`LOCAL_VALIDATION: PASS` for the canonical matrix, twice per target: Windows
551.156s initially / 55.922s warm; Arch 81.187s / 91.047s; independent service
integration 9/9 in both runs (202.687s / 128.750s). Each run rebuilt/checked current
inputs, executed native tests and package startup, and created fresh test accounts
and services. Windows ZIP acceptance checked 58 DLLs without the development SDK;
Arch exercised pacman install/start/uninstall. Repeated actual SFU assertions:
Windows 156480 nonzero PCM samples/64 distinct frames; Arch 153600/60.
Windows AMD offscreen Vulkan and Arch CPU Vulkan both rendered 1024000 pixels.
Intel and Linux physical GPU remain NOT RUN. Exact commands, saved package hashes,
process manifests and structured Test Evidence are in the linked local report.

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

## Historical hosted process verification (0edb29b)

The tested runtime/workflow source is `0edb29b425b4f5a9e68adc588e0672621c959dd6`.
Both native jobs completed SUCCESS in [Client run 37201991361](https://github.com/socir9/OrbitChat/actions/runs/37201991361):
[Windows 111435414700](https://github.com/socir9/OrbitChat/actions/runs/37201991361/job/111435414700)
passed all four quality/package/extracted-start/API-RTC suites (154560 nonzero PCM
samples, 58 distinct decoded frames), and
[Arch 111435414732](https://github.com/socir9/OrbitChat/actions/runs/37201991361/job/111435414732)
passed the complete Cargo/Slint/pacman install-start-uninstall/media/API matrix
(152640 PCM samples, 59 distinct frames; 1024000 CPU-Vulkan pixels, 1204 colors).
Arch finished with 11 GB free. All counts came from actual receiver/render assertions.

[Integration run 37201991423](https://github.com/socir9/OrbitChat/actions/runs/37201991423)
passed 9/9 service tests and Compose validation. Native and Integration upload logs
explicitly report artifact-storage quota. Their separate required publication/proof
gates therefore remain BLOCKED/FAIL; tests are not relabeled as failures or proof.
Windows/Linux legacy machine evidence and platform/release aggregates stay fail-closed.

Quota-only legacy job failures: Linux renderer 5/5, Linux Electron 4/4 and Windows
hidden Electron 4/4 had successful process tests and failed only publication.
Genuine retained legacy failures remain: Windows full coverage run had one UI
heading failure (534/535); Linux dependency audit failed after successful protected
endpoint smoke; Windows visual/media snapshots, Linux packaged-runtime readiness
and the old installed Wayland package scenario still fail. These are not removed,
not blamed on quota and not repaired by adding product features in this task.
The Windows short-TEMP updater issue and Linux sandbox/display harness issue were
corrected and verified separately. Optional physical GPU is SKIPPED because no
explicit hardware run was requested/available; CPU Vulkan does not imply AMD/Intel.

Arch cache publication emitted tar permission-denied warnings for native third-party
headers and did not save the cache. This is a cache optimization limitation, separate
from successful build/test/package/start and from artifact-storage quota. No broad
permission weakening or historical cache/artifact deletion was used to hide it.

The following commit only records these results; no runtime, test or workflow change
follows this verified source. PR #121 remains DRAFT. Ready: NO. Merge: NO.

## Workflow semantic validation follow-up

Head `8b96b384ae15c87c967eea99f0ff08958c5f49b6` was rejected before any Client
job started: runner.temp was incorrectly referenced at job.env, where GitHub
permits no runner context. This was a CI configuration error, not a native test
failure. Verified actionlint v1.7.12 reproduced both errors (exit 1) on that exact
historical workflow. The correction writes TEMP/TMP through GITHUB_ENV inside a
runner step. Both corrected workflows passed actionlint semantic validation
(exit 0), and all 53 provenance/workflow/service tests passed. The successful
45544e6 native matrix is historical execution evidence; corrected final head
must run again and is not promoted from a syntax check. PR remains DRAFT.

## Hosted native matrix verified on 45544e6

Hosted source `45544e62f791a24fcc61830cecdcd95f65f1d03e` has completed the
canonical process matrix. [Client run 37197834906](https://github.com/socir9/OrbitChat/actions/runs/37197834906)
remains FAILURE because required publication/parity gates are not green.

| Area                                                                                                 | Actual hosted result                                                                                              | Evidence                                                                                                                            |
| ---------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------- |
| Windows Cargo fmt/check/test/all-target all-feature clippy; theme; release; headless UI/native media | PASS, canonical process exit 0; 15 unit + 7 HTTP/WS + 3 theme tests                                               | [Windows native job 111423261681](https://github.com/socir9/OrbitChat/actions/runs/37197834906/job/111423261681), completed SUCCESS |
| Windows complete ZIP, DLL closure, extracted build-info/UI/media startup without SDK                 | PASS, package and portable verifier exited 0                                                                      | Same native job, separate process suites                                                                                            |
| Windows real two-account HTTP/WS/private voice/video/PNG playback and SFU                            | PASS; 154560 nonzero decoded PCM samples, 62 decoded frames/distinct hashes; actual live Slint worker also passed | Same native job, native-api-rtc suite                                                                                               |
| Arch Cargo/UI/media/release/pacman install/start/ldd/notices/uninstall                               | PASS, full outer native wrapper exited 0                                                                          | [Arch native job 111423261802](https://github.com/socir9/OrbitChat/actions/runs/37197834906/job/111423261802), completed SUCCESS    |
| Arch real HTTP/WS/private uploads/received voice and MP4 playback/SFU                                | PASS; 150720 nonzero PCM samples, 61 decoded frames/distinct hashes                                               | Same native job; owned internal RTC network                                                                                         |
| Arch rendering                                                                                       | PASS, llvmpipe LLVM 23.1.1 CPU Vulkan; 1024000 actual pixels, 1204 colors; actual_hardware=false                  | Same native job; physical AMD/Intel is NOT RUN                                                                                      |
| Service Integration and Compose                                                                      | PASS; 9/9 real service tests and Compose config exited 0                                                          | [Integration run 37197834917](https://github.com/socir9/OrbitChat/actions/runs/37197834917), process job 111423261643 SUCCESS       |
| Native package/evidence publication                                                                  | BLOCKED: explicit artifact storage quota in both native upload logs                                               | Native test jobs stay SUCCESS, independent proof gates fail closed                                                                  |
| Integration evidence publication                                                                     | BLOCKED: explicit quota; required publication job FAIL                                                            | Integration job 111423943455; source tests passed                                                                                   |
| Native machine evidence                                                                              | BLOCKED by missing publication, not failed native tests                                                           | Jobs 111431992900 (win32), 111431992939 (linux); no PR text promoted to proof                                                       |
| Legacy/release readiness                                                                             | FAIL/BLOCKED; wider legacy requirements retained                                                                  | Stable Windows/Linux required and release-ready checks remain fail-closed                                                           |

The Arch runner had 11 GB free at completion (86% used), rather than the prior
889 MB. Only unused preinstalled SDKs on the fresh hosted runner were removed;
no historical artifact, source checkpoint, test result or production data was deleted.
Windows native cache saved successfully after the process tests. No native job
was cancelled. Both produced complete packages before publication failed.

Retained legacy failures are real and distinct: Windows updater fixtures used a
short TEMP alias rejected by existing redirection security; Linux production
endpoint smoke lacked correctly owned SUID sandbox setup (and an isolated display);
visual baselines/media/installed Wayland still require native equivalence. CI-only
follow-up uses runner.temp on Windows and preserves root:root/4755 sandbox plus
owned Xvfb/D-Bus on Linux. Local updater tests passed 27/27 and the isolated Linux
endpoint smoke passed 1/1. Product behavior and security validation are unchanged.

PR #121 stays DRAFT. Ready to mark ready: NO. Merge recommendation: NO. Publication
proof and retained migration parity are not satisfied by native test success.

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
      "command": "pwsh -NoProfile -File scripts/verify-windows.ps1; python scripts/package.py windows; python scripts/verify-windows-package.py; pwsh -NoProfile -File scripts/verify-windows-api.ps1 (each executed by its configured Node evidence wrapper)",
      "environment": "Hosted windows-2022/Rust 1.98.0; source 0edb29b425b4f5a9e68adc588e0672621c959dd6",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Job 111435414700 actual logs and SUCCESS; PCM 154560/video distinct 58; artifact upload blocked quota",
      "ci": "https://github.com/socir9/OrbitChat/actions/runs/37201991361/job/111435414700"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "node .github/scripts/test-evidence.mjs run client/native/artifacts/evidence/arch-platform.json -- python client/native/scripts/run-arch-ci.py",
      "environment": "Hosted ubuntu-24.04/owned Arch; source 0edb29b425b4f5a9e68adc588e0672621c959dd6; full package lifecycle/API/RTC/CPU rendering",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Job 111435414732 logs and SUCCESS; PCM 152640/video distinct 59; 1024000 pixels; upload quota",
      "ci": "https://github.com/socir9/OrbitChat/actions/runs/37201991361/job/111435414732"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "node .github/scripts/test-evidence.mjs run client/artifacts/integration-process.json -- node client/scripts/run-visual-stack.mjs",
      "environment": "Hosted ubuntu-24.04; source 0edb29b425b4f5a9e68adc588e0672621c959dd6; real owned services/browser fixture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Job 111435415218 SUCCESS; 9/9 tests; publication blocked quota",
      "ci": "https://github.com/socir9/OrbitChat/actions/runs/37201991423/job/111435415218"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "node ../../.github/scripts/test-evidence.mjs run artifacts/evidence/windows-rust.json -- pwsh -NoProfile -File scripts/verify-windows.ps1; node ../../.github/scripts/test-evidence.mjs run artifacts/evidence/windows-rust-package.json -- python scripts/package.py windows; node ../../.github/scripts/test-evidence.mjs run artifacts/evidence/windows-rust-portable.json -- python scripts/verify-windows-package.py; node ../../.github/scripts/test-evidence.mjs run artifacts/evidence/windows-rust-api.json -- pwsh -NoProfile -File scripts/verify-windows-api.ps1",
      "environment": "GitHub windows-2022; Rust 1.98.0; source 45544e62f791a24fcc61830cecdcd95f65f1d03e; all four process suites completed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Job 111423261681 logs and successful job status; artifact publication blocked quota",
      "ci": "https://github.com/socir9/OrbitChat/actions/runs/37197834906/job/111423261681"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "node .github/scripts/test-evidence.mjs run client/native/artifacts/evidence/arch-platform.json -- python client/native/scripts/run-arch-ci.py",
      "environment": "GitHub ubuntu-24.04/Arch Rust 1.99.0; source 45544e62f791a24fcc61830cecdcd95f65f1d03e; full native matrix including RTC and package lifecycle",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Job 111423261802 logs/status; CPU Vulkan 1024000 pixels; SFU samples 150720/distinct video 61; upload quota",
      "ci": "https://github.com/socir9/OrbitChat/actions/runs/37197834906/job/111423261802"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "node .github/scripts/test-evidence.mjs run client/artifacts/integration-process.json -- node client/scripts/run-visual-stack.mjs",
      "environment": "GitHub ubuntu-24.04; source 45544e62f791a24fcc61830cecdcd95f65f1d03e; owned real services/browser; 9 tests",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Job 111423261643 logs/status; sanitized upload blocked quota",
      "ci": "https://github.com/socir9/OrbitChat/actions/runs/37197834917/job/111423261643"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "node .github/scripts/verify-machine-evidence.mjs win32 machine-evidence .github/scripts/native-client-evidence-policy.json verified-native.json",
      "environment": "Hosted required gate; publication prerequisite failed before verifier could run",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "Job 111431992900; missing native publication",
      "ci": "https://github.com/socir9/OrbitChat/actions/runs/37197834906/job/111431992900",
      "reason": "Explicit artifact storage quota blocks delivery; the independent required gate fails closed"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "node .github/scripts/verify-machine-evidence.mjs linux machine-evidence .github/scripts/native-client-evidence-policy.json verified-native.json",
      "environment": "Hosted required gate; publication prerequisite failed before verifier could run",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "Job 111431992939; missing native publication",
      "ci": "https://github.com/socir9/OrbitChat/actions/runs/37197834906/job/111431992939",
      "reason": "Explicit artifact storage quota blocks delivery; the independent required gate fails closed"
    },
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
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "node client/node_modules/vitest/vitest.mjs run --root client tests/unit/update-controller-flow.test.ts tests/unit/update-download.test.ts tests/unit/update-version-floor.test.ts",
      "environment": "Windows Node 22.16.0; TEMP/TMP set to owned canonical .tmp/pr121-canonical-temp; fixture/environment correction only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/ci-diagnostics/legacy-windows-canonical-temp.log; 27/27 tests"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": ".tmp/verified-tools/actionlint/v1.7.12/actionlint.exe -shellcheck= -pyflakes= .github/workflows/client.yml .github/workflows/integration.yml",
      "environment": "Windows; verified official release v1.7.12 ZIP SHA256 6e7241b51e6817ea6a047693d8e6fed13b31819c9a0dd6c5a726e1592d22f6e9; semantic validation without optional external linters",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Actionlint corrected workflow exit 0; historical 8b96b38 workflow reproduced unsupported runner context at lines 542/543 with exit 1"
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
