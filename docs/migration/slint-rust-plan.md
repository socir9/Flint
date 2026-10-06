> Private release continuation (2026-10-06): explicit private-self-signed trust,
> actual RSA3072/CNG certificate and DPAPI Ed25519 provider, OS verification and
> credential-separated native release flow. Public-production policy stays strict.
> See client/docs/verification/private-self-signed-release.md. Final SHA/acceptance
> derive from final local process manifests; second physical host is not inferred.

# OrbitChat Rust + Slint implementation plan

## Production release continuation - 2026-10-05

Rust/Slint remains canonical; the 08e1889 acceptance below is historical after
these release/updater changes. Production PFX/certificate and Ed25519 material
are unavailable by operator confirmation. No substitute production PFX exists.
The canonical local flow, public configuration, signing/key rotation, atomic
publication, startup/rollback recovery and actual native two-version acceptance
are documented in [native production release](../../client/docs/verification/rust-production-release.md).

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

[Final matrix, runtime audit and Test Evidence](../../client/docs/verification/rust-final-coverage.md).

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

[Final exact commands, process manifests, package hashes and limitations](../../client/docs/verification/rust-final-local.md).
Report-only commits after this code checkpoint do not change executable/test inputs.
The earlier failed final attempt is preserved: local Docker subnet-pool exhaustion
prevented a backend fixture, then exact-owner empty-network cleanup was fixed and
all six matrices were rerun. No historical artifacts or volumes were deleted.

P9 U01–U11/U13 software and headless/synthetic acceptance PASS. U12 now has
[27 Release measurements per OS](../../client/docs/verification/rust-performance.md); metrics remain separately labelled and
support no faster/lighter-than-Electron claim. P10 native signed updater and its
independent helper pass local security/transaction/UI/package tests; no production
feed/key or real update was published. Both native packages have no Electron,
React, Vite, Node, browser media element/runtime or application JavaScript payload.

[Coverage-gated legacy cleanup](../../client/docs/verification/rust-ci-legacy-map.md) removed 23 replaced TypeScript prototype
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

**Current continuation: P9 → P10 → P11, from `6d7f816`.** The user now authorizes
the missing UX/updater work, comparable local measurements and evidence-gated
legacy removal. The earlier CI-only/no-new-features sections below are historical.
Follow [the current small-batch plan](../../client/docs/verification/pr121-p9-p11-plan.md)
and [in-progress local evidence](../../client/docs/verification/rust-p9-p11.md).
No hosted validation, physical-device access without operator approval, production
operation or automatic merge is authorized.

P9 batches A1–A8 are published at `d71e31f`, with 38 local Rust tests per OS and
strict Clippy passing. P9 remains active; P10/updater, performance, coverage mapping,
eligible legacy removal and the final six matrices remain pending. Automatic
post-push CI was observed once as metadata only; it is not validation evidence.

## Historical CI-only checkpoint `6d7f816`

**Instruction for that checkpoint, 2026-10-04: local validation only.** All active native
Windows, Arch/Docker, packaging and integration checks run in the local workspace.
Hosted results below are history, not the validation source for this continuation.
Do not dispatch/retry workflows or push speculative fixes to test them. A ready
commit may be pushed; automatically triggered CI is not awaited or used for PASS.
See [the local commands and results](../../client/docs/verification/rust-local-validation.md).
PR #121 remains draft; this task adds no product features and cannot close broader
updater/accessibility/device parity gaps.

Local execution is complete for the canonical target matrix: Windows, Arch and
independent nine-test integration each passed twice. Warm repeats took 55.922s,
91.047s and 128.750s respectively. Actual packaged startup, private voice/video
playback, decoded SFU PCM/frame changes and offscreen rendering were executed.
These results do not use hosted artifact publication or close remaining parity.

PR #121-only CI work: see [the CI repair plan](../../client/docs/verification/pr121-ci-plan.md).
Hosted head `59b55ab` failed Integration before tests (production-mode HTTP fixture),
Windows during cold release compilation at the 60-minute job limit, and Arch because
the runner exhausted disk (check-run annotation). Artifact quota is separate.
The repaired canonical matrix and native two-account fixtures are being verified;
no new product features, production changes, artifact cleanup or merge are authorized.
PR #121 remains DRAFT. Legacy coverage is removed only after equivalent required
Rust/Slint coverage executes; broader accessibility/updater/Wayland gaps stay explicit.

The next CI revision retires four format-specific jobs after actual native local
package/lifecycle verification: Windows NSIS package/install and Linux AppImage/deb
package/install. Canonical Windows/Arch process checks have a separate two-platform
GitHub API evidence gate; quota blocks publication without changing test outcomes.
Intermediate hosted `b5f00b6` completed every Windows native suite (upload quota only),
and Arch build/package/start but failed pulling `minio/mc`. Test-only storage now
uses a SHA-256-verified official historical release and the real backend SDK; no
backend/production source or Compose default changed. Local revised Windows, Arch
and 9-test service integration all completed; final hosted revision is pending.
See [the complete legacy inventory](../../client/docs/verification/rust-ci-legacy-map.md).

2026-10-04 continuation: API, realtime, application and native multimedia have
moved into the single Rust crate. See
[runtime evidence](../../client/docs/verification/rust-native-runtime.md) and
[media decisions](../architecture/media-playback.md). The prior UI-only milestone
below is historical. Broader hardware/updater/storage/cleanup acceptance is not
declared complete by this runtime transfer.

| Batch  | Concrete result                     | Source / files                                 | Acceptance                                                           | Status                                                  |
| ------ | ----------------------------------- | ---------------------------------------------- | -------------------------------------------------------------------- | ------------------------------------------------------- |
| R3-01  | HTTPS/session/cookie/refresh/logout | Latest request; network/API/vault/tests        | Concurrent 401, scoped cookies, old-account cancellation, real login | Implemented; executed Windows/Linux                     |
| R3-02  | WebSocket and account reset         | Prompt §9; realtime/application                | Reconnect/after/ACK/dedup/cancel; current call intent required       | Implemented; executed                                   |
| R3-03  | Rust chat and Slint worker          | §8/9, U02/U11/U13; application/presentation/UI | Real headless register/channel/key-send/pin/panel/jump/clock         | Implemented; executed                                   |
| R5-01  | Final voice file and private upload | §10B, U03; media/API                           | Actual Ogg/Opus bytes/hash through storage to second client          | Implemented; synthetic acceptance                       |
| R5-02  | Native playback and file UI         | §10F, U07/U08/U10                              | Decode/duration/seek/pause/volume, private MP4/PNG                   | Implemented; WebM backend limitation recorded           |
| R6-01  | Real SDK voice/video data           | §10C/D; RTC/publisher                          | Dummy ADM PCM and distinct decoded RGBA at actual receiver           | Executed; physical devices NOT RUN                      |
| R7-01  | Devices/camera/sharing/cleanup      | §10A/D/E; native media presentation            | User actions, source choice, permission failure, bounded callbacks   | Implemented; physical/portal/hotplug acceptance pending |
| R10-01 | Complete native distributions       | Latest request; packaging/CI/scripts           | ZIP without SDK; Arch install/media/GPU/ldd/remove                   | Verification in runtime report                          |

Commits reference the runtime report through `Test-Evidence:`. Backend/production
stay unchanged. No subagents, automatic review service, merge, branch removal or
historical artifact deletion is used.

Goal: continue the supplied Slint UI with Rust logic and produce Windows and Arch Linux packages supporting AMD and Intel GPUs.

Architecture: compile the existing `client/native/ui/app.slint` and `widgets.slint` with Slint 1.18.1; replace the Node controller incrementally with Rust. REST and realtime contracts remain authoritative. Windows uses WGPU/Direct3D and Linux uses WGPU/Vulkan; an explicit software renderer and offscreen platform support isolated verification.

Spec: the user's attached completion brief (2026-10-03), `docs/PRODUCT_REQUIREMENTS.md`, and the requirements map. Execution is inline, without subagents or automated Codex reviews.

## Global constraints

- Preserve the original dirty checkout, native Slint/TypeScript sources, `.tmp`, and `.vscode`; no reset/clean, force push, branch deletion or merge to main.
- Backend and production are read-only. Do not access physical media, host desktop, notifications, or visible native windows.
- TLS verification, account isolation, bounded caches, final-file metadata and signed-update verification remain mandatory.
- Every completion record must distinguish implementation, actual executed Windows/Linux tests, visual inspection, and production.

## Review focus

- Invalid preferences and explicit legacy theme choices must not erase user choices (P1-02).
- Late network results after logout or scope change must not restore account data (P3-02/P3-03).
- Small windows and large fonts must retain reachable controls and focus (P2-01/P2-02).
- GPU compilation must not be reported as AMD/Intel hardware execution (P10-02).
- Real media, signed updates and install/uninstall must not become mock PASS (P5–P10).

## Tasks

Each task uses reproduce/missing-feature evidence → regression test → implementation → executed verification → inspection if UI → evidence → small commit. One primary task at a time. Commit references and exact checks are added to the verification report.

| ID     | Source     | Concrete result                                           | Dependencies | Scoped files                                       | Acceptance / visual check                                                | Status                                                                                                        |
| ------ | ---------- | --------------------------------------------------------- | ------------ | -------------------------------------------------- | ------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------- |
| P0-01  | brief §1/3 | Source checkpoint; isolated migration branch              | none         | source backup outside Git, this plan               | Copy manifest; original status retained                                  | Verified; source commits 072a0e2 / 40fff57                                                                    |
| P0-02  | §16        | Rust compiles supplied UI; headless before screenshots    | P0-01        | native/Cargo*, build.rs, rust/headless.rs, main.rs | cargo check; actual 800×600, 1280×800, 1920×1080 PNG inspection          | Verified on Windows and Arch; actual images inspected                                                         |
| P1-01  | U06        | Shared neutral dark tokens; clear interaction states      | P0-02        | native/ui/widgets.slint, app.slint                 | Contrast/state tests and BEFORE/AFTER images                             | Verified; 3 theme tests and real GPU pixels                                                                   |
| P1-02  | §6         | Dark/light/navy preference restored before show           | P1-01        | native/rust/preferences.rs, main.rs                | Restart, missing/corrupt/legacy preferences                              | Verified; 5 preference tests and real callbacks                                                               |
| P2-01  | U01/U09    | Contained image avatars and profile close/focus           | P1           | native/ui, rust/profile.rs                         | Portrait/landscape fixtures; Escape; long names; 800×600                 | Partial: generic X/Escape; image/profile path pending                                                         |
| P2-02  | U02        | Context-aware composer focus and preserved drafts         | P1           | native/ui/app.slint, rust/app.rs                   | First key/IME/modal/search/PTT regressions                               | Partial: tested composer/modal; IME/PTT/full scope path pending                                               |
| P2-03  | U04/U13    | Accurate About and persistent clock format                | P1-02        | native/rust/preferences.rs, presentation.rs, ui    | Midnight/noon, restart and popup screenshots                             | Partial: About and clock preference/formatter; all-view timestamps pending                                    |
| P3-01  | §9         | Contract-based login/register and bootstrap               | P0           | native/rust/api.rs, models.rs, app.rs              | Local fixture and isolated real backend                                  | Pending                                                                                                       |
| P3-02  | §9         | Single-flight refresh, logout epoch, secure session vault | P3-01        | native/rust/auth.rs, api.rs                        | Concurrent 401, logout race, keyring restart                             | Pending                                                                                                       |
| P3-03  | §9         | WS heartbeat/reconnect/replay/dedup/account reset         | P3-02        | native/rust/realtime.rs                            | Protocol fixture, gap/reconnect/late-result tests                        | Pending                                                                                                       |
| P3-04  | §9         | DM/channel text send with retained draft and nonce        | P3-01/03     | native/rust/app.rs, messages.rs                    | Two-client send, duplicate prevention, scope changes                     | Pending                                                                                                       |
| P4-01  | U07/§11    | Authorized bounded image preview/cache                    | P3-02        | native/rust/attachments.rs, ui                     | Limits, decode bombs, cancelled sessions, pixel inspection               | Pending                                                                                                       |
| P4-02  | U11        | Pin/unpin realtime and reveal old message                 | P3-04        | native/rust/messages.rs, ui                        | Two clients, scope permissions, pagination                               | Pending                                                                                                       |
| P4-03  | §9         | Reply/edit/delete/reaction/search/read/typing             | P3-04        | native/rust/messages.rs, realtime.rs, ui           | Positive/negative permission and two-client flows                        | Pending                                                                                                       |
| P4-04  | §9         | Friends/communities/invites/roles/moderation              | P3           | native/rust/community.rs, ui                       | Existing contract permission matrix, no backend rewrite                  | Pending                                                                                                       |
| P5-01  | §10A       | Device selection/restore/hotplug/local test cleanup       | P3           | native/rust/media/devices.rs, ui                   | Virtual devices only; no publication from mic test                       | Pending                                                                                                       |
| P5-02  | U03        | Recording finalization with real MIME/bytes/hash/time     | P5-01        | native/rust/media/recording.rs                     | Synthetic finalized audio; cancel/cleanup                                | Pending                                                                                                       |
| P5-03  | U03        | Final voice upload/retry without duplicate message        | P5-02/P3-04  | native/rust/attachments.rs, ui                     | Exact metadata, second-client decode                                     | Pending                                                                                                       |
| P5-04  | U10        | Native audio playback/seek/volume/loading/error           | P5-03        | native/rust/media/playback.rs, ui                  | Synthetic signal measurement and player pixels                           | Pending                                                                                                       |
| P6-01  | §10C       | DM ringing/accept/reject/cancel/busy/end state            | P3-03/P5     | native/rust/media/calls.rs, ui                     | Generation races, one action/attempt, two clients                        | Pending                                                                                                       |
| P6-02  | §10C       | Real LiveKit send/receive/rejoin/mute                     | P6-01        | native/rust/media/livekit.rs                       | Signal measured at synthetic receiver on both OSes                       | Pending                                                                                                       |
| P7-01  | §10D       | Camera preview and remote changing frames                 | P6           | native/rust/media/video.rs, ui                     | Virtual cameras, receiver frame hashes                                   | Pending                                                                                                       |
| P7-02  | §10E       | Windows capture selection/cancel/cleanup                  | P6           | native/rust/media/windows_capture.rs               | Isolated Windows environment                                             | Pending                                                                                                       |
| P7-03  | §10E       | Wayland portal/PipeWire selection/cancel/cleanup          | P6           | native/rust/media/linux_capture.rs                 | Isolated Wayland installed-package test                                  | Pending                                                                                                       |
| P7-04  | §10G/H     | Bounded frame bridge and truthful diagnostics             | P7-01        | native/rust/media/frames.rs, diagnostics.rs        | Queue bounds, actual codec vs capability, no-call state                  | Pending                                                                                                       |
| P8-01  | U08/#117   | Authorized video upload/cancel/retry                      | P4/P5        | native/rust/attachments.rs                         | Two clients, exact checksum/MIME                                         | Pending                                                                                                       |
| P8-02  | U08        | Native video seek/volume/time/unsupported codec           | P8-01        | native/rust/media/playback.rs, ui                  | Real synthetic decoded frames, licenses recorded                         | Pending                                                                                                       |
| P9-01  | U05        | Deduplicated notification sound and DND/mute              | P3/P5        | native/rust/notifications.rs                       | Synthetic output measurement; reconnect dedup                            | Pending                                                                                                       |
| P9-02  | §12        | Native tray lifecycle and private notifications           | P9-01        | native/rust/desktop.rs                             | Isolated OS tests, explicit quit cleanup                                 | Pending                                                                                                       |
| P9-03  | additional | Linux emoji/focus/Escape/outside-click/a11y               | P2           | native/ui, packaging                               | Actual glyph and interaction screenshots                                 | Pending                                                                                                       |
| P10-01 | §12        | Signed manifest/staging/hash/rollback/handoff             | P3           | native/rust/updater.rs                             | Tampered manifest, version/size/hash failures; no publishing             | Pending                                                                                                       |
| P10-02 | user/#17   | Windows and Arch GPU builds/packages/CI                   | P1           | native/packaging, client workflow                  | Actual local builds, archive/package verification; GPU coverage explicit | Windows static-CRT and Arch build/package/install checks verified; hosted CI/clean-machine acceptance pending |
| P10-03 | U12        | Comparable startup/CPU/RAM/media measurements             | P6–10        | native/scripts, verification report                | OS-native metrics, method and limitations                                | Pending                                                                                                       |
| P11-01 | §13/14     | Archive current issues and map legacy files               | P0           | migration archive, native docs                     | Live MCP issue/PR states and successor links                             | Verified archive/tracker #120; 164 legacy candidates retained                                                 |
| P11-02 | §13/19     | Remove only proven migrated legacy runtime                | P2–10        | manifest-enumerated client files/workflows         | Parity gates, full regression/packaging; no main merge                   | Pending                                                                                                       |

## Ledger

- 2026-10-04: user explicitly requests completing API, realtime and multimedia in Rust so the whole client runtime is Rust. Continue P3–P11 inline on the existing branch; source checkpoints remain preserved. Use REST/WS contracts, Tokio cancellation/epochs, OS-protected session storage, LiveKit Rust 0.9.3 for RTC and GStreamer Rust bindings for native file/media I/O. All execution stays headless/synthetic, with backend and production read-only. Native C/C++ dependencies are allowed as library dependencies and must be packaged/licensed; no Node runtime or browser media bridge remains in the resulting client.

- 2026-10-03: original HEAD `95a7abc2184f12f6413f8bedc932282295208bba`; base `origin/integration` `44fe2c59f73612db8c61586368c6c3a7111ff267` fetched successfully. Supplied native implementation is Slint + TypeScript, **not Rust**. Reuse its exact UI; preserve TypeScript as migration reference until functionality moves.
- Source checkpoint: `I:/orbi chat/.tmp/slint-rust-checkpoint-20261003/source-manifest.json`, 49 allowlisted source files. No `.codex`, account data, credentials or unrelated temporary files copied.
- Worktree: `I:/orbi chat/.worktrees/slint-rust-client`, branch `feat/slint-rust-client`.
- Built-in GitHub MCP authenticates as the owner but returns 404 for this private repository. Git's credential helper has working repository access; use credentials only in transient process memory for an official MCP bridge, never in configuration/evidence.
- CodeAct Hyperlight installed environment and executed structural inventory successfully. Serena's current project supports TypeScript; add Rust only for the isolated native project. Existing Graphify graph predates native sources; its results are not native architecture evidence.

- Verified local core: five Rust preference tests, three theme/contrast tests and actual Slint keyboard/modal callbacks on Windows and Arch. GPU readback checks scene colors; AMD hardware verified, Intel adapter absent, Arch llvmpipe explicitly CPU.
- Arch makepkg/pacman install/headless WGPU/ldd/uninstall completed. Initial empty debug-package failure retained; !debug matches stripped Cargo release debug info.
- GitHub tracker: https://github.com/socir9/OrbitChat/issues/120. Native auth/realtime/media are still unimplemented, so the legacy runtime and its live dependency PRs are retained.
- Windows portable PE inspection identified an unbundled VC runtime; the native MSVC target now builds with static CRT, with a failing-before/passing-after package verifier being executed.

- Final Windows static-CRT matrix and portable PE/extraction/start checks passed. Packaged native executable has no unbundled VC runtime dependency. Windows and Arch artifact hashes are in the verification report.

- Hosted native Arch verification completed, then artifact quota blocked upload. Hosted Windows Rust matrix completed; Cargo metadata ANSI decoding broke packaging and was fixed with explicit UTF-8, reproduced with Python UTF-8 mode disabled. Local corrected package/extracted binary passed. Legacy updater failures are separate and unchanged from integration.

## Hosted CI result for PR #121 (45544e6)

Canonical Windows and Arch jobs in Client run 37197834906 completed SUCCESS.
Windows: fmt/check/clippy/22 Rust tests/theme/native runtime, complete ZIP/extracted
start, real API/RTC (154560 PCM samples, 62 distinct video frames). Arch: same
quality/runtime, pacman install/start/uninstall, CPU Vulkan pixels, private
voice/video playback and RTC (150720 samples, 61 distinct frames). Integration
run 37197834917 passed 9/9 service tests and Compose config. Artifact upload
quota blocked both native and Integration publication; independent proof gates
failed closed. Wider retained legacy parity/security/UI requirements are still
FAIL/BLOCKED. No historical artifacts or production state were changed.
PR #121 remains DRAFT, not ready, with no merge recommendation. See the
[runtime evidence](../../client/docs/verification/rust-native-runtime.md).

## Final tested CI source: 0edb29b

Client run 37201991361 completed both native Windows and Arch jobs SUCCESS,
including Cargo quality, actual Slint/native media, package/extracted or installed
startup, private uploads/voice/video playback and actual decoded SFU assertions.
Windows receiver: 154560 PCM samples/58 distinct frames. Arch: 152640/59 and
1024000 CPU-Vulkan pixels. Integration run 37201991423 passed 9/9 and Compose.
Artifact quota blocks separate required publication/proof gates; legacy coverage/
audit/UI/device/Wayland failures remain explicit. Three legacy execution jobs
failed publication only (renderer 5/5, Linux Electron 4/4, Windows hidden Electron
4/4). Physical AMD/Intel/Linux hardware is not inferred from CPU rendering.
PR #121 stays DRAFT; ready and merge recommendation are NO. The final report-only
commit does not change the runtime/workflow source validated in these runs.
