# Flint 0.2.11

Full media opens use authorized original files: native photo dimensions/EXIF, original-resolution video decode and scrollable 1:1 view. List thumbnails remain bounded. Ordinary attachment upload/store/download already preserves the exact original hash; profile-only normalization remains separate.

Existing incoming/outgoing friend requests are loaded on login/reconnect and relationship events, rendered with Accept/Reject, and refreshed after mutations. Contact avatars use private verified downloads and refresh after profile events.

Calls recover acceptance/end from the canonical scoped list when WebSocket delivery is interrupted. Accepted cannot regress to an older ringing response. Ringing stops on acceptance; Connecting remains separate from actual SDK Connected. No codec/bitrate/WebRTC transport parameter changes, backend changes or migrations.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"delivery_\", \"--timings\", \"--\", \"--test-threads=1\"]",
      "environment": "Local headless process; synthetic fixtures only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "delivery-0.2.11-evidence/focused-regressions-complete.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\", \"-NoProfile\", \"-File\", \"screenshare/android/scripts/build-native.ps1\", \"-Sdk\", \"I:/ACLib/.tools/sdk\", \"-TargetDirectory\", \"I:/orbi chat/.codex/updater-server-task/target-android\"]",
      "environment": "Local headless process; synthetic fixtures only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "delivery-0.2.11-evidence/android-native-fixed.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:/Users/scr/.gradle/wrapper/dists/gradle-8.11.1-bin/bpt9gzteqjrbo1mjrsomdt32c/gradle-8.11.1/bin/gradle.bat\", \"-p\", \"screenshare/android/platform\", \"assembleRelease\", \"--offline\", \"--no-daemon\"]",
      "environment": "Local headless process; synthetic fixtures only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "delivery-0.2.11-evidence/android-apk.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"check\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"--timings\"]",
      "environment": "Local headless process; synthetic fixtures only",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "delivery-0.2.11-evidence/focused-check-cached.json",
      "reason": "Missing Duration import and demo avatar field; repaired."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"delivery_\", \"--timings\", \"--\", \"--test-threads=1\"]",
      "environment": "Local headless process; synthetic fixtures only",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "delivery-0.2.11-evidence/focused-regressions.json",
      "reason": "One media fixture required the new avatar field; repaired."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"delivery_\", \"--timings\", \"--\", \"--test-threads=1\"]",
      "environment": "Local headless process; synthetic fixtures only",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "delivery-0.2.11-evidence/focused-regressions-final.json",
      "reason": "New test needed slint::Model import; repaired."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\", \"-NoProfile\", \"-File\", \"screenshare/android/scripts/build-native.ps1\", \"-Sdk\", \"I:/ACLib/.tools/sdk\", \"-TargetDirectory\", \"I:/orbi chat/.codex/updater-server-task/target-android\"]",
      "environment": "Local headless process; synthetic fixtures only",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "delivery-0.2.11-evidence/android-native.json",
      "reason": "Package version lock entry needed updating; repaired."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --offline --locked --manifest-path screenshare/Cargo.toml --bin screenshare --features synthetic-media-tests delivery_ -- --test-threads=1",
      "environment": "Owned release builder",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none yet",
      "reason": "Scheduled before publication; update with actual receipt."
    }
  ],
  "limitations": [
    "Hosted CI skipped at user request.",
    "No Android device is currently attached; physical Windows-Android audio/phone UI NOT RUN.",
    "The new signaling regression deliberately denies media grants: proves canonical recovery and RTC join attempt, not audio transmission.",
    "Builds, merge and publication pending in this source commit."
  ]
}
```
