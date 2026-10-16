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
    }
  ],
  "limitations": [
    "No installed GUI acceptance, physical Yeti recording/listening, or host screen/camera/audio capture. Windows endpoint metadata only confirmed the saved YetiClassic selection and existing320kbps/input100%.",
    "Windows per-process WASAPI exclusion compiled and policy tests passed; real host playback isolation was not recorded. Linux isolation has real private PulseAudio sample evidence.",
    "No Linux physical-GPU, Intel, NVIDIA, HEVC or real compositor performance validation. Only the Windows AMD AV1 and H264 paths have real hardware encode+receiver proof, at320x240. Capture/scaling/preview still use CPU.",
    "No Android build, production deployment, updater publication or hosted CI execution in this source fix. Shared adapter additions are guarded away from Android.",
    "Initial private-SDK API compile failure, incomplete/duplicate-AUD AMF startup, wrong AMF profile alias, missing test trait import, loopback-ICE fixture timeout, and Linux monitor_source_name-only enumeration failure are retained in the external TASK_REPORT and receipts. Corrected tests passed.",
    "windows-microphone-wiring matched zero tests; it proves compilation only, not test coverage. windows-microphone-preferences and linux-microphone-preferences each ran the actual existing preference test.",
    "The exclusion is for desktop Flint/Element applications and identifiable process trees. Element inside an otherwise permitted browser is not distinguishable as a separate desktop application. Unidentified/private playback is omitted, with no full-monitor fallback."
  ]
}
```
