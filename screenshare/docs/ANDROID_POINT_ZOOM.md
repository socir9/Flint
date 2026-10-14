# Android point zoom and touch focus — 2026-10-14

Base fetched locally and on server: integration `ba171a82431f7698387ed325bacfcf9b6489c6aa`. Local merge `ee63959` preserves previous client fixes. Server clean source checkout: `/home/scr/flint-integration-20261014`. `/opt/orbitchat` has local production configuration edits; its attempted fast-forward was refused and those edits remain intact. No service restart or migration.

Image zoom previously switched to a top-left ScrollView crop. Both clients now use fitted original dimensions, point-anchored tap/wheel zoom, bounded drag panning, +/- controls and Fit reset. Android passes physical display density for accurate 1:1. Touch-acquired button focus no longer draws the persistent blue outline; keyboard actions remain enabled. No upload, authorization, original file, decoder or video-player changes.

Physical acceptance used the real signed app on the connected Samsung, existing photo/video and actual screenshots. Photo proportions, tap anchor, pan, Fit, portrait/landscape and settings/menu focus appearance observed. The existing 480p video remains limited by its original details; no invented HD claim. Final signed candidate remains version 0.2.14 for this local phone check; it is not a newly published updater release. APK and private screenshots are outside Git.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:/Users/scr/.gradle/wrapper/dists/gradle-8.11.1-bin/bpt9gzteqjrbo1mjrsomdt32c/gradle-8.11.1/bin/gradle.bat\", \"-p\", \"screenshare/android/platform\", \"assembleRelease\", \"--offline\", \"--no-daemon\"]",
      "environment": "Windows host; no visible desktop windows",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "android-point-zoom-evidence/android-apk-final.json",
      "reason": ""
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:/Users/scr/.gradle/wrapper/dists/gradle-8.11.1-bin/bpt9gzteqjrbo1mjrsomdt32c/gradle-8.11.1/bin/gradle.bat\", \"-p\", \"screenshare/android/platform\", \"assembleRelease\", \"--offline\", \"--no-daemon\"]",
      "environment": "Windows host; no visible desktop windows",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "android-point-zoom-evidence/android-apk.json",
      "reason": ""
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\", \"-NoProfile\", \"-File\", \"screenshare/android/scripts/build-native.ps1\", \"-Sdk\", \"I:/ACLib/.tools/sdk\", \"-TargetDirectory\", \"I:/orbi chat/.codex/updater-server-task/target-android\"]",
      "environment": "Windows host; no visible desktop windows",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "android-point-zoom-evidence/android-native-final.json",
      "reason": ""
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"check\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--example\", \"media-preview\", \"--timings\"]",
      "environment": "Windows host; no visible desktop windows",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "android-point-zoom-evidence/desktop-ui-check-online.json",
      "reason": ""
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"check\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--example\", \"media-preview\", \"--timings\"]",
      "environment": "Windows host; no visible desktop windows",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "android-point-zoom-evidence/desktop-ui-check.json",
      "reason": "Early offline lookup and two fixture mistakes retained; subsequent corrected checks passed."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"run\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--example\", \"image-zoom-check\"]",
      "environment": "Windows host; no visible desktop windows",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "android-point-zoom-evidence/image-zoom-corrected.json",
      "reason": "Early offline lookup and two fixture mistakes retained; subsequent corrected checks passed."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"run\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--example\", \"image-zoom-check\"]",
      "environment": "Windows host; no visible desktop windows",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "android-point-zoom-evidence/image-zoom-final.json",
      "reason": ""
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"run\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--example\", \"image-zoom-check\"]",
      "environment": "Windows host; no visible desktop windows",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "android-point-zoom-evidence/image-zoom-sized.json",
      "reason": ""
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"run\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--example\", \"image-zoom-check\"]",
      "environment": "Windows host; no visible desktop windows",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "android-point-zoom-evidence/image-zoom.json",
      "reason": "Early offline lookup and two fixture mistakes retained; subsequent corrected checks passed."
    },
    {
      "platform": "Android",
      "kind": "manual",
      "area": "visual",
      "command": "ADB: install -r Flint-phone-zoom-final.apk; launch dev.flint/.FlintActivity; open existing photo in Meetings; tap (760,1450); drag; Fit; rotate portrait/landscape; open and close settings drawer. Capture adb shell screencap -p after actions.",
      "environment": "Physical Samsung SM-S938B, 1440x3120; real signed production app and existing conversation",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Private local screenshots: .codex/phone-zoom-20261014/",
      "reason": "Photos observed on final APK; video observed in first candidate, same unchanged native player. Screenshots contain private conversation and stay outside Git."
    },
    {
      "platform": "Android",
      "kind": "automated",
      "area": "client",
      "command": "apksigner verify --verbose --print-certs Flint-phone-zoom-final.apk; adb install -r; adb shell pm path dev.flint; adb pull base.apk; compare SHA256",
      "environment": "ARM64 dev.flint; existing stable signer; version 0.2.14 local candidate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "APK SHA256 9e2598dfca3e2c828d822f3c3c2d7641715b9ab2dc54542d6d8264eea0946bc9",
      "reason": "Installed readback matches signed APK. Account data preserved."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "NOT RUN: Linux GUI and build",
      "environment": "Linux server",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "User requested physical phone focus; shared desktop Slint checked and zoom exercised headlessly on Windows."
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
      "reason": "User explicitly prohibited CI."
    }
  ],
  "limitations": [
    "No desktop GUI inspection in this task, no Linux build, no GitHub CI or updater feed activation.",
    "No claim of microphone/call or whole application regression coverage."
  ]
}
```
