# PR #179 — local integration verification

Base: `integration` / `5d4f510cd5e3526188ce4a38411c6eba705c3837`. Follow-up branch: `fix/pr179-local-verification`.

Avatars: focused persistence, repeated download/file lifetime, stale image-intent delivery, profile refresh/logout and profile serialization passed. Media: 3840×2160 photo and lossless video original bytes preserved; original zoom and 2048×1152 chat preview passed. Small previews retain exact pixels.

Found and repaired two Android Rust microphone-state defects: a denied request suppressed an immediate explicit retry, and a superseded request failure could roll back the current mute intent. The two real adapter regressions failed before the fix and passed after it on Windows/Linux. Production code change is scoped to failure matching and restoration of requested state.

The physical harness initially stalled in `startActivitySync`. Use bounded ActivityMonitor start instead, and close scoped RTC sessions with the real `rtcClose` command. Android original-image fixture now checks 4K pixels.

Results: 13 focused regression cases passed on Windows and 13 on Linux. Kotlin/Java, ARM64 native release and APK/test APK compiled. Samsung SM-S938B: original PNG 3840×2160 exact test pixel and EXIF 180×320 passed; input selection, nonzero microphone meter, receive-only join, tester shutdown, microphone publish/mute/unmute and Windows subscription passed. Windows received 486 PCM frames, 410 nonzero, 233280 samples. The phone's pre-test APK was restored with its original SHA-256; production feed unchanged.

## Test Evidence

Entries below are self-reported descriptions; linked process receipts record real exit status and durations. Retained intermediate failures are not replaced with PASS. Physical instrumentation wrappers check JUnit `OK (N tests)` as well as process exit; ADB exit alone is insufficient.

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"profile_\", \"--timings\", \"--\", \"--test-threads=1\"]",
      "environment": "Windows local, generated media and dummy SDL",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "pr179-local-evidence/windows-profile-regressions.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--lib\", \"image\", \"--timings\", \"--\", \"--test-threads=1\"]",
      "environment": "Windows local, generated media and dummy SDL",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "pr179-local-evidence/windows-library-images.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"delivery_legacy_photo_keeps_native_detail_and_aspect_ratio\", \"--timings\", \"--\", \"--test-threads=1\"]",
      "environment": "Windows local, generated media and dummy SDL",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "pr179-local-evidence/windows-original-pixels.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"original\", \"--timings\", \"--\", \"--test-threads=1\"]",
      "environment": "Windows local, generated media and dummy SDL",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "pr179-local-evidence/windows-media-originals.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--lib\", \"chat_preview\", \"--timings\", \"--\", \"--test-threads=1\"]",
      "environment": "Windows local, generated media and dummy SDL",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "pr179-local-evidence/windows-preview-density.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"profile_\", \"--timings\", \"--\", \"--test-threads=1\"]",
      "environment": "Linux Docker on local LAN build server, network disabled",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "pr179-local-evidence/linux-profiles.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--lib\", \"image\", \"--timings\", \"--\", \"--test-threads=1\"]",
      "environment": "Linux Docker on local LAN build server, network disabled",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "pr179-local-evidence/linux-library-images.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"delivery_legacy_photo_keeps_native_detail_and_aspect_ratio\", \"--timings\", \"--\", \"--test-threads=1\"]",
      "environment": "Linux Docker on local LAN build server, network disabled",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "pr179-local-evidence/linux-original-pixels.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--lib\", \"chat_preview\", \"--timings\", \"--\", \"--test-threads=1\"]",
      "environment": "Linux Docker on local LAN build server, network disabled",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "pr179-local-evidence/linux-preview-density.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"repair_photo_zoom\", \"--timings\", \"--\", \"--test-threads=1\"]",
      "environment": "Linux Docker on local LAN build server, network disabled",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "pr179-local-evidence/linux-photo-zoom.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--test\", \"android_microphone_state\", \"--timings\", \"--\", \"--test-threads=1\"]",
      "environment": "Windows local, generated media and dummy SDL",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "pr179-local-evidence/android-microphone-state-red.json",
      "reason": "Both regression cases failed before the production fix."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--test\", \"android_microphone_state\", \"--timings\", \"--\", \"--test-threads=1\"]",
      "environment": "Windows local, generated media and dummy SDL",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "pr179-local-evidence/android-microphone-state-green.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--test\", \"android_microphone_state\", \"--timings\", \"--\", \"--test-threads=1\"]",
      "environment": "Linux Docker on local LAN build server, network disabled",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "pr179-local-evidence/linux-android-microphone-state.json"
    },
    {
      "platform": "Android",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\", \"-NoProfile\", \"-File\", \"screenshare/android/scripts/build-native.ps1\", \"-Sdk\", \"I:/ACLib/.tools/sdk\", \"-TargetDirectory\", \"I:/orbi chat/.codex/updater-server-task/target-android\"]",
      "environment": "Android ARM64 cross-build on Windows / physical Samsung SM-S938B (device tests)",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "pr179-local-evidence/android-native-fixed.json"
    },
    {
      "platform": "Android",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:/Users/scr/.gradle/wrapper/dists/gradle-8.11.1-bin/bpt9gzteqjrbo1mjrsomdt32c/gradle-8.11.1/bin/gradle.bat\", \"-p\", \"screenshare/android/platform\", \":app:compileReleaseKotlin\", \":app:compileReleaseJavaWithJavac\", \":app:compileReleaseAndroidTestJavaWithJavac\", \"--offline\", \"--no-daemon\"]",
      "environment": "Android ARM64 cross-build on Windows / physical Samsung SM-S938B (device tests)",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "pr179-local-evidence/android-java-kotlin.json"
    },
    {
      "platform": "Android",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:/Users/scr/.gradle/wrapper/dists/gradle-8.11.1-bin/bpt9gzteqjrbo1mjrsomdt32c/gradle-8.11.1/bin/gradle.bat\", \"-p\", \"screenshare/android/platform\", \"assembleRelease\", \"assembleReleaseAndroidTest\", \"--offline\", \"--no-daemon\"]",
      "environment": "Android ARM64 cross-build on Windows / physical Samsung SM-S938B (device tests)",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "pr179-local-evidence/android-apk.json"
    },
    {
      "platform": "Android",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:/Users/scr/.gradle/wrapper/dists/gradle-8.11.1-bin/bpt9gzteqjrbo1mjrsomdt32c/gradle-8.11.1/bin/gradle.bat\", \"-p\", \"screenshare/android/platform\", \"-PflintTestAssets=I:/orbi chat/.codex/pr179-local/android-test-assets\", \"assembleReleaseAndroidTest\", \"--offline\", \"--no-daemon\"]",
      "environment": "Android ARM64 cross-build on Windows / physical Samsung SM-S938B (device tests)",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "pr179-local-evidence/android-test-bounded-start.json"
    },
    {
      "platform": "Android",
      "kind": "automated",
      "area": "integration",
      "command": "[\"python\", \"I:/orbi chat/.codex/pr179-local/run-device-images.py\"]",
      "environment": "Android ARM64 cross-build on Windows / physical Samsung SM-S938B (device tests)",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "pr179-local-evidence/physical-original-images-bounded.json"
    },
    {
      "platform": "Android",
      "kind": "automated",
      "area": "integration",
      "command": "[\"python\", \"I:/orbi chat/.codex/pr179-local/run-device-pair.py\"]",
      "environment": "Android ARM64 cross-build on Windows / physical Samsung SM-S938B (device tests)",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "pr179-local-evidence/physical-microphone-pair.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--test\", \"android_microphone_state\", \"--timings\", \"--\", \"--test-threads=1\"]",
      "environment": "Windows local, generated media and dummy SDL",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "pr179-local-evidence/android-microphone-state-baseline.json",
      "reason": "Initial test harness used the desktop Codec instead of the Android Codec; corrected before the red/green regression."
    },
    {
      "platform": "Android",
      "kind": "automated",
      "area": "integration",
      "command": "[\"python\", \"I:/orbi chat/.codex/pr179-local/run-device-images.py\"]",
      "environment": "Android ARM64 cross-build on Windows / physical Samsung SM-S938B (device tests)",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "pr179-local-evidence/physical-original-images.json",
      "reason": "Legacy startActivitySync waited indefinitely for NativeActivity UI idle; timeout after 60 seconds. Bounded ActivityMonitor start fixed the harness and both image tests passed in 0.634 seconds."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "[\"docker\", \"run\", \"--rm\", \"--network\", \"none\", \"--label\", \"orbitchat.task=pr179-local-20261013\", \"-e\", \"DISABLE_TELEMETRY=1\", \"-e\", \"PYTHONPATH=/app/src\", \"-v\", \"I:/orbi chat/.codex/worktrees/pr179-local-verification/server:/app:ro\", \"orbitchat-issue167-backend:local\", \"python\", \"-m\", \"pytest\", \"-q\", \"-o\", \"addopts=\", \"tests/unit/test_config.py\"]",
      "environment": "Linux Docker on local LAN build server, network disabled",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "pr179-local-evidence/backend-config.json",
      "reason": "Container lacked pytest; process failed before any config test ran. Backend is unchanged by this follow-up."
    }
  ],
  "limitations": [
    "GitHub CI NOT RUN at the user request. No push, merge, server deployment or release publication performed.",
    "Physical microphone permission denial/cancel prompt and external USB/headset routing NOT RUN. Denied and superseded requests exercised through the production Rust adapter with a fake JNI boundary on Windows and Linux.",
    "Physical voice test ran the production Kotlin bridge with an owned scoped room and generated Windows PCM; no Windows microphone, speakers, camera or screen capture. No human listening or end-to-end speech-latency measurement.",
    "Native Android PNG 4K pixels and EXIF rotation tested on the phone. AVIF/HEIF physical decode and long-video frame-drop/performance NOT RUN.",
    "Installed cross-user profile UI across two real accounts NOT RUN; profile persistence, stale delivery, verified-file lifetime, avatar refresh and logout covered by focused regressions.",
    "Initial Linux launches failed on CRLF and output-directory permissions; corrected before the six successful Linux processes.",
    "Phone original APK restored byte-for-byte; test package removed for user 0; existing microphone permission and account data retained. APKs with private test grants remain ignored, never release artifacts."
  ]
}
```
