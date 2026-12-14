# Android video color, FPS and crash repair

The production receiver exhausted its 256 MiB Java heap: JNI local references to per-frame byte arrays survived on the permanently attached Rust UI thread. Local JNI frames now release those references after conversion to Rust-owned bytes. Desktop libyuv RGBA selected packed-word order rather than RGBA memory order; ABGR conversion restores correct RGB and opaque alpha.

Android now provides explicit hardware-first WebRTC encoder/decoder factories with SDK software fallback and shared EGL. GPU workers process the latest frame, release superseded frames and remove Kotlin per-pixel conversion from the incoming WebRTC thread. Remote UI polling is 16 ms instead of the old 100 ms limit. This does not transcode uploaded media or change capture resolution/bitrate preferences.

## Test Evidence

- PASS Windows native `cargo test --offline --locked --manifest-path screenshare/Cargo.toml --lib video_pixels_are_rgba --features synthetic-media-tests --timings`: RGB and neutral gray, opaque alpha. Process receipt: `android-video-repair-evidence/rgba-regression.json`.
- PASS Android ARM64 native build via `pwsh -NoProfile -File screenshare/android/scripts/build-native.ps1 -Sdk I:/ACLib/.tools/sdk -TargetDirectory I:/orbi chat/.codex/updater-server-task/target-android`; JVM/APK `gradle assembleRelease assembleReleaseAndroidTest --offline --no-daemon` with private disposable-room test assets. Receipts included.
- PASS physical Samsung SM-S938B / Android 17, Windows headless synthetic source -> actual Android production decoder: `adb shell am instrument -w -e class dev.flint.DeviceChecks#testDesktopVideoColorsAndJniMemory dev.flint.test/android.test.InstrumentationTestRunner`; `run-inbound.py` also requires Windows peer exit 0. H264 1280x720, actual hardware decoder c2.qti.avc.decoder, 59 FPS, 787 decoded / 8 dropped / 796 received, zero packet loss. 758 JNI reads, heap change -4542464 bytes after GC. RGB and neutral gray assertions passed.
- PASS physical Android whole-screen capture -> Windows native receiver: `adb shell am instrument -w -e class dev.flint.DeviceChecks#testScopedPortraitScreenShare dev.flint.test/android.test.InstrumentationTestRunner`; `run-outbound.py` requires both process exits 0 and JUnit OK. 610 received frames at 1440x3120; RGB/gray checks passed; 317 clock samples, p50 86 ms, p95 113 ms, maximum gap 100 ms even with 1500 ms stats delay. Approximate source-clock alignment, not end-to-end display latency. See structured result and clock uncertainty receipt.
- Intermediate FAILs retained privately: fixture import/float syntax; cold-start SDK initialization; unsupported native-wrapper implementation-name logging; zero-sized FBO due Kotlin receiver shadowing. All corrected before the successful physical tests. No raw account/room credentials, device private screens or unsanitized logs are committed.
- NOT RUN: GitHub CI (user instruction), Windows/Linux visible GUI, real microphone/audio, broad test suite, all networks/phone models. No claim of universal 60 FPS or lossless network video. Android GPU presentation is bounded to 960x540; hardware decoder receives source resolution.

Release and public-feed readback recorded separately after publication. No backend/database changes.

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--lib\", \"video_pixels_are_rgba\", \"--features\", \"synthetic-media-tests\", \"--timings\"]",
      "environment": "Local Windows; Android NDK/Gradle where applicable",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "android-video-repair-evidence/rgba-regression.json"
    },
    {
      "platform": "Android",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\", \"-NoProfile\", \"-File\", \"screenshare/android/scripts/build-native.ps1\", \"-Sdk\", \"I:/ACLib/.tools/sdk\", \"-TargetDirectory\", \"I:/orbi chat/.codex/updater-server-task/target-android\"]",
      "environment": "Local Windows; Android NDK/Gradle where applicable",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "android-video-repair-evidence/android-native.json"
    },
    {
      "platform": "Android",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:/Users/scr/.gradle/wrapper/dists/gradle-8.11.1-bin/bpt9gzteqjrbo1mjrsomdt32c/gradle-8.11.1/bin/gradle.bat\", \"-p\", \"screenshare/android/platform\", \"assembleRelease\", \"assembleReleaseAndroidTest\", \"-PflintTestAssets=I:/orbi chat/.codex/android-video-20261014/android-test-assets\", \"--offline\", \"--no-daemon\"]",
      "environment": "Local Windows; Android NDK/Gradle where applicable",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "android-video-repair-evidence/gpu-device-apks.json"
    },
    {
      "platform": "Android",
      "kind": "automated",
      "area": "integration",
      "command": "adb shell am instrument -w -e class dev.flint.DeviceChecks#testDesktopVideoColorsAndJniMemory dev.flint.test/android.test.InstrumentationTestRunner",
      "environment": "Physical Samsung SM-S938B Android 17 plus Windows native headless peer, scoped disposable LiveKit room",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "android-video-repair-evidence/physical-inbound-result.json"
    },
    {
      "platform": "Android",
      "kind": "automated",
      "area": "integration",
      "command": "adb shell am instrument -w -e class dev.flint.DeviceChecks#testScopedPortraitScreenShare dev.flint.test/android.test.InstrumentationTestRunner",
      "environment": "Physical Samsung SM-S938B Android 17 plus Windows native headless peer, scoped disposable LiveKit room",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "android-video-repair-evidence/physical-screen-result.json"
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "visual",
      "command": "NOT RUN: graphical stream receiver",
      "environment": "Linux graphical session unavailable",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Bounded physical phone and Windows peer checks; Linux release build recorded separately"
    }
  ],
  "limitations": [
    "No GitHub CI per user request",
    "No microphone or camera; synthetic pixels and physical phone screen only",
    "Experimental failed attempts retained privately and summarized above",
    "Clock synchronization uncertainty approximately +/-33 ms; excludes GUI display latency"
  ]
}
```
