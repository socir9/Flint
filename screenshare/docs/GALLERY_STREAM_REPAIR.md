# Gallery screen audio and preview repair

On the phone, actual Samsung Gallery playback capture worked when its preview speaker was enabled. The more complete test exposed Windows device playout silence despite decoded nonzero PCM: platform output was acquired after subscriber startup in receive-only sessions. Acquire PlatformAudio before Room::connect for production receive-only sessions; do not publish a microphone in those sessions. The physical output probe then received 670154 nonzero samples, peak 13948, while the peer decoded 708 nonzero frames. Early output initialization is part of the PC update, not an Android-only claim.

Android preview pacing had a concrete idle-queue bug: a new frame was posted immediately whenever the previous frame finished, ignoring the 100ms preview interval. Persist the next due time across idle gaps. GPU regression: 13 preview frames in ~1.3s; actual Gallery transition: 11 frames/1.2s foreground and zero new previews while background. Gate incoming presentation/local preview in the background; capture/encoder transport continues. Screen sharing chooses only hardware-supported encoders (avoids software AV1 despite advertised codec), retaining confirmed common H264 fallback and user capture resolution/FPS. OS full-display consent defaults to the control's advertised whole-screen scope rather than Flint-only app selection.

Add bounded numeric Android screen-audio diagnostics (capture frame/nonzero count, peak, silent/capturing state; no raw PCM/tokens). Final phone: 2093 capture frames, 1781 nonzero, peak 12292; c2.qti.avc.encoder hardware H264, original 1440x3120 input. No claim of 60 encoded FPS: sample stats while Gallery was initially muted/static were 13 FPS. Full source-resolution screen capture remains resource-intensive; no encoder-resolution reduction was made.

Physical test uses an enabled SDK microphone route with ADM microphone PCM zeroed before enabling, so no room receives actual speech. No manual human listening claim. Intermediate failed checks retained: unsupported Gallery ACTION_VIEW intent caused test process crash; REVIEW opened album list without playback; muted Gallery preview; unaccepted projection consent; first isolated Windows output probe was silent. Android system_server watchdog reset interrupted an additional test, then retry passed. These are not hidden as successes.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Android",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\", \"-NoProfile\", \"-File\", \"screenshare/android/scripts/build-native.ps1\", \"-Sdk\", \"I:/ACLib/.tools/sdk\", \"-TargetDirectory\", \"I:/orbi chat/.codex/updater-server-task/target-android\"]",
      "environment": "Local Windows / Android SDK and connected Samsung SM-S938B Android 17",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "gallery-stream-evidence/android-final-native.json"
    },
    {
      "platform": "Android",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:/Users/scr/.gradle/wrapper/dists/gradle-8.11.1-bin/bpt9gzteqjrbo1mjrsomdt32c/gradle-8.11.1/bin/gradle.bat\", \"-p\", \"screenshare/android/platform\", \"assembleRelease\", \"assembleReleaseAndroidTest\", \"-PflintTestAssets=I:/orbi chat/.codex/android-gallery-audio-20261014/android-test-assets\", \"--offline\", \"--no-daemon\"]",
      "environment": "Local Windows / Android SDK and connected Samsung SM-S938B Android 17",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "gallery-stream-evidence/android-candidate-apks.json"
    },
    {
      "platform": "Android",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:/Users/scr/.gradle/wrapper/dists/gradle-8.11.1-bin/bpt9gzteqjrbo1mjrsomdt32c/gradle-8.11.1/bin/gradle.bat\", \"-p\", \"screenshare/android/platform\", \"assembleReleaseAndroidTest\", \"-PflintTestAssets=I:/orbi chat/.codex/android-gallery-audio-20261014/android-test-assets\", \"--offline\", \"--no-daemon\"]",
      "environment": "Local Windows / Android SDK and connected Samsung SM-S938B Android 17",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "gallery-stream-evidence/gallery-unmute-final-test-apk.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"build\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--features\", \"synthetic-media-tests\", \"--example\", \"device-audio-peer\", \"--timings\"]",
      "environment": "Local Windows / Android SDK and connected Samsung SM-S938B Android 17",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "gallery-stream-evidence/device-production-playout-build.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"build\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--features\", \"synthetic-media-tests\", \"--example\", \"device-audio-peer\", \"--timings\"]",
      "environment": "Local Windows / Android SDK and connected Samsung SM-S938B Android 17",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "gallery-stream-evidence/early-playout-build.json"
    },
    {
      "platform": "Android",
      "kind": "automated",
      "area": "integration",
      "command": "adb shell am instrument -w -e class dev.flint.DeviceChecks#testGalleryPlaybackWhileFlintBackground dev.flint.test/android.test.InstrumentationTestRunner; run-pair.py phone-to-pc with SCREENSHARE_TEST_REAL_PLAYOUT=1 and concurrent capture-only Windows WASAPI probe",
      "environment": "Physical Samsung Gallery, generated 720p MP4 with AAC tone; real Windows output/capture, no transmitted microphone PCM",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "gallery-stream-evidence/phone-to-pc-result.json"
    },
    {
      "platform": "Android",
      "kind": "automated",
      "area": "client",
      "command": "adb shell am instrument -w -e class dev.flint.DeviceChecks#testPreviewCadenceAcrossIdleFrames dev.flint.test/android.test.InstrumentationTestRunner",
      "environment": "Physical Samsung GPU worker",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "gallery-stream-evidence/preview-cadence-result.json"
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "integration",
      "command": "NOT RUN: physical Linux stream playback",
      "environment": "Headless release container",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Linux compilation/package check recorded in release evidence; no desktop sound session"
    }
  ],
  "limitations": [
    "No GitHub CI per user request",
    "No actual speech or human listening test",
    "Generated movie and actual Gallery/Windows output do not prove all user files or protected applications",
    "User-specific audio issue was not reproduced with the exact private file",
    "Failed attempts retained and summarized above; release/public-readback separate"
  ]
}
```
