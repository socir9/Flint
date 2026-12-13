## Flint desktop call audio

Based on integration 49ccb0d, version 0.2.39. Linux microphone discovery and capture now share Pulse source IDs. The selected call output persists and can change mid-call.

The focused suite passed 14 tests. The five tests requiring a private server or dummy playback passed separately using the library test executable ($LIB_TEST) from the first command. All three commands exited 0.

The loopback harness ran the call_output test binary with --ignored --nocapture against a disposable LiveKit room on 127.0.0.1 in a private network namespace. The private Pulse server provided sine sources flint_sine_a and flint_sine_b at 440 and 880 Hz and null sinks flint_a and flint_b. The 440 Hz amplitude measured 7944.8 before switching and 7947.6 on the new sink. The old sink measured 0.0.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "unshare -Urn python3 /tmp/flint-audio-push/rtc.py",
      "environment": "Arch Linux x86_64, Rust test profile, headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "/tmp/flint-audio-push/call-loop.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --offline --manifest-path screenshare/Cargo.toml -p screenshare --lib --bin screenshare --test settings_scroll --test call_output -- audio_devices:: microphone:: audio_playback:: devices::tests:: audio::tests:: settings_wheel_speed call_output_test_button",
      "environment": "Arch Linux x86_64, Rust test profile, headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "/tmp/flint-audio-push/desktop.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "\"$LIB_TEST\" --ignored --test-threads=1 audio_playback::tests:: microphone::tests::",
      "environment": "Arch Linux x86_64, Rust test profile, headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "/tmp/flint-audio-push/virtual-audio.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --manifest-path screenshare/Cargo.toml -p screenshare --lib audio_playback::",
      "environment": "Windows desktop",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Only the Linux desktop environment was available."
    }
  ],
  "limitations": [
    "CI not run before push. Physical headphones and microphones were not used."
  ]
}
```
