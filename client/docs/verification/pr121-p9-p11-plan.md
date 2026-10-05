# PR #121 P9–P11 implementation plan

Final bounded local acceptance: Windows 2/2 PASS, Arch 2/2 PASS, Integration 2/2
PASS on `df91dd8`. P9 software scope, P10 updater, 27 Release cases per OS and
eligible D/E cleanup have executed. Remaining NO coverage rows/physical acceptance
are explicit in the coverage map. See [final report](rust-final-local.md).
The chronological checklist below preserves prior checkpoints, not pending final runs.

> Execute inline with `superpowers:executing-plans`; no subagents. Small tested
> batches A–F. The user's new brief authorizes the missing UX/updater work and
> supersedes the prior CI-only restriction. Preserve all earlier local evidence.

**Goal:** finish missing native UX and signed-update behavior, measure release
resource use, transfer required coverage, remove only proven obsolete client
items, then pass the final local matrix twice from the resulting source tree.

**Architecture:** extend the existing Slint view, presentation callbacks and Rust
application/media engines. Add bounded desktop and updater modules at their
native boundaries. No API/realtime/media architecture replacement without a
failing local regression that requires one. Keep backend contracts unchanged.

**Tech stack:** Slint 1.18.1/Rust, existing GStreamer/LiveKit, local MSVC and owned
Arch/Compose fixtures; existing process-evidence scripts. GitHub MCP is metadata
and publication only, never a build/test environment.

**Spec:** user attachment `1682dcf6-7745-4355-b7e8-3e2f37921646/Wklejony tekst.txt`
and original U01–U13 definitions in attachment
`e1392224-e0cd-4b5a-8396-789ea25e93e4/Wklejony tekst.txt`, sections 6–7.
Starting head: `6d7f8163316ea5ee9a8a95697362147ce4eb25ae`.

## Global constraints

- Local-only builds/tests. Never dispatch/retry workflows or push to probe CI.
- PR #121 stays draft; no automatic merge or production operation.
- No physical devices, host screen/audio/notifications or visible host GUI.
  Unavailable physical acceptance is NOT RUN, never inferred from synthetic media.
- BEFORE → implement → AFTER → open actual Slint PNGs → inspect pixels, at
  800×600, 1280×800 and 1920×1080 for each changed screen. Keep every prior image.
- Preserve signed metadata/trusted public keys/hash/size/version floor/staging/
  interruption recovery/rollback/platform handoff. Never embed a private signing
  key or publish a production update. Test keys are isolated synthetic fixtures.
- Map each legacy item's requirement, replacement, actual local test, status and
  SAFE TO DELETE before removal. Backend tests/Docker, Compose, storage/SFU/AV,
  shared contracts and deployment/signing security requirements remain protected.
- Do not claim resource improvements from language choice. Keep RSS/private/
  shared-memory metrics distinct, record build identity/duration/cache conditions
  and local Docker versus native-OS limitations.

## Review focus

- Small windows, long names and larger text must retain visible close controls
  and reachable content; modal/media/emoji focus cannot escape to the composer.
- Authenticated image/media failures, cancellation and retry cannot leak data,
  reuse an old account's cache or silently discard a prepared upload.
- Notifications must obey sound/mute/DND and durable deduplication; reconnect
  and the initial history replay cannot replay sounds.
- Hostile update metadata/archive paths, links/reparse points and interrupted
  writes cannot execute or replace unverified payloads, or lower the version floor.
- Cleanup requires equivalent security/behavior coverage, not just similar names
  or a successful native build.

## Batch A — UX audit and missing P9 behavior

Files: `client/native/ui/{app,widgets}.slint`,
`client/native/rust/{headless,presentation,settings,preferences,media_presentation}.rs`,
new focused native UX/desktop test modules as needed, and the verification report.
Existing API/media functions are consumed unchanged unless a regression proves a defect.

- [x] Confirm source/worktree ownership, original requirements and existing tests.
- [x] Render 12 original Windows snapshots: chat/login/settings/About × three
      sizes into `client/native/artifacts/p9-20261004/before/windows`; all exited 0.
- [ ] Complete the U01–U13 status audit with test and visual evidence per item.
- [ ] Extend actual headless UI scenarios/assertions for avatar aspect/cropping,
      private-image states, profile names/X, player state, keyboard/Tab/Escape, emoji,
      text scale and DPI. Capture every newly exercised original scene before fixes.
- [ ] Reproduce missing behavior in tests, then make bounded UI/callback fixes.
- [ ] Finish notification/tray integration with owned isolated test adapters and
      explicit limitations for OS-shell/device acceptance that cannot run safely.
- [ ] Capture/inspect after-images at all three sizes; run Windows/Arch tests.
- [ ] Commit the independently verified UX changes with Test-Evidence trailers.

## Batch B — native updater

Files: new `client/native/rust/updater/` modules for signed metadata, safe staging
and platform handoff; `lib.rs`, native settings/presentation hooks, Rust tests and
packaging only where necessary. Consume the current Electron updater as a security
contract reference; never invoke Electron as the replacement implementation.

- [ ] Audit existing manifest/distribution/version-floor/staging and signing contracts.
- [ ] Specify native states and trust boundary in the report before implementation.
- [ ] Tests first: valid update, invalid signature, hash/size mismatch, downgrade,
      corrupt archive, interrupted staging, symlink/reparse attack and rollback.
- [ ] Implement verified atomic staging/recovery and explicit Windows/Linux
      handoff, disabled without configured trusted keys/feed; no production publication.
- [ ] Run security and integration tests on both local platforms; inspect any
      changed updater UI before/after at the three required sizes; commit separately.

## Batch C — performance and platform evidence

Files: focused native benchmark driver and local measurement script/report.
Consume actual release builds, the existing Slint controller and owned service
fixtures; do not substitute fabricated workload counters for process execution.

- [ ] Establish comparable cold-start, idle, active-chat, large-history, image,
      audio, video, voice-call and video-call release scenarios.
- [ ] Measure RAM categories, CPU, startup, useful GPU data, duration and exact
      executable hash on Windows and Arch; preserve raw samples and summarize limits.
- [ ] Record Intel, Linux physical GPU, physical audio/camera/hotplug and
      Wayland portal/PipeWire as executed evidence or explicit NOT RUN.
- [ ] Fix only measured regressions/leaks with tests; commit measurement tooling
      and evidence independently.

## Batch D — legacy coverage mapping

Files: `client/docs/verification/rust-ci-legacy-map.md` and migration reports.

- [ ] Enumerate every legacy runtime/test/package/dependency/workflow item.
- [ ] Record REQUIREMENT PROVIDED, RUST/SLINT REPLACEMENT, LOCAL TEST, STATUS and
      SAFE TO DELETE YES/NO per item; transfer security requirements before marking YES.
- [ ] Run missing equivalent tests; review consumer references before removal.

## Batch E — bounded legacy removal

Files: only items marked YES in the completed map; client-owned workflow and
package/test orchestration references. Server/shared/protected deployment files
are outside deletion scope.

- [ ] Remove obsolete TS prototype separately after proving no consumers remain.
- [ ] Remove eligible React/Electron runtime, tests and dependencies in small,
      independently tested commits; retain every item still marked NO with a reason.
- [ ] Validate workflow syntax/contracts locally. Preserve Compose/API/security.
- [ ] Verify native production packages exclude Electron/React/Vite/Node/browser
      WebRTC/MediaRecorder/audio/video elements/application JavaScript.

## Batch F — final acceptance

- [ ] Freeze final source and retain earlier reports/packages.
- [ ] Windows complete local matrix run 1 and run 2: PASS.
- [ ] Arch complete local matrix run 1 and run 2: PASS.
- [ ] Integration complete local matrix run 1 and run 2: PASS.
- [ ] Validate report structure, source hashes and ownership-safe cleanup.
- [ ] Push ready small commits, update draft PR through MCP, record automatic CI
      metadata only, and provide the user's complete final status report. No merge.

## Execution ledger

- Local commits `af5e8db` (A1 focus/modal), `ffb824e` (A2 avatar pixels),
  `850fc0b` (A3 embedded font fallback) and `701ffb4` (A4 native emoji picker)
  are complete and tested. A1–A8 were pushed at `d71e31f`; the PR remains draft.
  A single GitHub MCP metadata read observed automatic runs, without reading test
  results or waiting for them. There has been no hosted validation.
- A5 complete: 30 Rust tests on Windows and Arch, strict Clippy, actual UI/media
  and inspected three-size screenshots passed. Loading/cancellation/error/stale
  image, EOF replay and accurate seek regressions are fixed. Upload retry and
  account cache isolation followed in A6.
- A6 complete: explicit thumbnail retry, bounded passive requests, immediate
  cache cancellation and separate avatar/thumbnail roles; Windows/Arch actual
  model tests and three-size visual inspection passed.
- A7 complete: transfer attempts retain their prepared ID/stage; six real HTTP
  retry/cancellation/security regressions and the full 36-test suite pass on both
  OSes. Ambiguous preparation fails closed; backend contract request CR-017 is
  recorded without changing backend files.
- A8 complete: closing/discarding voice state, reconnect/canonical-message
  notification dedup and actual bounded PCM signal passed in the 38-test suites
  on both OSes. Controller close screenshots were opened at all three sizes.
- A9 complete: actual 100/150/200% DPI/Unicode/modal focus and mute/DND/epoch/
  logout action gates pass on both OSes. Actual About/profile DPI images were
  opened at the three logical sizes. OS IME/monitor hotplug remains NOT RUN.
- A10 complete: live old-pin reveal/unpin/reentry/draft preservation and bounded
  focused history pass on Windows and Arch. Both pass 39 Rust tests plus actual
  owned-service API/RTC/UI. Local debug drivers avoid repeated optimized builds;
  the Windows API diagnostic uses a bounded 8 MiB stack after reproduced overflow.
- A11 complete: real Slint voice Send/Retry callbacks, Ogg multipart byte/hash/
  MIME/original-scope checks and exactly-one-send behavior pass on both OSes.
  A corrected regression fixed a stale error banner after successful retry;
  before/after PNGs were opened. Initial wrong-oracle failures are preserved.
- A12 complete: native Slint tray and persisted opt-in close/DND; both OSes pass
  39 tests, Clippy and headless control/lifecycle gates without a host tray.
  Arch additionally passes real SNI/icon/menu/Activate/keepalive/deregistration
  on a private Docker D-Bus/Xvfb desktop. Settings images opened at three sizes.
- A13 complete: native D-Bus/WinRT adapters, opt-in/privacy/lifecycle gates,
  typed activation and cross-scope draft/member context. Both OSes pass 39 tests,
  Clippy, headless notification gates and owned-service API/RTC/UI. Linux also
  passes actual notification protocol/failure cleanup on a private bus. Windows
  physical toast/shortcut operations remain NOT RUN.
- B1 complete: signed native schema, floor, download/recovery and bounded archives;
  17 tests and strict Clippy pass on Windows and local Arch. See rust-updater.md.
  B2 portable directory transactions and independent Rust helper pass 22 tests on
  both OSes. B3 actual Arch makepkg/pacman install/start/rollback/interruption/
  uninstall now passes in a fresh owned container. Updater UI and final package
  acceptance remain in progress.
- Heavy platform builds are serialized after an observed Windows LLVM OOM.
  Keep Windows Cargo jobs at 1 while constrained. Use debug/test iterations;
  full optimized release/package matrices are reserved for completed batches and
  final acceptance (a cold Windows optimized rebuild took about 17 minutes).

- Initial read-only graph query used the existing 3342-node legacy Graphify index;
  it predates native Rust and is not evidence of current native relationships.
- Initial Slint inspection showed missing keyboard activation on clickable rows,
  no emoji picker, no media-overlay Escape/focus trap, and unbounded modal content
  competing with a large AboutSlint badge. A1-A4 fixed those proven regressions.
  Existing native audio/video/API acceptance
  remains the starting point, not a replacement target.

- B4: actual Slint updater controls and guarded confirmation, independent helper
  acknowledgement and package wiring. 61 regular tests per OS, strict Clippy,
  updater/UX and Arch pacman fixtures pass. All changed states were opened at
  three sizes. Release package acceptance and Batch C measurements are next.

- C1: real API/WS/private-media and separate RTC-peer benchmark driver passes
  all nine debug smoke cases on Windows/Arch. Sampling is bounded and raw records
  retained. Release package validation and three-run measurements remain next.

## 2026-10-05 checkpoint

- B5 Windows and Arch Release package/start acceptance PASS. Linux executable
  replacement restart regression fixed; renderer option preserved. See updater report.
- C Release Windows: 27/27 measured workloads PASS; Arch 27/27 also PASS.
- D coverage map committed. E removed 23 replaced prototype files and relocated
  the durable-draft reference/test unchanged; remaining NO rows remain required.
- F complete: Windows/Arch/Integration each passed twice on df91dd8 after the
  owned empty-network teardown fix. Failed prior attempts remain preserved.
  No hosted CI is a validation source.
