## Summary

Flint desktop 0.2.47 packages the Linux voice-call changes merged in #268 at afc37caa. The prior release and that merge both used 0.2.46, so a newer version is required for discovery.

```text
afc37caa -> desktop version metadata 0.2.47 -> Windows and Arch updater packages
```

## Evidence

Local checks on the versioned candidate passed 23 tests per platform. The isolated PulseAudio suite switched live playback devices and followed the default microphone. The first run failed the initial gain comparison. Three isolated reruns and the complete four-test rerun passed unchanged.

## Merge Danger

Desktop release metadata only. Retain the verified 0.2.46 manifest and both packages for rollback.

## Contract/coordination updates

No additional application code, backend contract, Android or signing changes.

## Acceptance criteria and remaining limitations

The signed release will be checked with both 0.2.46 and 0.2.47 helpers. End-user VC playback on physical hardware still requires field confirmation.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "area": "client",
      "kind": "automated",
      "source": "self-reported",
      "command": "cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --lib --bin screenshare -- audio_devices:: audio_playback:: screen_audio:: rtc::review_error_tests rtc::issue167_audio_tests rtc::audio_metrics::tests updates::tests devices::tests",
      "environment": "MSVC headless",
      "artifact": "audio-windows.log",
      "result": "PASS"
    },
    {
      "platform": "Linux",
      "area": "client",
      "kind": "automated",
      "source": "self-reported",
      "command": "cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --lib --bin screenshare -- audio_devices:: audio_playback:: screen_audio:: rtc::review_error_tests rtc::issue167_audio_tests rtc::audio_metrics::tests updates::tests devices::tests",
      "environment": "Arch Linux isolated container",
      "artifact": "audio-linux.log",
      "result": "PASS"
    },
    {
      "platform": "Linux",
      "area": "integration",
      "kind": "automated",
      "source": "self-reported",
      "command": "PULSE_SERVER=unix:/tmp/flint-owned-audio-1/native screenshare-0b4738c0361c2dfc --ignored --test-threads=1 audio_playback::tests::switch microphone::tests::",
      "environment": "Isolated Arch Linux container with synthetic audio",
      "artifact": "pulse047.log",
      "result": "FAIL",
      "reason": "Initial 35% microphone peak exceeded the comparison tolerance. Other three tests passed."
    },
    {
      "platform": "Linux",
      "area": "integration",
      "kind": "automated",
      "source": "self-reported",
      "command": "Run screenshare-0b4738c0361c2dfc --ignored --exact microphone::tests::saved_gain_applies_to_the_first_captured_samples three times",
      "environment": "Isolated Arch Linux container with synthetic audio",
      "artifact": "gain-isolated.log",
      "result": "PASS"
    },
    {
      "platform": "Linux",
      "area": "integration",
      "kind": "automated",
      "source": "self-reported",
      "command": "PULSE_SERVER=unix:/tmp/flint-owned-audio-1/native screenshare-0b4738c0361c2dfc --ignored --test-threads=1 audio_playback::tests::switch microphone::tests::",
      "environment": "Isolated Arch Linux container with synthetic audio",
      "artifact": "pulse047-repeat.log",
      "result": "PASS"
    }
  ],
  "limitations": [
    "The synthetic initial gain check was intermittent. No tolerance or audio code changed between trials.",
    "No physical headset, real user call or live screen-sharing audio publication was exercised. The private PulseAudio test uses two null sinks and two generated sine sources.",
    "The regular suites skip tests requiring devices or explicit setup. The FFplay dummy playback test was not run. Hosted CI and signed deployment are separate."
  ]
}
```
