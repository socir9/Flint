# Screen receive latency — 2026-10-14

The monitor placeholder was painted over every live frame. Both interfaces hide it once an image is present. Padded sides of a portrait source remain proportional.

Desktop statistics previously awaited a request (timeout 2s) on the decoded-frame loop. A separately cancelled per-track worker now collects them; the frame queue stays explicitly bounded to one latest frame. Desktop presentation consumes each new frame once at 16ms polling, avoiding repeated 18MB clones/reuploads every 50ms. Android scales only its UI thumbnail on the texture before toI420/GPU readback; original encoder input/resolution is unchanged.

Physical phone -> Windows: PASS, 522 frames at 1440x3120. At requested 60fps/40Mbps, a source clock painted in the real capture produced 320 samples: median 98ms, p95 107ms, maximum observed new-frame gap 51ms. Receiver statistics were deliberately delayed 1500ms to verify they cannot stall frames. Headless rendered pixels confirmed the monitor icon no longer overlays a live stream.

These timings end at decoded-frame availability, excluding Windows GUI presentation/monitor refresh. Three ADB clock samples used the minimum-RTT sample (67.8ms); clock alignment uncertainty is approximately +/-34ms. No comparable baseline timing was measured, so no numeric speedup ratio is claimed. Backend/database and codec/bitrate preferences unchanged. Release and public readback recorded separately.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"check\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"--timings\"]",
      "environment": "Local Windows; Android SDK/physical Samsung",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screen-latency-evidence/receiver-build.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"run\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--example\", \"image-zoom-check\"]",
      "environment": "Local Windows; Android SDK/physical Samsung",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screen-latency-evidence/stream-overlay.json"
    },
    {
      "platform": "Android",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:/Users/scr/.gradle/wrapper/dists/gradle-8.11.1-bin/bpt9gzteqjrbo1mjrsomdt32c/gradle-8.11.1/bin/gradle.bat\", \"-p\", \"screenshare/android/platform\", \"assembleReleaseAndroidTest\", \"-PflintTestAssets=I:/orbi chat/.codex/screen-latency-20261014/android-test-assets\", \"--offline\", \"--no-daemon\"]",
      "environment": "Local Windows; Android SDK/physical Samsung",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screen-latency-evidence/timed-device-tests.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"build\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--example\", \"device-screen-peer\", \"--features\", \"synthetic-media-tests\", \"--timings\"]",
      "environment": "Local Windows; Android SDK/physical Samsung",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screen-latency-evidence/timed-peer-build.json"
    },
    {
      "platform": "Android / Windows",
      "kind": "manual",
      "area": "integration",
      "command": "C:/Python312/python.exe I:/orbi chat/.codex/screen-latency-20261014/run-screen-pair.py; physical whole-screen consent on Samsung",
      "environment": "Physical 1440x3120 phone -> Windows production decoder; owned screen-only SFU room; 60fps/40Mbps requested; 1500ms stats delay injected in feature-gated fixture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screen-latency-evidence/physical-screen-result.json",
      "reason": "JUnit OK (1 test), both processes exit 0; 522 decoded frames, 320 valid source-clock samples, p50 98ms, p95 107ms, max observed frame gap 51ms."
    },
    {
      "platform": "GitHub",
      "kind": "automated",
      "area": "infrastructure",
      "command": "NOT RUN: GitHub CI",
      "environment": "GitHub",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "User instruction"
    }
  ],
  "limitations": [
    "No Windows/Linux GUI latency measurement. No microphone/camera access.",
    "Latency assertion covers the controlled SFU path and decoded frames; it is not a guarantee for all networks or display hardware.",
    "Physical production-signed Android APK preserved account data; only owned test package was removed."
  ]
}
```
