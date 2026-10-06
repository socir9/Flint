> Private release continuation (2026-10-06): explicit private-self-signed trust,
> actual RSA3072/CNG certificate and DPAPI Ed25519 provider, OS verification and
> credential-separated native release flow. Public-production policy stays strict.
> See client/docs/verification/private-self-signed-release.md. Final SHA/acceptance
> derive from final local process manifests; second physical host is not inferred.

# Rust/Slint requirements map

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

The active P9–P11 continuation audits U01–U13 and fills missing software behavior.
Current initial statuses, failing-before/passing-after regressions and remaining
batches are in [P9–P11 evidence](../../client/docs/verification/rust-p9-p11.md).
Earlier CI-only results below remain historical; they are not final acceptance
of the new changes. All builds/tests remain local and PR #121 stays draft.

Published P9 checkpoint `d71e31f` contains verified A1–A8 UX/media/cache/upload
repairs. The latest Windows/Arch Rust suites passed 38 tests each; this does not
close remaining desktop/DPI/pin, updater, performance or final-package acceptance.
No further legacy coverage has been deleted. Automatic CI after publication was
observed once: `AUTO-TRIGGERED, NOT USED AS VALIDATION SOURCE`.

**Current acceptance source: local process execution only (2026-10-04).**
`HOSTED_CI: NOT USED FOR VALIDATION`. Windows uses the local Rust/MSVC/GStreamer
toolchain; Arch and independent service integration use owned local containers.
The exact commands, timings and limitations are maintained in
[local validation](../../client/docs/verification/rust-local-validation.md).
Earlier hosted status entries below are retained as history. Successful local
core tests do not establish missing updater, full accessibility or physical
device/Intel/Linux GPU parity, and do not authorize removing those legacy gates.

Current local core matrix: Windows PASS twice (all four native suites), Arch PASS
twice (quality, Slint, package/install/start/uninstall, CPU Vulkan and real RTC),
independent service integration PASS 9/9 twice. Fresh Windows AMD offscreen hardware
rendering also passed; Intel/Linux physical GPU are NOT RUN. Existing legacy
updater checks passed 27/27 locally, which is not native updater equivalence.

PR #121 CI continuation: the canonical client is Rust/Slint. Required native CI
covers fmt/check/clippy/test, headless UI, complete Windows ZIP and Arch package
lifecycle, synthetic media and real two-account HTTP/WebSocket/private uploads/
decoded playback/SFU. Hosted head `59b55ab` did not complete that matrix: Integration
failed its legacy fixture build, Windows timed out in release, and the Arch runner
ran out of disk. Artifact quota is a distinct publication blocker. Revised hosted
results are pending; [runtime evidence](../../client/docs/verification/rust-native-runtime.md)
is the source of truth. Retaining a legacy test is not proof of native parity.

| CI requirement                       | Replacement and current evidence                                                                                                                                  |
| ------------------------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Windows native package/start         | Four actual native process suites; intermediate hosted `b5f00b6` all passed, upload hit quota                                                                     |
| Arch native package/lifecycle/render | Actual Cargo/UI/media/pacman/CPU-Vulkan checks; local full API/RTC wrapper passed; intermediate hosted service setup failed unavailable `minio/mc`                |
| Real service integration             | Existing 9 HTTP/WS/private storage/permission/media scenarios retained; corrected fixture passed locally; final hosted result pending                             |
| Artifact provenance                  | Independent required native Windows/Linux API gate checks process commands, SHA, run attempt, job and package artifact; missing publication fails closed          |
| Legacy format-only CI                | Four NSIS/AppImage/deb package/install jobs retired after native replacements executed                                                                            |
| Remaining legacy requirements        | Accessibility, updater/signing, single-instance, broader two-client UI/device/PTT, installed Wayland and physical GPU gates retained; no new features implemented |

Product requirements survive removal of a React/Electron implementation. Current status is based on the supplied sources and must be updated with executable evidence, not inferred from Rust compilation.

| Requirement                  | Classification at discovery               | Tasks        | Acceptance boundary                                   |
| ---------------------------- | ----------------------------------------- | ------------ | ----------------------------------------------------- |
| U01 avatar proportions       | Missing actual image avatar in Slint      | P2-01/P4-01  | Portrait/landscape/square pixels                      |
| U02 composer focus           | Unverified in supplied UI                 | P2-02        | No stolen focus, first-key/draft/IME tests            |
| U03 voice notes              | Missing Rust implementation               | P5-02/03     | Final file and second-client decode                   |
| U04 About/updates spacing    | Missing native About                      | P2-03/P10-01 | Accurate Rust/Slint text/legal data                   |
| U05 sound                    | Missing native notification engine        | P9-01        | Actual synthetic output, mute/DND/dedup               |
| U06 neutral dark             | Confirmed navy tokens in supplied UI      | P1-01/02     | Neutral full UI, contrast, persistence before show    |
| U07 previews                 | Missing native authorized preview         | P4-01        | Private fetch, cache/decode bounds                    |
| U08 video attachment         | Missing native end-to-end flow            | P8-01/02     | Upload/second-client playback/seek/errors             |
| U09 profile X                | Unverified generic modal; no Rust profile | P2-01        | Escape/focus/long name/small window                   |
| U10 native audio player      | Missing Rust player                       | P5-04        | Real engine playback state                            |
| U11 pins                     | TS API wiring only, Rust missing          | P4-02        | Two-client canonical state/reveal                     |
| U12 RAM                      | No comparable Rust measurements           | P10-03       | Windows/Linux same scenario, OS metrics               |
| U13 24h clock                | Missing explicit native preference        | P2-03        | Persistent formatting, API timestamps unchanged       |
| Linux emoji and picker       | Unverified/missing                        | P9-03        | Actual glyphs, Escape/outside-click                   |
| Auth/realtime/chat           | TypeScript partial; Rust missing          | P3-01–04     | Real contract/session/reconnect/nonce                 |
| Roles/friends/moderation     | TypeScript partial; Rust missing          | P4-04        | Backend permission contract unchanged                 |
| Native devices/calls/capture | Partial TS Linux media; Rust missing      | P5–7         | Two clients/synthetic signal/frames, per-OS execution |
| Windows + Arch AMD/Intel     | No Rust packages at discovery             | P10-02       | Native binaries/packages; hardware results separate   |
| Secure updater               | Electron reference remains                | P10-01       | Signed manifest, trusted keys, hash/size/rollback     |
| Legacy removal               | Unsafe before native parity               | P11-01/02    | Manifest and transferred acceptance requirements      |

The referenced `obritchatfix(1).md` and earlier dated full prompt were not found in this checkout or current attachment directory. The explicit U01–U13 list in the supplied brief is authoritative until those files become available. No historical issue is automatically considered closed/fixed.

## 2026-10-04 native runtime

The executable's API/session/realtime/application/media runtime is now Rust.
Reference TypeScript is not shipped or used by either native build. Current evidence
is in [native runtime acceptance](../../client/docs/verification/rust-native-runtime.md).

| Requirement              | Current implementation and acceptance boundary                                                                                                                                                                  |
| ------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Auth/realtime            | Rust HTTPS/cookies/protected-store adapter, serialized refresh, immediate invalidation, nonce retry rules, heartbeat/reconnect/cursor/ACK/dedup; real fixture and transport tests                               |
| Chat/friends/permissions | Rust DMs/channels/messages/replies/edit/delete/reactions/search/pins/friendships and capability/role/moderation API adapters; real core chat acceptance, narrower role/moderation coverage                      |
| U01/U07                  | Private PNG profile flow and dimensions verified; bounded thumbnail/preview decoding and Slint cover/contain implemented. Full proportion/DPI/error UI matrix pending                                           |
| U02/U09                  | Asynchronous real Slint register/channel/key-send/modal/pin flow. IME, global PTT and physical accessibility NOT RUN                                                                                            |
| U03/U10                  | Native final Ogg/Opus, actual bytes/hash, private upload and receiver bytes, real engine duration/seek/volume/pause; preview/retry/cancel implemented. Physical microphone/speaker NOT RUN                      |
| U04/U06/U13              | Rust/Slint About, neutral theme and saved settings; actual chat changes between 12h/24h                                                                                                                         |
| U05                      | Rust tone, saved sound/DND, durable dedup and initial-replay suppression; synthetic PCM signal checked. Physical notification output NOT RUN                                                                    |
| U08                      | Native selection/upload/player; private MP4/VP9 reaches second-client decoder. Backend rejects generated WebM MIME; no validation bypass                                                                        |
| Native RTC               | Official Rust SDK, user-intent guards, device/source choice, camera/desktop paths, cleanup and bounded frame bridge. Actual SFU PCM/distinct RGBA; physical devices/portal and complete tile/hotplug UX pending |
| U12                      | Bounded caches/observers/queues and coalesced UI updates. Comparable OS RAM measurement not executed                                                                                                            |
| Windows/Arch AMD/Intel   | Both native builds/packages; actual Windows AMD Vulkan and Arch CPU Vulkan are distinct results. Intel/Linux physical GPU NOT RUN                                                                               |
| Updater/legacy removal   | Native signed updates not configured; reference sources/CI preserved until broader acceptance/signing/hardware gates pass                                                                                       |

## First milestone evidence

- U06: neutral theme and preference behavior verified on the actual supplied UI; screenshot and GPU pixel evidence is in the migration report.
- U04: current Rust/Slint About and actual attribution widget verified.
- U02/U09: generic composer/modal behavior is verified in the real headless UI; IME/PTT, complete profile and image-avatar flows remain pending.
- U13: persistent preference and 24h/12h formatter verified; native chat timestamps in every view are not migrated yet.
- Windows/Arch: native GPU builds and Arch installed-package tests executed; AMD Windows hardware verified, Intel and Linux physical hardware not verified.
- U01/U03/U05/U07/U08/U10/U11/U12 and remaining app/session/media/updater requirements remain explicit migration work, not closed by compilation.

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
