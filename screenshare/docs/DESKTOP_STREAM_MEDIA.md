# Desktop stream GPU and audio repair

Base: integration `001e4b58a91dd3ba884c66fac46e6ce5c88f3674` (Flint0.2.26). This is a Windows/Linux source fix; no version bump or updater publication.

## Behavior

- AV1, H264 and HEVC can use FFmpeg's AMF, NVENC, QSV or VAAPI encoder and send complete access units through the existing WebRTC pre-encoded API. VAAPI considers available render nodes, including multi-GPU systems. Encoder startup must produce a complete keyframe. Unavailable hardware retains the compatible SDK fallback. Diagnostics name the actual FFmpeg backend only after encoded RTP progress; they do not fabricate WebRTC's power-efficiency flag.
- AnnexB parsing handles split/duplicate driver AUDs; AV1 uses bounded IVF framing and sequence/header validation. Keyframe and congestion requests are retained through the reconfiguration cooldown, including the requested encoding FPS. Raw frames may be dropped for bounded latency; encoded reference frames are not arbitrarily discarded.
- Microphones use48kHz PCM without the SDK device track's forced automatic gain/noise suppression. Input volume applies to the transmitted PCM. Mute stops capture, unmute restarts it, and device changes during a call reach the worker. The system default resolves through the OS rather than the first enumerated SDK input. Capture failure is visible in call feedback. Duplicate friendly names are rejected instead of recording an ambiguous input.
- Screen audio mixes individual permitted applications at48kHz stereo. Windows uses include-tree WASAPI captures, excluding Flint/Element and avoiding overlapping trees; Linux records individual Pulse sink-inputs with the existing libpulse/parec utility. Streams are refreshed for new applications and removed when no longer permitted. No global output-monitor fallback can reintroduce private call audio.

The encoded-source contract is documented by [LiveKit](https://docs.livekit.io/transport/media/pre-encoded/). Linux hardware encoding still requires a compatible driver and permissions; [Arch libva](https://archlinux.org/packages/extra/x86_64/libva/) lists the vendor backends. No host driver or system-audio configuration was changed.

## Reproduce owned checks

Use `screenshare/scripts/headless-checks.py` for ordinary checks. `screenshare/scripts/desktop-media-fixtures.py video --target-dir <cache> --evidence-dir <reports> --name <receipt> --codec av1` creates a private owned SFU with temporary credentials, sends synthetic pixels through the GPU and verifies a real receiving decoder. Docker/media bindings use loopback signaling and a private IPv4 media interface (`--media-ip` can select it). The script removes only its own fixture container.

In a disposable Linux environment with PulseAudio, libpulse and FFmpeg, use the same script's `pulse` mode to create a private null sink and verify the three tones. It does not move application streams or change a host default sink. Neither mode accesses a host display, microphone, camera or playback endpoint.

External complete receipts, retained failures and measured timings: `I:\OrbitChat-cache\reports\desktop-stream-media\TASK_REPORT.md`. The full workspace unit runs also passed (Windows/Linux), but the rows below describe the more specific relevant checks.

## PR210 Codex follow-up

Applied on top of `997bfff4e7e005b26e09e9860c708d80cc0b5a93`; the existing separate Linux discovery worker is preserved.

- [Initial gain](https://github.com/socir9/OrbitChat/pull/210#discussion_r4294476536): the desktop connection passes the saved volume into microphone startup before the worker or publication exists. The older desktop convenience API still defaults explicitly to100%; Android's existing call remains unchanged.
- [Selection retry](https://github.com/socir9/OrbitChat/pull/210#discussion_r4294476544): stage settings and commit only after selection succeeds. Also compare the requested input with the RTC's selected input/capture health, so an accepted fallback or asynchronous capture failure does not suppress a retry. A successful new PCM read clears stale capture status.
- [Error priority](https://github.com/socir9/OrbitChat/pull/210#discussion_r4294476554): current RTC/transport/share errors take precedence over an older microphone error; microphone failure remains visible when no current RTC error exists.
- [Enumeration failure](https://github.com/socir9/OrbitChat/pull/210#discussion_r4294476563): pause unverified audio immediately and end capture after three consecutive failed discovery polls; discovery-worker disconnect also ends capture. The existing RTC channel-closure path reports the stopped audio/share. There is no global-monitor fallback.

The owned `pulse-failure` fixture waits until capture is running, then terminates only its private PulseAudio process. The failure and normal three-tone isolation tests both passed. Initial-gain, retry, error-priority and synthetic capture-recovery checks passed on Windows and Linux; the synthetic desktop API feature also compiles on Windows. All command receipts above are local/self-reported, not hosted CI.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--lib\", \"gpu_encoder::tests::hardware_frames_reach_a_real_receiver\", \"--\", \"--ignored\", \"--nocapture\"]",
      "environment": "Windows; Radeon RX9060XT / AMF; synthetic320x240 AV1 via real owned SFU and decoder; no host capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\desktop-stream-media\\windows-av1-owned-fixture.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--lib\", \"gpu_encoder::tests::hardware_frames_reach_a_real_receiver\", \"--\", \"--ignored\", \"--nocapture\"]",
      "environment": "Windows; synthetic H264/AMF through the real owned SFU and decoder",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\desktop-stream-media\\windows-gpu-rtc-v3.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--lib\", \"microphone::tests::synthetic_capture_applies_live_gain_and_mute\", \"--\", \"--ignored\", \"--nocapture\"]",
      "environment": "Windows; synthetic48kHz PCM, live gain, mute/unmute; no microphone/playback access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\desktop-stream-media\\windows-microphone-synthetic.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"audio_and_camera_preferences_reach_call_backend\"]",
      "environment": "Windows; final desktop binary compiled; one existing preference/backend contract test",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\desktop-stream-media\\windows-microphone-preferences.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--lib\", \"gpu_encoder::tests::\", \"--\", \"--skip\", \"hardware_\"]",
      "environment": "Windows; bounded AnnexB/IVF and duplicate-AUD regressions",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\desktop-stream-media\\windows-av1-parser-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"check\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\"]",
      "environment": "Linux; isolated pinned Qt6 builder, final AV1 runtime and input selection compiled; subsequent adapter wiring compiled by the preference test",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\desktop-stream-media\\linux-client-check-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--lib\", \"gpu_encoder::tests::\", \"--\", \"--skip\", \"hardware_\"]",
      "environment": "Linux; AV1/AnnexB parser regressions, no GPU access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\desktop-stream-media\\linux-av1-parser.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--lib\", \"screen_audio::policy::tests::\"]",
      "environment": "Linux; process-tree exclusion, deduplication, bounded saturating mixer",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\desktop-stream-media\\linux-audio-policy-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--test\", \"screen_audio_isolation\", \"--\", \"--ignored\", \"--nocapture\"]",
      "environment": "Linux; private null sink, three synthetic tones. Game1000Hz present0.044184; Flint440Hz and Element880Hz each0.000000",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\desktop-stream-media\\linux-pulse-isolation-v2.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--lib\", \"microphone::tests::synthetic_capture_applies_live_gain_and_mute\", \"--\", \"--ignored\", \"--nocapture\"]",
      "environment": "Linux; synthetic48kHz PCM, live gain, mute/unmute; no host microphone/playback access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\desktop-stream-media\\linux-microphone-synthetic.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"audio_and_camera_preferences_reach_call_backend\"]",
      "environment": "Linux; latest desktop main/backend/devices compiled; one existing preference/backend contract test",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\desktop-stream-media\\linux-microphone-preferences.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--lib\", \"review_error_tests\"]",
      "environment": "Windows; two pure RTC error-priority and selected-device state regressions",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\pr210-review-fixes\\windows-review-errors.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--lib\", \"saved_gain_applies_to_the_first_captured_samples\", \"--\", \"--ignored\", \"--nocapture\"]",
      "environment": "Windows; owned synthetic48kHz PCM; first samples at saved0% and35%; no host microphone",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\pr210-review-fixes\\windows-initial-gain.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"failed_microphone_switch_does_not_commit_and_same_preference_retries\"]",
      "environment": "Windows; desktop main/backend compiled; failed switch retains old preference and identical retry applies",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\pr210-review-fixes\\windows-selection-retry.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--lib\", \"synthetic_capture_applies_live_gain_and_mute\", \"--\", \"--ignored\", \"--nocapture\"]",
      "environment": "Windows; owned synthetic PCM; gain/mute/unmute and unavailable-input recovery; first new PCM clears error",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\pr210-review-fixes\\windows-capture-recovery.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"check\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--lib\", \"--features\", \"synthetic-media-tests\"]",
      "environment": "Windows; compile-only synthetic-media feature API compatibility; no capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\pr210-review-fixes\\windows-synthetic-api-check.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--lib\", \"review_error_tests\"]",
      "environment": "Linux; isolated Qt6 builder; two RTC error/selection regressions",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\pr210-review-fixes\\linux-review-errors.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--lib\", \"saved_gain_applies_to_the_first_captured_samples\", \"--\", \"--ignored\", \"--nocapture\"]",
      "environment": "Linux; synthetic48kHz first samples respect saved0% and35%; no host microphone",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\pr210-review-fixes\\linux-initial-gain.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"failed_microphone_switch_does_not_commit_and_same_preference_retries\"]",
      "environment": "Linux; desktop main/backend compiled; failed switch and identical retry regression",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\pr210-review-fixes\\linux-selection-retry.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--test\", \"screen_audio_isolation\", \"persistent_enumeration_failure_closes_the_audio_stream\", \"--\", \"--ignored\", \"--nocapture\"]",
      "environment": "Linux; owned PulseAudio null-sink service intentionally terminated; capture channel closes after bounded retries",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\pr210-review-fixes\\linux-enumeration-failure.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--test\", \"screen_audio_isolation\", \"private_call_tones_are_absent_from_application_capture\", \"--\", \"--ignored\", \"--nocapture\"]",
      "environment": "Linux; owned null sink; game tone present, Flint and Element tones absent; separate discovery thread retained",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\pr210-review-fixes\\linux-isolation-regression.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--lib\", \"synthetic_capture_applies_live_gain_and_mute\", \"--\", \"--ignored\", \"--nocapture\"]",
      "environment": "Linux; updated capture worker; synthetic failed-input recovery clears stale status",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\pr210-review-fixes\\linux-capture-recovery.json"
    }
  ],
  "limitations": [
    "No installed GUI acceptance, physical Yeti recording/listening, or host screen/camera/audio capture. Windows endpoint metadata only confirmed the saved YetiClassic selection and existing320kbps/input100%.",
    "Windows per-process WASAPI exclusion compiled and policy tests passed; real host playback isolation was not recorded. Linux isolation has real private PulseAudio sample evidence.",
    "No Linux physical-GPU, Intel, NVIDIA, HEVC or real compositor performance validation. Only the Windows AMD AV1 and H264 paths have real hardware encode+receiver proof, at320x240. Capture/scaling/preview still use CPU.",
    "No Android build, production deployment, updater publication or hosted CI execution in this source fix. Shared adapter additions are guarded away from Android.",
    "Initial private-SDK API compile failure, incomplete/duplicate-AUD AMF startup, wrong AMF profile alias, missing test trait import, loopback-ICE fixture timeout, and Linux monitor_source_name-only enumeration failure are retained in the external TASK_REPORT and receipts. Corrected tests passed.",
    "windows-microphone-wiring matched zero tests; it proves compilation only, not test coverage. windows-microphone-preferences and linux-microphone-preferences each ran the actual existing preference test.",
    "The exclusion is for desktop Flint/Element applications and identifiable process trees. Element inside an otherwise permitted browser is not distinguishable as a separate desktop application. Unidentified/private playback is omitted, with no full-monitor fallback.",
    "PR210 Codex follow-up uses owned synthetic input/null-sink failures only. No physical microphone, GUI, new GPU/performance run, Android build, release, or production publication; previous unchanged GPU evidence is reused. Full follow-up receipts/timings: I:/OrbitChat-cache/reports/pr210-review-fixes/TASK_REPORT.md."
  ]
}
```
