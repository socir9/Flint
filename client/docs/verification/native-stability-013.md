# OrbitChat0.1.13 native stability and message UX — source acceptance

The client stays Rust/Slint/GStreamer/LiveKit. This report records implemented
client changes and actual local verification. Two clean Windows and two clean Arch
matrices, each with its own complete controlled service integration, passed on
67e8ecef843fd125884580f30e90add2ecd06f70. Signed packages and publication
are verified separately after integration; physical acceptance is not claimed.

## Causes and corrections

1. Published-track `mute()` invoked directly from Slint called LiveKit's Tokio
   spawn callback outside a runtime: the exact Linux regression reproduced
   `there is no reactor running`. Immediate native/PCM privacy now avoids SDK
   callbacks on UI; the runtime-owning actor applies the published mute state.
2. Coalesced native disable left the SDK muted flag unchanged, so final unmute
   was a no-op. Permitted opening explicitly enables native track. Latest manual,
   PTT, call intent and session cancellation control an independent short-lock
   PCM gate. Both transitions invalidate capture revisions; rejected Unmute is
   retired before rollback so a later device change cannot reopen it.
3. Mute repeatedly tore down native capture; it now gates PCM while keeping an
   initialized input alive. Leave/device replacement still stop the owned pipe.
   Close is bounded; canceled Join/Leave, closed SDK room, source tasks, account
   and stale UI callbacks are handled with epochs/generations and priority intent.
4. Valid device packets over100ms became GST_FLOW_ERROR. Bounded recent PCM is
   reframed to S16LE/mono/48kHz/480samples without terminating capture. Input
   level and sample/nonzero/delivered counters provide data-path evidence.
5. Redundant SDK buffering stalled the shared mixer. Exact10ms frames use the
   documented direct source; device buffers and adaptive NetEq remain unchanged.
   Decoded mixer chunks retain timestamps and expire at consumption, including
   an output-lock wait. Old capture tails expire before submission.
6. Existing keyring/refresh session flow was retained. Nonsecret profile logout
   tombstones prevent restore after unavailable-provider deletion; clearing still
   attempts credential deletion if the marker fails. Malformed/expired/401 cleanup
   has conditional epoch authority; a delayed old restore cannot erase new login.
7. Global busy disabled the composer. It remains usable, preserves Enter and
   Shift+Enter, synchronous Send-button focus and unsent input. Scoped ACK removes
   only exact submitted prefix; snapshots/late completion do not steal other focus.
8. Message toolbar/menu, canonical Unicode reactions/counts/mine, inline edits and
   confirm-before-delete use existing permissions/API. Unsupported backend actions
   are disabled. Native per-card downloads retain length/SHA/auth/cancellation,
   real save state and stable metadata geometry when preview is hidden.
9. Real live-UI acceptance exposed pinned navigation losing its first grouped row
   after resize. Reveal now waits for actual target geometry and does not let
   follow-tail undo it. The validator checks the target's real viewport position,
   preserving the complete timeline introduced in0.1.12 rather than demanding
   that the target be the final row. Review then added delayed-latest ACK and
   intentional-scroll regressions; final clean source evidence records their result.

## Independent review

Read-only peer review found privacy reopening, coalesced unmute, stale PTT UI,
accepted PCM age, stale restore cleanup and marker-failure issues. Actual RED
regressions reproduced the substantive control/data failures. Follow-up producer
review cleared Critical/Important source findings after correction; hardware and
production behavior were explicitly outside that review's evidence.

## Microphone, mute and lifecycle

Synthetic tests execute GStreamer capture, DSP, native source/publication and actual
LiveKit receivers; detection/enumeration alone is never treated as capture proof.
Linux controller opt-ins passed18/18, including published UI mute outside Tokio,
latest mute/Leave after stale device snapshot, rejected Unmute, rapid clicks through
a full queue, rejoin/manual mute, camera cleanup, session cancellation and downloads.
Windows/Linux separate native processes also passed a two-way synthetic room on the
existing SFU, with nonzero PCM, mute/unmute,40rapid cycles, synthetic input/output
replacement and Leave. Logs contain counters/static errors only; grants were stdin.

## Sessions

Eight isolated native processes with actual GNOME Keyring executed encrypted provider
write/read, provider restart, other-profile isolation, unavailable-provider logout,
new login and deletion. Physical reboot and the operator's desktop wallet are not
claimed. Missing/locked Secret Service remains safe session-only operation with
actionable warning; no plaintext password/token fallback was added.

## Latency

Same-waveform, warmed seven-burst synthetic capture→Opus→owned SFU→playback-submission:
baseline median60.0447ms/max89.9560ms; initial candidate50.0266ms/max79.9260ms;
final producer repeat49.9371ms/max79.9843ms. These include encoder/network/NetEq
behavior together and exclude physical ADC/DAC. No physical E2E<150ms claim.

| Phase | Verified boundary |
| --- | --- |
| Capture | Synthetic timestamped PCM; existing20ms device buffer configuration retained; physical capture latency NOT RUN. |
| Encoding | Real native source/Opus used; encoding duration not measured separately. |
| Network | Owned local SFU for timing; separate Windows/Linux SFU call for delivery; network duration not isolated. |
| Jitter buffer | Existing adaptive WebRTC NetEq retained; its duration not measured separately. |
| Playback | Native decoded PCM reaches synthetic output; existing30ms sink buffer retained; physical DAC latency NOT RUN. |
| End to end | Warm synthetic capture-to-playback submission timing only; physical end-to-end NOT RUN. |

## Retained unsuccessful attempts

RED regressions, invalid/missing fixture setup, unavailable guest Git, missing
Node js-yaml before locked npm install, initial root-only keyring capability,
Windows parallel-rustc OOM and launcher argument mistakes are kept in receipts.
One full-suite repeat overlapped replacement of the test executable in the shared
Cargo cache:16child tests failed to launch the removed image and one playback
timing assertion failed under that load. The later serialized whole workspace
passed on both platforms. Original live integration failed at pinned geometry;
the new target and follow-up tests prevent weakening the original coverage.
Opt-ins requiring private MP4 remain explicitly NOT RUN; source tests keep them.
No retained FAIL is presented as a successful run.

## UI screenshots

Actual offscreen Slint screenshots use synthetic users/messages. Supported current
themes are Dark/Light/Navy; Lagoon/Midnight/Pearl/Orchid/Forest references were absent.

![Native hover toolbar](artifacts/native-stability-013/hover-toolbar-navy.png)
![Native message menu](artifacts/native-stability-013/message-actions-1280x800.png)
![Inline edit failure](artifacts/native-stability-013/inline-edit-error.png)
![Attachment metadata and error](artifacts/native-stability-013/attachment-hidden-preview-error.png)

## Modified files

- `client/docs/verification/artifacts/native-stability-013/attachment-hidden-preview-error.png`
- `client/docs/verification/artifacts/native-stability-013/attachment-preview.png`
- `client/docs/verification/artifacts/native-stability-013/hover-toolbar-navy.png`
- `client/docs/verification/artifacts/native-stability-013/inline-edit-error.png`
- `client/docs/verification/artifacts/native-stability-013/message-actions-1280x800.png`
- `client/docs/verification/artifacts/native-stability-013/message-actions-640x480-text125.png`
- `client/docs/verification/artifacts/native-stability-013/message-actions-dark.png`
- `client/docs/verification/artifacts/native-stability-013/message-actions-light.png`
- `client/docs/verification/artifacts/native-stability-013/reaction-counts.png`
- `client/docs/verification/native-message-013-notes.md`
- `client/docs/verification/native-stability-013-evidence.zip`
- `client/docs/verification/native-stability-013-results.json`
- `client/docs/verification/native-stability-013.md`
- `client/native/Cargo.lock`
- `client/native/Cargo.toml`
- `client/native/assets/message-actions/README.md`
- `client/native/assets/message-actions/forward.svg`
- `client/native/assets/message-actions/report.svg`
- `client/native/assets/message-actions/share.svg`
- `client/native/assets/message-actions/source.svg`
- `client/native/assets/message-actions/thread.svg`
- `client/native/examples/voice-call-probe.rs`
- `client/native/rust/application.rs`
- `client/native/rust/composer_ui_tests.rs`
- `client/native/rust/editor.rs`
- `client/native/rust/headless.rs`
- `client/native/rust/main.rs`
- `client/native/rust/media/audio.rs`
- `client/native/rust/media/rtc.rs`
- `client/native/rust/media/voice_latency_tests.rs`
- `client/native/rust/media_presentation.rs`
- `client/native/rust/media_session_tests.rs`
- `client/native/rust/media_transfers.rs`
- `client/native/rust/message013_tests.rs`
- `client/native/rust/message_actions_ui_tests.rs`
- `client/native/rust/network/api.rs`
- `client/native/rust/network/vault.rs`
- `client/native/rust/presentation.rs`
- `client/native/rust/ui019_tests.rs`
- `client/native/tests/api-rust.rs`
- `client/native/ui/app.slint`
- `client/native/ui/call-panel.slint`
- `client/native/ui/message-actions.slint`
- `client/native/ui/settings.slint`
- `client/native/ui/widgets.slint`
- `client/native/update-helper/Cargo.toml`
- `docs/coordination/client-contract-requests.md`
- `docs/coordination/client.md`

## Final clean source verification

Windows builds use CARGO_BUILD_JOBS=1, CARGO_INCREMENTAL=0 and
CARGO_PROFILE_DEV_DEBUG=0/CARGO_PROFILE_TEST_DEBUG=0 after retaining an
allocator failure with debug information enabled. Debug assertions, features and
test coverage were retained. A separate missing-api-executable failure is retained;
the operator confirmed concurrent cleanup of that exact cache, and source rebuild
restored the test. Release artifacts use a separate dedicated cache. No antivirus
exclusion or unrelated process termination was used.

| Platform | Repeat | Whole workspace passed | Failed | Opt-ins ignored in ordinary suite | Integration |
| --- | --- | --- | --- | --- | --- |
| windows | 1 | 318 | 0 | 14 | PASS |
| windows | 2 | 318 | 0 | 14 | PASS |
| arch | 1 | 303 | 0 | 15 | PASS |
| arch | 2 | 303 | 0 | 15 | PASS |

Each matrix also passed cargo fmt, strict Clippy over all targets/features,
workspace build, actual build-info and headless UI/UX/media checks. The ignored
owned RTC/provider cases have separate opt-in receipts; private MP4 and physical
conditions remain explicitly NOT RUN. Counts exclude filtered child summaries.

The latency repeat49.9371/79.9843ms was an actual successful measurement
subtest inside a broader command that ultimately failed on missing private MP4/
codec fixture inputs; it is not an overall PASS. The dedicated after-optimization
invocation passed with median50.0266/max79.9260ms.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\",\"test\",\"--locked\",\"--lib\",\"accepted_remote_pcm_is_not_replayed_after_a_mixer_stall\",\"--\",\"--nocapture\",\"--test-threads=1\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-accepted-mixer-review-red.json",
      "reason": "Actual process exit 101; retained attempt arch-accepted-mixer-review-red; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\",\"/workspace/.tmp/run-rtc-tests.py\",\"cargo\",\"test\",\"--locked\",\"--lib\",\"media::\",\"--\",\"--include-ignored\",\"--nocapture\",\"--test-threads=1\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-audio-and-close-green.json",
      "reason": "Actual process exit 101; retained attempt arch-audio-and-close-green; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/build/debug/orbitchat\",\"--build-info\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-clean-1-build-info.json",
      "reason": "Actual process exit 0; retained attempt arch-clean-1-build-info; clean source 67e8ecef843fd125884580f30e90add2ecd06f70"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\",\"build\",\"--workspace\",\"--locked\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-clean-1-build.json",
      "reason": "Actual process exit 0; retained attempt arch-clean-1-build; clean source 67e8ecef843fd125884580f30e90add2ecd06f70"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\",\"clippy\",\"--workspace\",\"--all-targets\",\"--all-features\",\"--locked\",\"--\",\"-D\",\"warnings\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-clean-1-clippy.json",
      "reason": "Actual process exit 0; retained attempt arch-clean-1-clippy; clean source 67e8ecef843fd125884580f30e90add2ecd06f70"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\",\"fmt\",\"--all\",\"--\",\"--check\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-clean-1-fmt.json",
      "reason": "Actual process exit 0; retained attempt arch-clean-1-fmt; clean source 67e8ecef843fd125884580f30e90add2ecd06f70"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "[\"python\",\"I:\\\\orbi chat\\\\.worktrees\\\\native-stability-013\\\\.tmp\\\\linux-subnet-integration.py\",\"--profile\",\"debug\",\"--image\",\"orbitchat-slint-arch:latest\"]",
      "environment": "Owned Arch/Docker native guest; Windows process receipt wraps Docker execution",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-clean-1-integration.json",
      "reason": "Actual process exit 0; retained attempt arch-clean-1-integration; clean source 67e8ecef843fd125884580f30e90add2ecd06f70"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/build/debug/orbitchat\",\"--verify-media\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-clean-1-verify-media.json",
      "reason": "Actual process exit 0; retained attempt arch-clean-1-verify-media; clean source 67e8ecef843fd125884580f30e90add2ecd06f70"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/build/debug/orbitchat\",\"--verify-ui\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-clean-1-verify-ui.json",
      "reason": "Actual process exit 0; retained attempt arch-clean-1-verify-ui; clean source 67e8ecef843fd125884580f30e90add2ecd06f70"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/build/debug/orbitchat\",\"--verify-ux\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-clean-1-verify-ux.json",
      "reason": "Actual process exit 0; retained attempt arch-clean-1-verify-ux; clean source 67e8ecef843fd125884580f30e90add2ecd06f70"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\",\"test\",\"--workspace\",\"--locked\",\"--all-features\",\"--\",\"--test-threads=1\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-clean-1-workspace.json",
      "reason": "Actual process exit 0; retained attempt arch-clean-1-workspace; clean source 67e8ecef843fd125884580f30e90add2ecd06f70"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/build/debug/orbitchat\",\"--build-info\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-clean-2-build-info.json",
      "reason": "Actual process exit 0; retained attempt arch-clean-2-build-info; clean source 67e8ecef843fd125884580f30e90add2ecd06f70"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\",\"build\",\"--workspace\",\"--locked\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-clean-2-build.json",
      "reason": "Actual process exit 0; retained attempt arch-clean-2-build; clean source 67e8ecef843fd125884580f30e90add2ecd06f70"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\",\"clippy\",\"--workspace\",\"--all-targets\",\"--all-features\",\"--locked\",\"--\",\"-D\",\"warnings\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-clean-2-clippy.json",
      "reason": "Actual process exit 0; retained attempt arch-clean-2-clippy; clean source 67e8ecef843fd125884580f30e90add2ecd06f70"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\",\"fmt\",\"--all\",\"--\",\"--check\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-clean-2-fmt.json",
      "reason": "Actual process exit 0; retained attempt arch-clean-2-fmt; clean source 67e8ecef843fd125884580f30e90add2ecd06f70"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "[\"python\",\"I:\\\\orbi chat\\\\.worktrees\\\\native-stability-013\\\\.tmp\\\\linux-subnet-integration.py\",\"--profile\",\"debug\",\"--image\",\"orbitchat-slint-arch:latest\"]",
      "environment": "Owned Arch/Docker native guest; Windows process receipt wraps Docker execution",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-clean-2-integration.json",
      "reason": "Actual process exit 0; retained attempt arch-clean-2-integration; clean source 67e8ecef843fd125884580f30e90add2ecd06f70"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/build/debug/orbitchat\",\"--verify-media\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-clean-2-verify-media.json",
      "reason": "Actual process exit 0; retained attempt arch-clean-2-verify-media; clean source 67e8ecef843fd125884580f30e90add2ecd06f70"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/build/debug/orbitchat\",\"--verify-ui\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-clean-2-verify-ui.json",
      "reason": "Actual process exit 0; retained attempt arch-clean-2-verify-ui; clean source 67e8ecef843fd125884580f30e90add2ecd06f70"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/build/debug/orbitchat\",\"--verify-ux\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-clean-2-verify-ux.json",
      "reason": "Actual process exit 0; retained attempt arch-clean-2-verify-ux; clean source 67e8ecef843fd125884580f30e90add2ecd06f70"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\",\"test\",\"--workspace\",\"--locked\",\"--all-features\",\"--\",\"--test-threads=1\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-clean-2-workspace.json",
      "reason": "Actual process exit 0; retained attempt arch-clean-2-workspace; clean source 67e8ecef843fd125884580f30e90add2ecd06f70"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\",\"/workspace/.tmp/run-rtc-tests.py\",\"cargo\",\"test\",\"--locked\",\"--lib\",\"owned_coalesced_native_privacy_disable_is_reopened_by_final_unmute\",\"--\",\"--ignored\",\"--nocapture\",\"--test-threads=1\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-coalesced-mute-review-red.json",
      "reason": "Actual process exit 101; retained attempt arch-coalesced-mute-review-red; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\",\"/workspace/.tmp/run-rtc-tests.py\",\"cargo\",\"test\",\"--locked\",\"--lib\",\"media::video::media_session_tests::owned_livekit_selected_codecs_encode_and_decode_real_frames\",\"--\",\"--ignored\",\"--nocapture\",\"--test-threads=1\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-codec-optin-final.json",
      "reason": "Actual process exit 0; retained attempt arch-codec-optin-final; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\",\"/workspace/.tmp/run-rtc-tests.py\",\"cargo\",\"test\",\"--locked\",\"--bin\",\"orbitchat\",\"media_presentation::media_session_tests\",\"--\",\"--include-ignored\",\"--nocapture\",\"--test-threads=1\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-controller-optin-retry.json",
      "reason": "Actual process exit 101; retained attempt arch-controller-optin-retry; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\",\"/workspace/.tmp/run-rtc-tests.py\",\"cargo\",\"test\",\"--locked\",\"--bin\",\"orbitchat\",\"media_presentation::media_session_tests\",\"--\",\"--include-ignored\",\"--nocapture\",\"--test-threads=1\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-controller-optin.json",
      "reason": "Actual process exit 101; retained attempt arch-controller-optin; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\",\"/workspace/.tmp/run-rtc-tests.py\",\"cargo\",\"test\",\"--locked\",\"--bin\",\"orbitchat\",\"media_presentation::media_session_tests\",\"--\",\"--include-ignored\",\"--nocapture\",\"--test-threads=1\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-controller-optins-final.json",
      "reason": "Actual process exit 0; retained attempt arch-controller-optins-final; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\",\"test\",\"--locked\",\"--test\",\"api-rust\",\"corrupt_protected_session_is_erased_without_a_network_login_attempt\",\"--\",\"--nocapture\",\"--test-threads=1\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-corrupt-session-red.json",
      "reason": "Actual process exit 101; retained attempt arch-corrupt-session-red; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\",\"scripts/audit-dependencies.py\",\"--output\",\"artifacts/native-stability-013/dependency-audit-r2\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-dependency-audit-final-retry.json",
      "reason": "Actual process exit 0; retained attempt arch-dependency-audit-final-retry; clean source 1c256583f3c42f19f41f18e06b89e10ae3aae307"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\",\"scripts/audit-dependencies.py\",\"--output\",\"artifacts/native-stability-013/dependency-audit\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-dependency-audit-final.json",
      "reason": "Actual process exit 1; retained attempt arch-dependency-audit-final; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\",\"/workspace/.tmp/run-rtc-tests.py\",\"cargo\",\"test\",\"--locked\",\"--lib\",\"owned_closed_connection_is_reported_and_cleanup_is_idempotent\",\"--\",\"--ignored\",\"--nocapture\",\"--test-threads=1\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-disconnect-red-retry.json",
      "reason": "Actual process exit 101; retained attempt arch-disconnect-red-retry; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\",\"/workspace/.tmp/run-rtc-tests.py\",\"cargo\",\"test\",\"--locked\",\"--lib\",\"owned_closed_connection_is_reported_and_cleanup_is_idempotent\",\"--\",\"--ignored\",\"--nocapture\",\"--test-threads=1\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-disconnect-red.json",
      "reason": "Actual process exit 1; retained attempt arch-disconnect-red; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\",\"test\",\"--locked\",\"--bin\",\"orbitchat\",\"persistent_download_button_starts_a_real_transfer_without_opening_a_test_dialog\",\"--\",\"--nocapture\",\"--test-threads=1\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-download-route-red.json",
      "reason": "Actual process exit 101; retained attempt arch-download-route-red; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/build/debug/orbitchat\",\"--verify-media\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-headless-media-final.json",
      "reason": "Actual process exit 0; retained attempt arch-headless-media-final; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\",\"build\",\"--locked\",\"--bin\",\"orbitchat\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-headless-rebuild-pinfix.json",
      "reason": "Actual process exit 0; retained attempt arch-headless-rebuild-pinfix; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/build/debug/orbitchat\",\"--verify-ux\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-headless-ux-final.json",
      "reason": "Actual process exit 0; retained attempt arch-headless-ux-final; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/build/debug/deps/orbitchat-ea2e0b59d5c3c648\",\"--exact\",\"network::vault::tests::isolated_profile_keyring_restart_phase\",\"--ignored\",\"--nocapture\",\"--test-threads=1\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-keyring-1-write.json",
      "reason": "Actual process exit 0; retained attempt arch-keyring-1-write; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/build/debug/deps/orbitchat-ea2e0b59d5c3c648\",\"--exact\",\"network::vault::tests::isolated_profile_keyring_restart_phase\",\"--ignored\",\"--nocapture\",\"--test-threads=1\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-keyring-2-read.json",
      "reason": "Actual process exit 0; retained attempt arch-keyring-2-read; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/build/debug/deps/orbitchat-ea2e0b59d5c3c648\",\"--exact\",\"network::vault::tests::isolated_profile_keyring_restart_phase\",\"--ignored\",\"--nocapture\",\"--test-threads=1\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-keyring-3-blocked-clear.json",
      "reason": "Actual process exit 0; retained attempt arch-keyring-3-blocked-clear; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/build/debug/deps/orbitchat-ea2e0b59d5c3c648\",\"--exact\",\"network::vault::tests::isolated_profile_keyring_restart_phase\",\"--ignored\",\"--nocapture\",\"--test-threads=1\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-keyring-4-signed-out.json",
      "reason": "Actual process exit 0; retained attempt arch-keyring-4-signed-out; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/build/debug/deps/orbitchat-ea2e0b59d5c3c648\",\"--exact\",\"network::vault::tests::isolated_profile_keyring_restart_phase\",\"--ignored\",\"--nocapture\",\"--test-threads=1\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-keyring-5-write.json",
      "reason": "Actual process exit 0; retained attempt arch-keyring-5-write; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/build/debug/deps/orbitchat-ea2e0b59d5c3c648\",\"--exact\",\"network::vault::tests::isolated_profile_keyring_restart_phase\",\"--ignored\",\"--nocapture\",\"--test-threads=1\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-keyring-6-read.json",
      "reason": "Actual process exit 0; retained attempt arch-keyring-6-read; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/build/debug/deps/orbitchat-ea2e0b59d5c3c648\",\"--exact\",\"network::vault::tests::isolated_profile_keyring_restart_phase\",\"--ignored\",\"--nocapture\",\"--test-threads=1\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-keyring-7-clear.json",
      "reason": "Actual process exit 0; retained attempt arch-keyring-7-clear; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/build/debug/deps/orbitchat-ea2e0b59d5c3c648\",\"--exact\",\"network::vault::tests::isolated_profile_keyring_restart_phase\",\"--ignored\",\"--nocapture\",\"--test-threads=1\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-keyring-8-signed-out.json",
      "reason": "Actual process exit 0; retained attempt arch-keyring-8-signed-out; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\",\"/workspace/.tmp/run-keyring.py\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-keyring-driver-retry.json",
      "reason": "Actual process exit 1; retained attempt arch-keyring-driver-retry; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\",\"/workspace/.tmp/run-keyring.py\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-keyring-driver-user.json",
      "reason": "Actual process exit 0; retained attempt arch-keyring-driver-user; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\",\"/workspace/.tmp/run-keyring.py\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-keyring-driver.json",
      "reason": "Actual process exit 127; retained attempt arch-keyring-driver; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\",\"/workspace/.tmp/run-keyring.py\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-keyring-source-repeat.json",
      "reason": "Actual process exit 0; retained attempt arch-keyring-source-repeat; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\",\"/workspace/.tmp/run-rtc-tests.py\",\"cargo\",\"test\",\"--locked\",\"--bin\",\"orbitchat\",\"latest_manual_mute_and_leave_override_stale_device_reassertion\",\"--\",\"--ignored\",\"--nocapture\",\"--test-threads=1\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-late-mute-review-red.json",
      "reason": "Actual process exit 101; retained attempt arch-late-mute-review-red; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\",\"/workspace/.tmp/run-rtc-tests.py\",\"cargo\",\"test\",\"--locked\",\"--lib\",\"measured_synthetic_capture_opus_sfu_playback_submission\",\"--\",\"--ignored\",\"--nocapture\",\"--test-threads=1\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-latency-after.json",
      "reason": "Actual process exit 0; retained attempt arch-latency-after; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\",\"/workspace/.tmp/run-rtc-tests.py\",\"cargo\",\"test\",\"--locked\",\"--lib\",\"measured_synthetic_capture_opus_sfu_playback_submission\",\"--\",\"--ignored\",\"--nocapture\",\"--test-threads=1\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-latency-before-retry.json",
      "reason": "Actual process exit 0; retained attempt arch-latency-before-retry; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\",\"/workspace/.tmp/run-rtc-tests.py\",\"cargo\",\"test\",\"--locked\",\"--lib\",\"measured_synthetic_capture_opus_sfu_playback_submission\",\"--\",\"--ignored\",\"--nocapture\",\"--test-threads=1\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-latency-before.json",
      "reason": "Actual process exit 101; retained attempt arch-latency-before; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\",\"test\",\"--locked\",\"--bin\",\"orbitchat\",\"media_session_tests\",\"--\",\"--nocapture\",\"--test-threads=1\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-media-controller-and-download-green.json",
      "reason": "Actual process exit 0; retained attempt arch-media-controller-and-download-green; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\",\"/workspace/.tmp/run-rtc-tests.py\",\"cargo\",\"test\",\"--locked\",\"--bin\",\"orbitchat\",\"published_microphone_mute_leave_and_ptt_callbacks_work_outside_tokio\",\"--\",\"--ignored\",\"--nocapture\",\"--test-threads=1\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-mute-green.json",
      "reason": "Actual process exit 0; retained attempt arch-mute-green; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\",\"build\",\"--locked\",\"--bin\",\"orbitchat\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-native-binary-final.json",
      "reason": "Actual process exit 0; retained attempt arch-native-binary-final; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\",\"/workspace/.tmp/run-rtc-tests.py\",\"cargo\",\"test\",\"--locked\",\"--lib\",\"media::rtc::media_session_tests\",\"--\",\"--include-ignored\",\"--nocapture\",\"--test-threads=1\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-optin-rtc-library-retry.json",
      "reason": "Actual process exit 0; retained attempt arch-optin-rtc-library-retry; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\",\"/workspace/.tmp/run-rtc-tests.py\",\"cargo\",\"test\",\"--locked\",\"--lib\",\"media::rtc::media_session_tests\",\"--\",\"--include-ignored\",\"--nocapture\",\"--test-threads=1\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-optin-rtc-library.json",
      "reason": "Actual process exit 101; retained attempt arch-optin-rtc-library; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\",\"scripts/test_package_version.py\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-package-version-final.json",
      "reason": "Actual process exit 0; retained attempt arch-package-version-final; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\",\"test\",\"-p\",\"orbitchat\",\"--bin\",\"orbitchat\",\"presentation::ui019_tests::\",\"--\",\"--nocapture\",\"--test-threads=1\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-pin-followup-green-native.json",
      "reason": "Actual process exit 101; retained attempt arch-pin-followup-green-native; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"docker\",\"exec\",\"-e\",\"CARGO_PROFILE_DEV_DEBUG=0\",\"-e\",\"CARGO_PROFILE_TEST_DEBUG=0\",\"-e\",\"CARGO_BUILD_JOBS=5\",\"-e\",\"CARGO_INCREMENTAL=0\",\"orbitchat-stability-013-r1\",\"node\",\"/workspace/.github/scripts/test-evidence.mjs\",\"run\",\"/workspace/.tmp/evidence-013/arch-pin-followup-green-native.json\",\"--\",\"cargo\",\"test\",\"-p\",\"orbitchat\",\"--bin\",\"orbitchat\",\"presentation::ui019_tests::\",\"--\",\"--nocapture\",\"--test-threads=1\"]",
      "environment": "Owned Arch/Docker native guest; Windows process receipt wraps Docker execution",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-pin-followup-green.json",
      "reason": "Actual process exit 101; retained attempt arch-pin-followup-green; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\",\"test\",\"-p\",\"orbitchat\",\"--bin\",\"orbitchat\",\"presentation::ui019_tests::\",\"--\",\"--nocapture\",\"--test-threads=1\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-pin-followup-green2-native.json",
      "reason": "Actual process exit 0; retained attempt arch-pin-followup-green2-native; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"docker\",\"exec\",\"-e\",\"CARGO_PROFILE_DEV_DEBUG=0\",\"-e\",\"CARGO_PROFILE_TEST_DEBUG=0\",\"-e\",\"CARGO_BUILD_JOBS=5\",\"-e\",\"CARGO_INCREMENTAL=0\",\"orbitchat-stability-013-r1\",\"node\",\"/workspace/.github/scripts/test-evidence.mjs\",\"run\",\"/workspace/.tmp/evidence-013/arch-pin-followup-green2-native.json\",\"--\",\"cargo\",\"test\",\"-p\",\"orbitchat\",\"--bin\",\"orbitchat\",\"presentation::ui019_tests::\",\"--\",\"--nocapture\",\"--test-threads=1\"]",
      "environment": "Owned Arch/Docker native guest; Windows process receipt wraps Docker execution",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-pin-followup-green2.json",
      "reason": "Actual process exit 0; retained attempt arch-pin-followup-green2; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\",\"test\",\"-p\",\"orbitchat\",\"--bin\",\"orbitchat\",\"pin013\",\"--\",\"--nocapture\",\"--test-threads=1\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-pin-followup-red-native.json",
      "reason": "Actual process exit 101; retained attempt arch-pin-followup-red-native; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"docker\",\"exec\",\"-e\",\"CARGO_PROFILE_DEV_DEBUG=0\",\"-e\",\"CARGO_PROFILE_TEST_DEBUG=0\",\"-e\",\"CARGO_BUILD_JOBS=5\",\"-e\",\"CARGO_INCREMENTAL=0\",\"orbitchat-stability-013-r1\",\"node\",\"/workspace/.github/scripts/test-evidence.mjs\",\"run\",\"/workspace/.tmp/evidence-013/arch-pin-followup-red-native.json\",\"--\",\"cargo\",\"test\",\"-p\",\"orbitchat\",\"--bin\",\"orbitchat\",\"pin013\",\"--\",\"--nocapture\",\"--test-threads=1\"]",
      "environment": "Owned Arch/Docker native guest; Windows process receipt wraps Docker execution",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-pin-followup-red.json",
      "reason": "Actual process exit 101; retained attempt arch-pin-followup-red; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\",\"test\",\"--locked\",\"--bin\",\"orbitchat\",\"polish012_reveal_preserves_the_complete_loaded_timeline\",\"--\",\"--nocapture\",\"--test-threads=1\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-pin-resize-existing-green.json",
      "reason": "Actual process exit 0; retained attempt arch-pin-resize-existing-green; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "[\"cargo\",\"test\",\"--locked\",\"--bin\",\"orbitchat\",\"revealed_first_grouped_message_stays_visible_across_viewport_resize\",\"--\",\"--nocapture\",\"--test-threads=1\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-pin-resize-integration-green.json",
      "reason": "Actual process exit 101; retained attempt arch-pin-resize-integration-green; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "[\"cargo\",\"test\",\"--locked\",\"--bin\",\"orbitchat\",\"revealed_first_grouped_message_stays_visible_across_viewport_resize\",\"--\",\"--nocapture\",\"--test-threads=1\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-pin-resize-integration-green2.json",
      "reason": "Actual process exit 0; retained attempt arch-pin-resize-integration-green2; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "[\"cargo\",\"test\",\"--locked\",\"--bin\",\"orbitchat\",\"revealed_first_grouped_message_stays_visible_across_viewport_resize\",\"--\",\"--nocapture\",\"--test-threads=1\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-pin-resize-integration-red.json",
      "reason": "Actual process exit 101; retained attempt arch-pin-resize-integration-red; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\",\"/workspace/.tmp/run-rtc-tests.py\",\"cargo\",\"test\",\"--locked\",\"--bin\",\"orbitchat\",\"media_presentation::media_session_tests\",\"--\",\"--include-ignored\",\"--nocapture\",\"--test-threads=1\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-privacy-and-mixer-review-green.json",
      "reason": "Actual process exit 101; retained attempt arch-privacy-and-mixer-review-green; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\",\"/workspace/.tmp/run-rtc-tests.py\",\"cargo\",\"test\",\"--locked\",\"--bin\",\"orbitchat\",\"rejected_unmute_cannot_reopen_after_a_successful_device_gate_recovery\",\"--\",\"--ignored\",\"--nocapture\",\"--test-threads=1\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-rejected-unmute-review-red.json",
      "reason": "Actual process exit 101; retained attempt arch-rejected-unmute-review-red; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\",\"/workspace/.tmp/run-rtc-tests.py\",\"cargo\",\"test\",\"--locked\",\"--lib\",\"media::\",\"--\",\"--include-ignored\",\"--nocapture\",\"--test-threads=1\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-rtc-and-latency-final.json",
      "reason": "Actual process exit 101; retained attempt arch-rtc-and-latency-final; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\",\"/workspace/.tmp/run-rtc-tests.py\",\"cargo\",\"test\",\"--locked\",\"--lib\",\"media::rtc::media_session_tests\",\"--\",\"--include-ignored\",\"--nocapture\",\"--test-threads=1\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-rtc-codecs-final.json",
      "reason": "Actual process exit 0; retained attempt arch-rtc-codecs-final; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "[\"C:\\\\Python312\\\\python.exe\",\"client/native/scripts/verify-ci-backend.py\",\"--profile\",\"debug\",\"--image\",\"orbitchat-slint-arch:latest\"]",
      "environment": "Owned Arch/Docker native guest; Windows process receipt wraps Docker execution",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-service-integration-precommit.json",
      "reason": "Actual process exit 1; retained attempt arch-service-integration-precommit; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "[\"C:\\\\Python312\\\\python.exe\",\".tmp/linux-subnet-integration.py\",\"--profile\",\"debug\",\"--image\",\"orbitchat-slint-arch:latest\"]",
      "environment": "Owned Arch/Docker native guest; Windows process receipt wraps Docker execution",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-service-integration-subnet-retry.json",
      "reason": "Actual process exit 1; retained attempt arch-service-integration-subnet-retry; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "[\"C:\\\\Python312\\\\python.exe\",\".tmp/linux-subnet-integration.py\",\"--profile\",\"debug\",\"--image\",\"orbitchat-slint-arch:latest\"]",
      "environment": "Owned Arch/Docker native guest; Windows process receipt wraps Docker execution",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-service-integration-subnet.json",
      "reason": "Actual process exit 2; retained attempt arch-service-integration-subnet; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\",\"clippy\",\"--workspace\",\"--all-targets\",\"--all-features\",\"--locked\",\"--\",\"-D\",\"warnings\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-source-clippy-a1.json",
      "reason": "Actual process exit 0; retained attempt arch-source-clippy-a1; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\",\"clippy\",\"--workspace\",\"--all-targets\",\"--all-features\",\"--locked\",\"--\",\"-D\",\"warnings\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-source-clippy-final.json",
      "reason": "Actual process exit 0; retained attempt arch-source-clippy-final; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\",\"test\",\"--workspace\",\"--locked\",\"--\",\"--test-threads=1\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-source-workspace-a1.json",
      "reason": "Actual process exit 0; retained attempt arch-source-workspace-a1; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\",\"test\",\"--workspace\",\"--locked\",\"--\",\"--test-threads=1\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-source-workspace-final.json",
      "reason": "Actual process exit 101; retained attempt arch-source-workspace-final; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\",\"test\",\"--locked\",\"--lib\",\"--\",\"--nocapture\",\"--test-threads=1\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-vault-and-audio-green.json",
      "reason": "Actual process exit 101; retained attempt arch-vault-and-audio-green; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\",\"build\",\"--locked\",\"--example\",\"voice-call-probe\"]",
      "environment": "Owned Arch/Docker native guest",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-voice-probe-build.json",
      "reason": "Actual process exit 0; retained attempt arch-voice-probe-build; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"--platform\",\"Linux\",\"--area\",\"client\",\"--\",\"docker\",\"exec\",\"-e\",\"RUST_TEST_THREADS=1\",\"-e\",\"CARGO_BUILD_JOBS=5\",\"-e\",\"CARGO_INCREMENTAL=0\",\"orbitchat-stability-013-r1\",\"cargo\",\"test\",\"--workspace\",\"--all-features\",\"--\",\"--test-threads=1\"]",
      "environment": "Owned Arch/Docker native guest; Windows process receipt wraps Docker execution",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-workspace-pinfix-final-b.json",
      "reason": "Actual process exit 127; retained attempt arch-workspace-pinfix-final-b; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"docker\",\"exec\",\"-e\",\"RUST_TEST_THREADS=1\",\"-e\",\"CARGO_BUILD_JOBS=5\",\"-e\",\"CARGO_INCREMENTAL=0\",\"orbitchat-stability-013-r1\",\"cargo\",\"test\",\"--workspace\",\"--all-features\",\"--\",\"--test-threads=1\"]",
      "environment": "Owned Arch/Docker native guest; Windows process receipt wraps Docker execution",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-workspace-pinfix-final-c.json",
      "reason": "Actual process exit 0; retained attempt arch-workspace-pinfix-final-c; candidate source before clean committed repetitions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"Linux\",\"Docker\",\"--\",\"docker\",\"exec\",\"-e\",\"RUST_TEST_THREADS=1\",\"-e\",\"CARGO_BUILD_JOBS=5\",\"-e\",\"CARGO_INCREMENTAL=0\",\"orbitchat-stability-013-r1\",\"cargo\",\"test\",\"--workspace\",\"--all-features\",\"--\",\"--test-threads=1\"]",
      "environment": "Owned Arch/Docker native guest; Windows process receipt wraps Docker execution",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/arch-workspace-pinfix-final.json",
      "reason": "Actual process exit 127; retained attempt arch-workspace-pinfix-final; candidate source before clean committed repetitions"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\",\"-NoProfile\",\"-Command\",\"& ./client/native/scripts/native-cargo.ps1 -CargoArguments @('test','--locked','--lib','media::audio::tests','--','--nocapture')\"]",
      "environment": "Windows x64 native/PowerShell headless fixtures",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/windows-audio-red.json",
      "reason": "Actual process exit 1; retained attempt windows-audio-red; candidate source before clean committed repetitions"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\",\"-NoProfile\",\"-Command\",\"& ./client/native/scripts/native-cargo.ps1 -CargoArguments @('test','--locked','--lib','media::audio::tests','--','--nocapture')\"]",
      "environment": "Windows x64 native/PowerShell headless fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/windows-baseline-retry.json",
      "reason": "Actual process exit 0; retained attempt windows-baseline-retry; candidate source before clean committed repetitions"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\",\"-NoProfile\",\"-File\",\"client/native/scripts/native-cargo.ps1\",\"test\",\"--locked\",\"--lib\",\"media::audio::tests\",\"--\",\"--nocapture\"]",
      "environment": "Windows x64 native/PowerShell headless fixtures",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/windows-baseline.json",
      "reason": "Actual process exit 1; retained attempt windows-baseline; candidate source before clean committed repetitions"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\",\"-NoProfile\",\"-NonInteractive\",\"-Command\",\"& ./client/native/scripts/native-cargo.ps1 -CargoArguments @('fmt','--all','--','--check')\"]",
      "environment": "Windows x64 native/PowerShell headless fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/windows-clean-1-fmt.json",
      "reason": "Actual process exit 0; retained attempt windows-clean-1-fmt; clean source 67e8ecef843fd125884580f30e90add2ecd06f70"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "[\"pwsh\",\"-NoProfile\",\"-NonInteractive\",\"-Command\",\"& ./client/native/scripts/native-cargo.ps1 -CommandArguments @('node','scripts/verify-windows-api.mjs')\"]",
      "environment": "Windows x64 native/PowerShell headless fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/windows-clean-1-integration.json",
      "reason": "Actual process exit 0; retained attempt windows-clean-1-integration; clean source 67e8ecef843fd125884580f30e90add2ecd06f70"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\",\"-NoProfile\",\"-NonInteractive\",\"-Command\",\"& ./client/native/scripts/native-cargo.ps1 -CommandArguments @('I:/OrbitChat-BuildCache/windows-native/debug/orbitchat.exe','--build-info')\"]",
      "environment": "Windows x64 native/PowerShell headless fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/windows-clean-1-retry1-build-info.json",
      "reason": "Actual process exit 0; retained attempt windows-clean-1-retry1-build-info; clean source 67e8ecef843fd125884580f30e90add2ecd06f70"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\",\"-NoProfile\",\"-NonInteractive\",\"-Command\",\"& ./client/native/scripts/native-cargo.ps1 -CargoArguments @('build','--workspace','--locked')\"]",
      "environment": "Windows x64 native/PowerShell headless fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/windows-clean-1-retry1-build.json",
      "reason": "Actual process exit 0; retained attempt windows-clean-1-retry1-build; clean source 67e8ecef843fd125884580f30e90add2ecd06f70"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\",\"-NoProfile\",\"-NonInteractive\",\"-Command\",\"& ./client/native/scripts/native-cargo.ps1 -CargoArguments @('clippy','--workspace','--all-targets','--all-features','--locked','--','-D','warnings')\"]",
      "environment": "Windows x64 native/PowerShell headless fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/windows-clean-1-retry1-clippy.json",
      "reason": "Actual process exit 0; retained attempt windows-clean-1-retry1-clippy; clean source 67e8ecef843fd125884580f30e90add2ecd06f70"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\",\"-NoProfile\",\"-NonInteractive\",\"-Command\",\"& ./client/native/scripts/native-cargo.ps1 -CargoArguments @('fmt','--all','--','--check')\"]",
      "environment": "Windows x64 native/PowerShell headless fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/windows-clean-1-retry1-fmt.json",
      "reason": "Actual process exit 0; retained attempt windows-clean-1-retry1-fmt; clean source 67e8ecef843fd125884580f30e90add2ecd06f70"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\",\"-NoProfile\",\"-NonInteractive\",\"-Command\",\"& ./client/native/scripts/native-cargo.ps1 -CommandArguments @('I:/OrbitChat-BuildCache/windows-native/debug/orbitchat.exe','--verify-media')\"]",
      "environment": "Windows x64 native/PowerShell headless fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/windows-clean-1-retry1-verify-media.json",
      "reason": "Actual process exit 0; retained attempt windows-clean-1-retry1-verify-media; clean source 67e8ecef843fd125884580f30e90add2ecd06f70"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\",\"-NoProfile\",\"-NonInteractive\",\"-Command\",\"& ./client/native/scripts/native-cargo.ps1 -CommandArguments @('I:/OrbitChat-BuildCache/windows-native/debug/orbitchat.exe','--verify-ui')\"]",
      "environment": "Windows x64 native/PowerShell headless fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/windows-clean-1-retry1-verify-ui.json",
      "reason": "Actual process exit 0; retained attempt windows-clean-1-retry1-verify-ui; clean source 67e8ecef843fd125884580f30e90add2ecd06f70"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\",\"-NoProfile\",\"-NonInteractive\",\"-Command\",\"& ./client/native/scripts/native-cargo.ps1 -CommandArguments @('I:/OrbitChat-BuildCache/windows-native/debug/orbitchat.exe','--verify-ux')\"]",
      "environment": "Windows x64 native/PowerShell headless fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/windows-clean-1-retry1-verify-ux.json",
      "reason": "Actual process exit 0; retained attempt windows-clean-1-retry1-verify-ux; clean source 67e8ecef843fd125884580f30e90add2ecd06f70"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\",\"-NoProfile\",\"-NonInteractive\",\"-Command\",\"& ./client/native/scripts/native-cargo.ps1 -CargoArguments @('test','--workspace','--locked','--all-features','--','--test-threads=1')\"]",
      "environment": "Windows x64 native/PowerShell headless fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/windows-clean-1-retry1-workspace.json",
      "reason": "Actual process exit 0; retained attempt windows-clean-1-retry1-workspace; clean source 67e8ecef843fd125884580f30e90add2ecd06f70"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\",\"-NoProfile\",\"-NonInteractive\",\"-Command\",\"& ./client/native/scripts/native-cargo.ps1 -CargoArguments @('test','--workspace','--locked','--all-features','--','--test-threads=1')\"]",
      "environment": "Windows x64 native/PowerShell headless fixtures",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/windows-clean-1-workspace.json",
      "reason": "Actual process exit 1; retained attempt windows-clean-1-workspace; clean source 67e8ecef843fd125884580f30e90add2ecd06f70"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\",\"-NoProfile\",\"-NonInteractive\",\"-Command\",\"& ./client/native/scripts/native-cargo.ps1 -CommandArguments @('I:/OrbitChat-BuildCache/windows-native/debug/orbitchat.exe','--build-info')\"]",
      "environment": "Windows x64 native/PowerShell headless fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/windows-clean-2-build-info.json",
      "reason": "Actual process exit 0; retained attempt windows-clean-2-build-info; clean source 67e8ecef843fd125884580f30e90add2ecd06f70"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\",\"-NoProfile\",\"-NonInteractive\",\"-Command\",\"& ./client/native/scripts/native-cargo.ps1 -CargoArguments @('build','--workspace','--locked')\"]",
      "environment": "Windows x64 native/PowerShell headless fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/windows-clean-2-build.json",
      "reason": "Actual process exit 0; retained attempt windows-clean-2-build; clean source 67e8ecef843fd125884580f30e90add2ecd06f70"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\",\"-NoProfile\",\"-NonInteractive\",\"-Command\",\"& ./client/native/scripts/native-cargo.ps1 -CargoArguments @('clippy','--workspace','--all-targets','--all-features','--locked','--','-D','warnings')\"]",
      "environment": "Windows x64 native/PowerShell headless fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/windows-clean-2-clippy.json",
      "reason": "Actual process exit 0; retained attempt windows-clean-2-clippy; clean source 67e8ecef843fd125884580f30e90add2ecd06f70"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\",\"-NoProfile\",\"-NonInteractive\",\"-Command\",\"& ./client/native/scripts/native-cargo.ps1 -CargoArguments @('fmt','--all','--','--check')\"]",
      "environment": "Windows x64 native/PowerShell headless fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/windows-clean-2-fmt.json",
      "reason": "Actual process exit 0; retained attempt windows-clean-2-fmt; clean source 67e8ecef843fd125884580f30e90add2ecd06f70"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "[\"pwsh\",\"-NoProfile\",\"-NonInteractive\",\"-Command\",\"& ./client/native/scripts/native-cargo.ps1 -CommandArguments @('node','scripts/verify-windows-api.mjs')\"]",
      "environment": "Windows x64 native/PowerShell headless fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/windows-clean-2-integration.json",
      "reason": "Actual process exit 0; retained attempt windows-clean-2-integration; clean source 67e8ecef843fd125884580f30e90add2ecd06f70"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\",\"-NoProfile\",\"-NonInteractive\",\"-Command\",\"& ./client/native/scripts/native-cargo.ps1 -CommandArguments @('I:/OrbitChat-BuildCache/windows-native/debug/orbitchat.exe','--verify-media')\"]",
      "environment": "Windows x64 native/PowerShell headless fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/windows-clean-2-verify-media.json",
      "reason": "Actual process exit 0; retained attempt windows-clean-2-verify-media; clean source 67e8ecef843fd125884580f30e90add2ecd06f70"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\",\"-NoProfile\",\"-NonInteractive\",\"-Command\",\"& ./client/native/scripts/native-cargo.ps1 -CommandArguments @('I:/OrbitChat-BuildCache/windows-native/debug/orbitchat.exe','--verify-ui')\"]",
      "environment": "Windows x64 native/PowerShell headless fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/windows-clean-2-verify-ui.json",
      "reason": "Actual process exit 0; retained attempt windows-clean-2-verify-ui; clean source 67e8ecef843fd125884580f30e90add2ecd06f70"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\",\"-NoProfile\",\"-NonInteractive\",\"-Command\",\"& ./client/native/scripts/native-cargo.ps1 -CommandArguments @('I:/OrbitChat-BuildCache/windows-native/debug/orbitchat.exe','--verify-ux')\"]",
      "environment": "Windows x64 native/PowerShell headless fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/windows-clean-2-verify-ux.json",
      "reason": "Actual process exit 0; retained attempt windows-clean-2-verify-ux; clean source 67e8ecef843fd125884580f30e90add2ecd06f70"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\",\"-NoProfile\",\"-NonInteractive\",\"-Command\",\"& ./client/native/scripts/native-cargo.ps1 -CargoArguments @('test','--workspace','--locked','--all-features','--','--test-threads=1')\"]",
      "environment": "Windows x64 native/PowerShell headless fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/windows-clean-2-workspace.json",
      "reason": "Actual process exit 0; retained attempt windows-clean-2-workspace; clean source 67e8ecef843fd125884580f30e90add2ecd06f70"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\",\"-NoProfile\",\"-NonInteractive\",\"-Command\",\"& ./client/native/scripts/native-cargo.ps1 -CargoArguments @('test','--test','api-rust','--all-features','--locked','--','--test-threads=1')\"]",
      "environment": "Windows x64 native/PowerShell headless fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/windows-clean-api-executable-recovery.json",
      "reason": "Actual process exit 0; retained attempt windows-clean-api-executable-recovery; clean source 67e8ecef843fd125884580f30e90add2ecd06f70"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\",\"-NoProfile\",\"-NonInteractive\",\"-Command\",\"& ./client/native/scripts/native-cargo.ps1 -CargoArguments @('test','--workspace','--all-features','--locked','--no-run')\"]",
      "environment": "Windows x64 native/PowerShell headless fixtures",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/windows-clean-test-executables-recovery.json",
      "reason": "Actual process exit 1; retained attempt windows-clean-test-executables-recovery; clean source 67e8ecef843fd125884580f30e90add2ecd06f70"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\",\"-NoProfile\",\"-Command\",\"& ./client/native/scripts/native-cargo.ps1 -CargoArguments @('test','--locked','--test','api-rust','delayed_invalid_restore_cannot_clear_a_newly_authenticated_session','--','--nocapture')\"]",
      "environment": "Windows x64 native/PowerShell headless fixtures",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/windows-delayed-restore-review-red-retry.json",
      "reason": "Actual process exit 1; retained attempt windows-delayed-restore-review-red-retry; candidate source before clean committed repetitions"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\",\"-NoProfile\",\"-Command\",\"& ./client/native/scripts/native-cargo.ps1 -CargoArguments @('test','--locked','--test','api-rust','delayed_invalid_restore_cannot_clear_a_newly_authenticated_session','--','--nocapture')\"]",
      "environment": "Windows x64 native/PowerShell headless fixtures",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/windows-delayed-restore-review-red.json",
      "reason": "Actual process exit 1; retained attempt windows-delayed-restore-review-red; candidate source before clean committed repetitions"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\",\"fmt\",\"--manifest-path\",\"client/native/Cargo.toml\",\"--all\",\"--\",\"--check\"]",
      "environment": "Windows x64 native/PowerShell headless fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/windows-format-final.json",
      "reason": "Actual process exit 0; retained attempt windows-format-final; candidate source before clean committed repetitions"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\",\"-NoProfile\",\"-Command\",\"& ./client/native/scripts/native-cargo.ps1 -CargoArguments @('build','--locked','--bin','orbitchat')\"]",
      "environment": "Windows x64 native/PowerShell headless fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/windows-native-binary-final.json",
      "reason": "Actual process exit 0; retained attempt windows-native-binary-final; candidate source before clean committed repetitions"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:\\\\Python312\\\\python.exe\",\"client/native/scripts/test_package_version.py\"]",
      "environment": "Windows x64 native/PowerShell headless fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/windows-package-version-final.json",
      "reason": "Actual process exit 0; retained attempt windows-package-version-final; candidate source before clean committed repetitions"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\",\"-NoProfile\",\"-Command\",\"& ./client/native/scripts/native-cargo.ps1 -CargoArguments @('test','--locked','--bin','orbitchat','revealed_first_grouped_message_stays_visible_across_viewport_resize','--','--nocapture','--test-threads=1')\"]",
      "environment": "Windows x64 native/PowerShell headless fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/windows-pin-resize-green.json",
      "reason": "Actual process exit 0; retained attempt windows-pin-resize-green; candidate source before clean committed repetitions"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\",\"-NoProfile\",\"-Command\",\"& ./client/native/scripts/native-cargo.ps1 -CargoArguments @('clippy','--workspace','--all-targets','--all-features','--locked','--','-D','warnings')\"]",
      "environment": "Windows x64 native/PowerShell headless fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/windows-preflight-clippy-retry.json",
      "reason": "Actual process exit 0; retained attempt windows-preflight-clippy-retry; candidate source before clean committed repetitions"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\",\"-NoProfile\",\"-Command\",\"& ./client/native/scripts/native-cargo.ps1 -CargoArguments @('clippy','--workspace','--all-targets','--all-features','--locked','--','-D','warnings')\"]",
      "environment": "Windows x64 native/PowerShell headless fixtures",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/windows-preflight-clippy.json",
      "reason": "Actual process exit 1; retained attempt windows-preflight-clippy; candidate source before clean committed repetitions"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "[\"pwsh\",\"-NoProfile\",\"-Command\",\"& ./client/native/scripts/native-cargo.ps1 -CommandArguments @('node','scripts/verify-windows-api.mjs')\"]",
      "environment": "Windows x64 native/PowerShell headless fixtures",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/windows-service-integration-precommit.json",
      "reason": "Actual process exit 1; retained attempt windows-service-integration-precommit; candidate source before clean committed repetitions"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\",\"-NoProfile\",\"-Command\",\"& ./client/native/scripts/native-cargo.ps1 -CargoArguments @('clippy','--workspace','--all-targets','--all-features','--locked','--','-D','warnings')\"]",
      "environment": "Windows x64 native/PowerShell headless fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/windows-source-clippy-final.json",
      "reason": "Actual process exit 0; retained attempt windows-source-clippy-final; candidate source before clean committed repetitions"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\",\"-NoProfile\",\"-Command\",\"& ./client/native/scripts/native-cargo.ps1 -CargoArguments @('build','--locked','--bin','orbitchat')\"]",
      "environment": "Windows x64 native/PowerShell headless fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/windows-source-headless-rebuild.json",
      "reason": "Actual process exit 0; retained attempt windows-source-headless-rebuild; candidate source before clean committed repetitions"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\",\"-NoProfile\",\"-Command\",\"& ./client/native/scripts/native-cargo.ps1 -CargoArguments @('test','--workspace','--locked','--','--test-threads=1')\"]",
      "environment": "Windows x64 native/PowerShell headless fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/windows-source-workspace-a1.json",
      "reason": "Actual process exit 0; retained attempt windows-source-workspace-a1; candidate source before clean committed repetitions"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\",\"-NoProfile\",\"-Command\",\"& ./client/native/scripts/native-cargo.ps1 -CargoArguments @('test','--workspace','--locked','--','--test-threads=1')\"]",
      "environment": "Windows x64 native/PowerShell headless fixtures",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/windows-source-workspace-a2.json",
      "reason": "Actual process exit 1; retained attempt windows-source-workspace-a2; candidate source before clean committed repetitions"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\",\"-NoProfile\",\"-Command\",\"& ./client/native/scripts/native-cargo.ps1 -CargoArguments @('test','--workspace','--locked','--','--test-threads=1')\"]",
      "environment": "Windows x64 native/PowerShell headless fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/windows-source-workspace-a3-serial.json",
      "reason": "Actual process exit 0; retained attempt windows-source-workspace-a3-serial; candidate source before clean committed repetitions"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"node\",\"--test\",\"client/native/tests/theme-contract.test.mjs\",\"client/native/tests/workflow-contract.test.mjs\",\"client/native/scripts/windows-signing-contract.test.mjs\",\"client/scripts/windows-services.test.mjs\",\".github/scripts/test-evidence.test.mjs\",\".github/scripts/verify-machine-evidence.test.mjs\"]",
      "environment": "Windows x64 native/PowerShell headless fixtures",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/windows-tooling-a1.json",
      "reason": "Actual process exit 1; retained attempt windows-tooling-a1; candidate source before clean committed repetitions"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"node\",\"--test\",\"client/native/tests/theme-contract.test.mjs\",\"client/native/tests/workflow-contract.test.mjs\",\"client/native/scripts/windows-signing-contract.test.mjs\",\"client/scripts/windows-services.test.mjs\",\".github/scripts/test-evidence.test.mjs\",\".github/scripts/verify-machine-evidence.test.mjs\"]",
      "environment": "Windows x64 native/PowerShell headless fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/windows-tooling-a2.json",
      "reason": "Actual process exit 0; retained attempt windows-tooling-a2; candidate source before clean committed repetitions"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\",\"-NoProfile\",\"-Command\",\"& ./client/native/scripts/native-cargo.ps1 -CargoArguments @('build','--locked','--example','voice-call-probe')\"]",
      "environment": "Windows x64 native/PowerShell headless fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/windows-voice-probe-build.json",
      "reason": "Actual process exit 0; retained attempt windows-voice-probe-build; candidate source before clean committed repetitions"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\",\"-NoProfile\",\"-Command\",\"& ./client/native/scripts/native-cargo.ps1 -CargoArguments @('test','--workspace','--locked','--','--test-threads=1')\"]",
      "environment": "Windows x64 native/PowerShell headless fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/windows-workspace-pinfix-final.json",
      "reason": "Actual process exit 0; retained attempt windows-workspace-pinfix-final; candidate source before clean committed repetitions"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "python .tmp/remote-013/cross-voice.py -> [\"I:/OrbitChat-BuildCache/windows-native/debug/examples/voice-call-probe.exe\"]",
      "environment": "Two separate native peers; production SFU; synthetic GStreamer input/output; no configuration mutation",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/cross-voice.json",
      "reason": "Actual native process exit 0; nonzero PCM, mute/unmute,40rapid cycles,input/output replacement,Leave; credentials stdin/memory only"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "python .tmp/remote-013/cross-voice.py -> [\"docker\", \"exec\", \"-i\", \"orbitchat-stability-013-r1\", \"/build/debug/examples/voice-call-probe\"]",
      "environment": "Two separate native peers; production SFU; synthetic GStreamer input/output; no configuration mutation",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-stability-013/cross-voice.json",
      "reason": "Actual native process exit 0; nonzero PCM, mute/unmute,40rapid cycles,input/output replacement,Leave; credentials stdin/memory only"
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "integration",
      "command": "NOT RUN \u2014 physical microphone/speaker/camera, real desktop, system reboot, OS save dialog",
      "environment": "Headless/synthetic boundary required by AGENTS.md",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "No host GUI/media/desktop access; synthetic data/control evidence is reported separately."
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "integration",
      "command": "NOT RUN \u2014 physical microphone/speaker/camera, real desktop, system reboot, OS save dialog",
      "environment": "Headless/synthetic boundary required by AGENTS.md",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "No host GUI/media/desktop access; synthetic data/control evidence is reported separately."
    }
  ],
  "limitations": [
    "Local process evidence is not hosted CI; CI is not used for validation.",
    "Physical microphones/speakers, actual Windows privacy permissions, hardware AEC/latency and independent WAN are NOT RUN.",
    "Native Secret Service/provider/process restart was executed; a physical system reboot was NOT RUN.",
    "Forward/share/report/thread have no backend contract and remain disabled; no backend/security policy change.",
    "Twelve server-supported reaction emoji are available, including complete multicodepoint heart; unsupported Unicode is not offered as an active API action.",
    "Physical end-to-end latency and separate ADC/encoding/network/NetEq/DAC latency are not measured. Controlled synthetic warm burst timing includes Opus/SFU to playback submission.",
    "Failed RED, fixture setup, dependency setup, OOM and interrupted shared-cache attempts are retained and distinguished from final runs.",
    "Source acceptance is bound to clean67e8ece. Signed integration packages, installer/update/rollback and public delivery have separate later receipts; physical acceptance remains NOT RUN."
  ]
}
```
