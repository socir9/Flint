# Flint call audio: live devices and screen audio

The desktop call now keeps working across device changes:

- A requested microphone that disappears falls back to the current system
  default instead of leaving the call without input. The saved preference is
  kept and restored when the device returns.
- "System default" output follows a new default sink (for example headphones
  plugged in during a call), and a failed sink falls back to the default.
- Microphone capture errors and device fallbacks are shown on the call screen.
- The screen-share audio toggle starts or stops the audio publication of the
  running share without restarting video or asking for capture consent again.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --offline --locked -p screenshare --lib",
      "environment": "Windows x86_64 MSVC, Rust 1.98.0, local target directory",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "116 passed, 0 failed, 6 ignored"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --offline --locked -p screenshare --lib",
      "environment": "Arch Linux container, Rust 1.100.1, Clang, pinned Linux WebRTC",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "128 passed, 0 failed, 8 ignored"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "PULSE_SERVER=unix:/tmp/flint-owned-audio-1/native cargo test --offline --locked -p screenshare --lib -- --ignored --test-threads=1 audio_playback::tests::switch microphone::tests::",
      "environment": "Arch Linux container with a private PulseAudio server: null sinks flint_a/flint_b and 440/880 Hz sine sources; no host audio devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "4 passed: live output switch, default source tracking, initial gain, live gain/mute"
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "integration",
      "command": "Toggle Capture audio during a live screen share with a remote participant",
      "environment": "Requires a running LiveKit room and physical desktop capture",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none - not run",
      "reason": "No live SFU or host capture in the headless verification environment"
    }
  ],
  "limitations": [
    "Physical headsets, hotplug and Bluetooth profile changes were not used; the Pulse tests use owned virtual devices.",
    "The screen-audio toggle is compile-checked and unit-tested, but its live publication was not exercised against a running share.",
    "GitHub CI was not run for this change."
  ]
}
```
