# Rust/Slint requirements map

## Final migration readiness phase

Current continuation is based on `51d4316ce283eb8902271f178ff0d11b48325e86`.
**LOCAL_VALIDATION: native development Windows/Linux proof PASS; legacy retirement completed;
six final clean-SHA package runs remain pending. HOSTED_CI: NOT USED FOR VALIDATION.**
The older six-run checkpoint below is historical and is not acceptance for the
new account/draft/PTT/administration/read-state changes.

Native persistent drafts are bounded/account/conversation scoped, atomic and
plaintext at rest (including corruption quarantine). Profile locking, immutable
account preference destinations, stale scope/session guards and transient
avatar/media cleanup have local tests. Native moderation/category/channel/role
UI uses existing API contracts, canonical realtime/resync reload and protected
reasons. Visibility gates protect unread state. PTT uses physical focused keys,
repeat/synthetic-press vetoes and immediate release on unsafe transitions.

Windows currently passed 90 distinct workspace cases, strict Clippy, actual
Slint/profile-DM/unread/moderation/second-WS and synthetic PCM/video checks.
The newest owned UI fixture targets/predicates were repaired from actual errors;
logs are preserved. Latest Linux quality/UI/owned backend/Slint/WS/SFU verification exited 0. Exact commands,
source state and final readiness belong in
`client/docs/verification/rust-final-coverage.md` and its process manifests.

The operator explicitly deferred only manual sensitivity/VAD (#122), detailed
RTC statistics (#123) and content previews (#124). Compact specifications and
vectors remain in `client/native/tests/reference/`; they are not native PASS.
Physical input/output/camera, Intel/Linux GPU hardware, screen readers/IME and
host Wayland portal acceptance remain NOT RUN. Native routing contracts do not
prove portal consent/frames. No production or merge operation is authorized.

## Accepted retirement before final matrix

The exact 417-row final map is `client/docs/verification/rust-legacy-inventory-final.csv`.
259 obsolete physical files and 18 client-only CI job sections were retired.
60 original golden PNGs and 3 generated contract types were relocated with
SHA256 verification. Shared contracts/generator, backend/server/Compose and
service/security/provenance tooling remain. Minimal npm is developer tooling.
Windows tooling: 51 Node and 13 Python cases; Linux: 46 Node and 13 Python
cases, with 5 Windows-only signer tests explicitly skipped. The canonical
shared generator command passed after a private pinned cache fallback corrected
the missing host CLI; earlier failures remain preserved. No hosted validation,
artifact cleanup, production change or merge occurred.

Final package/runtime audits and twice-repeated clean-SHA Windows/Arch/Integration
runs remain pending and are reported in `rust-final-coverage.md`. External branch
protection/protected signing environment rules and actual certificate signing
are not verified by local tests.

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
