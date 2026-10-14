# Screen sharing application audio repair

CaptureSettings.capture_audio was displayed but discarded by backend VideoSettings. Desktop never published system playback; Android only started video; Android receive-volume changes were also compiled out. The setting and audio bitrate now reach RTC, and receiver gains apply on Android, including initial call setup.

Windows uses WASAPI process loopback excluding Flint's process tree (prevents received call audio from feeding back), 48 kHz stereo PCM -> a separate ScreenshareAudio publication. Requires Windows build 20348+. Linux uses the default PulseAudio/PipeWire sink monitor; physical Linux audio and echo isolation are NOT VERIFIED. Capture stops with the existing video-generation cancellation and unpublishes its audio track. Bounded queues discard old chunks. No backend, grants or migration changes.

Android uses the SDK ScreenAudioCapturer with the existing MediaProjection and an explicit microphone-type foreground service. The SDK has one ADM input mix: during sharing a single SCREEN_SHARE_AUDIO publication carries playback plus the microphone only when enabled; stopping restores the microphone publication. The physical microphone gate remains disabled when muted. Android's combined mix means the receiver's screen-volume slider also controls the included voice during an Android stream; independent per-source receive gains for that mix are not claimed. Audio capture requires Android 10+ and applications allowing playback capture.

Physical PASS: Android application tone -> Windows, 210 decoded frames / 204 nonzero / 894 positive crossings, microphone muted, capture released on stop. Windows actual WASAPI loopback of a separate ffplay tone -> Android, 210 decoded / 206 nonzero; stream gain 0/1 applied while microphone stayed muted. No raw PCM is retained. Initial low-amplitude tone and initial COM build failure retained below. Production room identities/tokens remain private.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"check\", \"--offline\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--lib\", \"--bin\", \"screenshare\", \"--timings\"]",
      "environment": "Local Windows; Android SDK/NDK for phone builds",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "stream-audio-evidence/desktop-audio-check.json",
      "reason": "Initial Windows COM callback macro lacked its direct windows-core dependency; fixed and next check passed."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"check\", \"--offline\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--lib\", \"--bin\", \"screenshare\", \"--timings\"]",
      "environment": "Local Windows; Android SDK/NDK for phone builds",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "stream-audio-evidence/desktop-audio-check-fixed.json"
    },
    {
      "platform": "Android",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:/Users/scr/.gradle/wrapper/dists/gradle-8.11.1-bin/bpt9gzteqjrbo1mjrsomdt32c/gradle-8.11.1/bin/gradle.bat\", \"-p\", \"screenshare/android/platform\", \"compileReleaseKotlin\", \"--offline\", \"--no-daemon\"]",
      "environment": "Local Windows; Android SDK/NDK for phone builds",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "stream-audio-evidence/android-jvm-check.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"build\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--features\", \"synthetic-media-tests\", \"--example\", \"device-audio-peer\", \"--timings\"]",
      "environment": "Local Windows; Android SDK/NDK for phone builds",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "stream-audio-evidence/audio-peer-build.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--lib\", \"issue167_screen_audio_mute_is_independent\", \"--features\", \"synthetic-media-tests\", \"--timings\"]",
      "environment": "Local Windows; Android SDK/NDK for phone builds",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "stream-audio-evidence/screen-audio-volume-regression.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"build\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--features\", \"synthetic-media-tests\", \"--example\", \"device-audio-peer\", \"--timings\"]",
      "environment": "Local Windows; Android SDK/NDK for phone builds",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "stream-audio-evidence/loopback-probe-build.json"
    },
    {
      "platform": "Android",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\", \"-NoProfile\", \"-File\", \"screenshare/android/scripts/build-native.ps1\", \"-Sdk\", \"I:/ACLib/.tools/sdk\", \"-TargetDirectory\", \"I:/orbi chat/.codex/updater-server-task/target-android\"]",
      "environment": "Local Windows; Android SDK/NDK for phone builds",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "stream-audio-evidence/android-native.json"
    },
    {
      "platform": "Android",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:/Users/scr/.gradle/wrapper/dists/gradle-8.11.1-bin/bpt9gzteqjrbo1mjrsomdt32c/gradle-8.11.1/bin/gradle.bat\", \"-p\", \"screenshare/android/platform\", \"assembleRelease\", \"assembleReleaseAndroidTest\", \"-PflintTestAssets=I:/orbi chat/.codex/stream-audio-20261014/android-test-assets\", \"--offline\", \"--no-daemon\"]",
      "environment": "Local Windows; Android SDK/NDK for phone builds",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "stream-audio-evidence/audio-device-apks.json"
    },
    {
      "platform": "Android",
      "kind": "automated",
      "area": "integration",
      "command": "adb shell am instrument -w -e class dev.flint.DeviceChecks#testPhoneApplicationAudioWithMutedMicrophone dev.flint.test/android.test.InstrumentationTestRunner; paired device-audio-peer via run-pair.py phone-to-pc",
      "environment": "Physical Samsung SM-S938B Android 17 and local Windows WASAPI/LiveKit, disposable room; generated tones, no microphone",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "stream-audio-evidence/phone-to-pc-result.json"
    },
    {
      "platform": "Android",
      "kind": "automated",
      "area": "integration",
      "command": "adb shell am instrument -w -e class dev.flint.DeviceChecks#testWindowsPlaybackAudioReachesPhone dev.flint.test/android.test.InstrumentationTestRunner; paired device-audio-peer via run-pair.py pc-to-phone",
      "environment": "Physical Samsung SM-S938B Android 17 and local Windows WASAPI/LiveKit, disposable room; generated tones, no microphone",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "stream-audio-evidence/pc-to-phone-result.json"
    },
    {
      "platform": "Android",
      "kind": "automated",
      "area": "integration",
      "command": "run-pair.py pc-to-phone, first tone at ffplay volume 30",
      "environment": "Same physical pair",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "stream-audio-evidence/pc-to-phone-low-tone-result.json",
      "reason": "Only 5 decoded frames exceeded the conservative peak threshold; isolated Windows capture passed (peak 790 at player volume 100), then the stronger generated tone passed the unchanged receiver threshold."
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "integration",
      "command": "NOT RUN: actual PulseAudio/PipeWire desktop playback capture",
      "environment": "Headless release container has no desktop sound service",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Physical validation bounded to requested Android/Windows directions; Linux compilation recorded in release evidence."
    }
  ],
  "limitations": [
    "GitHub CI NOT RUN per user instruction",
    "No physical Linux audio/Windows GUI validation",
    "Generated physical playback/capture and decoded PCM, no human listening or real microphone test",
    "Release checks and public feed readback recorded separately"
  ]
}
```
