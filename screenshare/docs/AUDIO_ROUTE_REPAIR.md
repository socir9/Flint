# Windows playback route and Android stream warmup

The user's actual call provided a concrete source-to-output diagnosis: Windows decoded nonzero phone microphone and stream PCM with receive gates enabled. The active Flint CoreAudio session was on Line 2 (Virtual Audio Cable), the communications default; normal media output was PRO X 2 LIGHTSPEED. Both gains were 1.0 and sessions were unmuted. Prior process-wide loopback tests also included virtual endpoints, so they could pass without proving sound at the intended output.

Select the existing normal system playback endpoint before room connection on Windows and reapply it through the SDK active-device switch after audio subscription. The SDK overwrote the early preference during subscriber initialization; the first endpoint-only test failed and the active switch passed. Do not change Windows global defaults. Other platforms retain existing routing. Log route selection without device/user identifiers. The regression probe now captures only the default multimedia endpoint; virtual cable output does not count as physical/default output evidence.

Android screen capture starts at min(target FPS,15) for 2 seconds, then restores the selected target FPS and capture options (including orientation changes), with generation cancellation. Original dimensions/bitrate preferences are retained. This reduces startup workload; zero latency or universal target FPS is not claimed. A physical Gallery capture test checks restoration of 60 FPS target alongside actual nonzero captured audio and background-preview gates.

## Test Evidence

Physical PASS: 700 nonzero decoded screen-audio frames; default multimedia endpoint probe 618412 nonzero samples, peak 3893. Phone captured 1780 nonzero frames, warmup completed and target restored to 60, background preview count remained zero. Original dimensions retained at 1440x3120; instantaneous sample encoding 13 FPS does not establish sustained 60 FPS or a measured startup latency improvement.

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"build\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--example\", \"audio-route-snapshot\", \"--timings\"]",
      "environment": "Local Windows / Android SDK/NDK",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "audio-route-evidence/route-snapshot-build.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"build\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--example\", \"audio-route-snapshot\", \"--timings\"]",
      "environment": "Local Windows / Android SDK/NDK",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "audio-route-evidence/route-session-build.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"build\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--features\", \"synthetic-media-tests\", \"--example\", \"device-audio-peer\", \"--example\", \"audio-route-snapshot\", \"--timings\"]",
      "environment": "Local Windows / Android SDK/NDK",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "audio-route-evidence/output-routing-build.json",
      "reason": "Fixture inner doc comment appeared after cfg item; corrected without changing runtime behavior."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"build\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--features\", \"synthetic-media-tests\", \"--example\", \"device-audio-peer\", \"--example\", \"audio-route-snapshot\", \"--example\", \"physical-playout-probe\", \"--timings\"]",
      "environment": "Local Windows / Android SDK/NDK",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "audio-route-evidence/output-routing-build-fixed.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"build\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--features\", \"synthetic-media-tests\", \"--example\", \"device-audio-peer\", \"--example\", \"audio-route-snapshot\", \"--example\", \"physical-playout-probe\", \"--timings\"]",
      "environment": "Local Windows / Android SDK/NDK",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "audio-route-evidence/active-output-routing-build.json"
    },
    {
      "platform": "Android",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:/Users/scr/.gradle/wrapper/dists/gradle-8.11.1-bin/bpt9gzteqjrbo1mjrsomdt32c/gradle-8.11.1/bin/gradle.bat\", \"-p\", \"screenshare/android/platform\", \"compileReleaseKotlin\", \"--offline\", \"--no-daemon\"]",
      "environment": "Local Windows / Android SDK/NDK",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "audio-route-evidence/android-warmup-compile.json"
    },
    {
      "platform": "Android",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:/Users/scr/.gradle/wrapper/dists/gradle-8.11.1-bin/bpt9gzteqjrbo1mjrsomdt32c/gradle-8.11.1/bin/gradle.bat\", \"-p\", \"screenshare/android/platform\", \"compileReleaseKotlin\", \"--offline\", \"--no-daemon\"]",
      "environment": "Local Windows / Android SDK/NDK",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "audio-route-evidence/android-warmup-state-compile.json"
    },
    {
      "platform": "Android",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\", \"-NoProfile\", \"-File\", \"screenshare/android/scripts/build-native.ps1\", \"-Sdk\", \"I:/ACLib/.tools/sdk\", \"-TargetDirectory\", \"I:/orbi chat/.codex/updater-server-task/target-android\"]",
      "environment": "Local Windows / Android SDK/NDK",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "audio-route-evidence/android-native.json"
    },
    {
      "platform": "Android",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:/Users/scr/.gradle/wrapper/dists/gradle-8.11.1-bin/bpt9gzteqjrbo1mjrsomdt32c/gradle-8.11.1/bin/gradle.bat\", \"-p\", \"screenshare/android/platform\", \"assembleRelease\", \"assembleReleaseAndroidTest\", \"-PflintTestAssets=I:/orbi chat/.codex/audio-route-20261014/android-test-assets\", \"--offline\", \"--no-daemon\"]",
      "environment": "Local Windows / Android SDK/NDK",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "audio-route-evidence/android-device-apks.json"
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "integration",
      "command": "Run audio-route-snapshot.exe against installed client pid during user-started VC; correlate bounded numeric client diagnostics with Android capture counters",
      "environment": "Actual user call on Windows 0.2.20 and Samsung Android 17",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "AUDIO_ROUTE_REPAIR.md",
      "reason": "Diagnostic finding: active CoreAudio playback session on communications virtual cable, normal multimedia output on PRO X 2; nonzero decoded microphone/stream PCM, mute=false, gain=1.0. No raw user audio retained."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "run-pair.py phone-to-pc; patched device-audio-peer with SCREENSHARE_TEST_REAL_PLAYOUT=1; physical-playout-probe.exe 40; adb am instrument dev.flint.DeviceChecks#testGalleryPlaybackWhileFlintBackground",
      "environment": "Physical Samsung Gallery generated AAC movie and normal Windows multimedia endpoint; phone microphone PCM zeroed for fixture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "audio-route-evidence/phone-to-pc-result.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "Same pair and physical-playout-probe.exe 50 with pre-connect-only route selection",
      "environment": "Same actual multimedia endpoint",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "audio-route-evidence/early-route-overridden-result.json",
      "reason": "SDK subscriber initialization overrode pre-connect selection: decoded PCM arrived but default multimedia endpoint had zero nonzero samples; active switch fixes it."
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "integration",
      "command": "NOT RUN: desktop audio endpoint acceptance",
      "environment": "Headless release container",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Windows-specific route change; Linux keeps existing output behavior. Linux build/package evidence recorded separately."
    }
  ],
  "limitations": [
    "No GitHub CI",
    "No post-fix human listening or real speech transmission test; real user microphone transport before patch was observed through numeric counters",
    "Owned generated film physically played/captured in Gallery; endpoint-specific loopback proves correct Windows output",
    "Startup FPS restoration passed; exact startup delay improvement is not quantified",
    "Failures retained; final release checks and public readback in RELEASE_0.2.21.md"
  ]
}
```
