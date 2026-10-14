# Android screen sharing and fullscreen video — 2026-10-14

Windows rejected decoded portrait screens over 2160 pixels high. Receive validation now accepts either orientation within the same landscape-4K pixel/allocation budget (including 1440x3120 and 2160x3840). First accepted/rejected video dimensions are logged without frame contents. Android never attached its local preview to the published LiveKit track; now the same track supplies a bounded local thumbnail, with aspect and rotation preserved. Consent/publication work is cancelled when superseded or stopped. No second MediaProjection session or extra consent is created.

Fullscreen message video previously retained its native-pixel size cap. It now fits the available viewport while preserving proportions and smooth sampling; explicit 1:1 remains optional. No original-file/codec compression change.

Physical Android -> Windows acceptance passed with whole-screen consent: 182 frames at 1440x3120 and 117 color buckets; Android JUnit passed its non-flat local preview check. Phone screenshots were actually inspected and remain in the private task directory. The first static-fixture failure is retained. Headless zoom/fullscreen and bounded-frame regressions passed. No desktop GUI or microphone test is claimed.

SDK API reference: https://github.com/livekit/client-sdk-android/blob/v2.29.0/livekit-android-sdk/src/main/java/io/livekit/android/room/participant/LocalParticipant.kt

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Android",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:/Users/scr/.gradle/wrapper/dists/gradle-8.11.1-bin/bpt9gzteqjrbo1mjrsomdt32c/gradle-8.11.1/bin/gradle.bat\", \"-p\", \"screenshare/android/platform\", \"assembleRelease\", \"assembleReleaseAndroidTest\", \"-PflintTestAssets=I:/orbi chat/.codex/screen-fullscreen-20261014/android-test-assets\", \"--offline\", \"--no-daemon\"]",
      "environment": "Local Windows host; Android build for Samsung SM-S938B",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screen-fullscreen-evidence/android-device-apks.json"
    },
    {
      "platform": "Android",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:/Users/scr/.gradle/wrapper/dists/gradle-8.11.1-bin/bpt9gzteqjrbo1mjrsomdt32c/gradle-8.11.1/bin/gradle.bat\", \"-p\", \"screenshare/android/platform\", \"compileReleaseKotlin\", \"compileReleaseJavaWithJavac\", \"--offline\", \"--no-daemon\"]",
      "environment": "Local Windows host; Android build for Samsung SM-S938B",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screen-fullscreen-evidence/android-jvm.json"
    },
    {
      "platform": "Android",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\", \"-NoProfile\", \"-File\", \"screenshare/android/scripts/build-native.ps1\", \"-Sdk\", \"I:/ACLib/.tools/sdk\", \"-TargetDirectory\", \"I:/orbi chat/.codex/updater-server-task/target-android\"]",
      "environment": "Local Windows host; Android build for Samsung SM-S938B",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screen-fullscreen-evidence/android-native.json"
    },
    {
      "platform": "Android",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:/Users/scr/.gradle/wrapper/dists/gradle-8.11.1-bin/bpt9gzteqjrbo1mjrsomdt32c/gradle-8.11.1/bin/gradle.bat\", \"-p\", \"screenshare/android/platform\", \"assembleReleaseAndroidTest\", \"-PflintTestAssets=I:/orbi chat/.codex/screen-fullscreen-20261014/android-test-assets\", \"--offline\", \"--no-daemon\"]",
      "environment": "Local Windows host; Android build for Samsung SM-S938B",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screen-fullscreen-evidence/animated-device-fixture.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"build\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--example\", \"device-screen-peer\", \"--features\", \"synthetic-media-tests\", \"--timings\"]",
      "environment": "Local Windows host; Android build for Samsung SM-S938B",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screen-fullscreen-evidence/animated-peer-build.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"run\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--example\", \"image-zoom-check\"]",
      "environment": "Local Windows host; Android build for Samsung SM-S938B",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screen-fullscreen-evidence/fullscreen-fit.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--lib\", \"portrait_screen_share\", \"--features\", \"synthetic-media-tests\", \"--timings\"]",
      "environment": "Local Windows host; Android build for Samsung SM-S938B",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screen-fullscreen-evidence/portrait-frame.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"build\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--example\", \"device-screen-peer\", \"--features\", \"synthetic-media-tests\", \"--timings\"]",
      "environment": "Local Windows host; Android build for Samsung SM-S938B",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screen-fullscreen-evidence/screen-peer-build.json"
    },
    {
      "platform": "Android / Windows",
      "kind": "manual",
      "area": "integration",
      "command": "C:/Python312/python.exe I:/orbi chat/.codex/screen-fullscreen-20261014/run-screen-pair.py; in Android consent choose whole screen and Share screen",
      "environment": "Physical Samsung, source screen 1440x3120 -> production Windows LiveKit receiver in a headless fixture; disposable screen-only room, no microphone",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screen-fullscreen-evidence/physical-screen-result.json",
      "reason": "JUnit OK (1 test); receiver exit 0; 182 decoded portrait frames, 117 color buckets. Android local preview >=8 real track frames and non-flat pixels."
    },
    {
      "platform": "Android / Windows",
      "kind": "manual",
      "area": "integration",
      "command": "First run of the same pair, with static NativeActivity fixture",
      "environment": "Same physical device and receiver",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screen-fullscreen-evidence/first-physical-screen-result.json",
      "reason": "Static surface emitted too few frames; receiver assertion ran before adaptation settled. Replaced test fixture with an animated dialog and allowed five seconds for encoder adaptation; product fixes unchanged."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "NOT RUN: Linux GUI",
      "environment": "Linux",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "No Linux GUI available; release build checked separately."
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
    "Physical call uses an owned screen-only room and production capture/decoder code. It does not exercise real-contact call UI or Windows GUI.",
    "Release publication and Linux compilation are reported separately."
  ]
}
```
