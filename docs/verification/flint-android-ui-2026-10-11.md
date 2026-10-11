# Flint Android UI polish — 2026-10-11

Based on current integration 8bcbf9c; branch fix/flint-android-ui-session.
Version 0.2.4 / versionCode20204, dev.flint, ARM64, minSdk28.
Retain the supplied flint-gui.zip Android layout, assets, font sizes, responsive
profile stacking, drawer, native touch gestures and IME/system insets.

Port checkbox/focus, removal of per-message plus/empty space while keeping
reaction/edit/delete/copy/download and attachment features, sticky chat/history,
software-rendered circles and rounded profile backgrounds, nonoverlapping camera
and sound Settings and x1 wheel deltas. Restore supplied mobile volume-slider
margins/text size. Shared login/backend/profile code already carries the desktop
fixes; Android now exports the required ProfileRendering callbacks. Existing
Keystore, backend session validation and production API remain unchanged.

Actual phone UI checks found an additional at-bottom two-way binding issue.
Explicit publishing fixes the missing latest-message button and ensures backend
follow-incoming receives the actual reader position. The final phone screenshots
prove history/return-to-latest behavior. Keyboard/composer and own local send
were inspected; no external recipient/backend was contacted by the fixture.

Use a small, compile-time-separated dev.flint.preview fixture to show all UI
screens without touching the user's real login/data. It never constructs the
production Hub, has its own private files/provider and refuses any other package
identity. Production Release uses only main JNI; preview uses only uiPreview JNI.
The preview was removed after inspection. Signed production 0.2.4 was installed
with -r, data retained, and startup/version/fatal-log readback passed.

Final delivery: screenshare/artifacts/android-ui-0.2.4/final/
Flint-0.2.4-arm64.apk, mobile-update-manifest.json, SHA256SUMS.txt, UPDATE.md.
No server upload/activation is included. Earlier APK/build/screenshots are kept.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\",\"-NoProfile\",\"-File\",\"I:/orbi chat/.codex/android-ui-polish-task/build-gradle.ps1\"]",
      "environment": "Windows host; NDK27.2 / Rust ARM64 Android, JDK17 / SDK35 / cached Gradle8.11.1; preview build warnings only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-android-ui-evidence/android-apk-final.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\",\"-NoProfile\",\"-File\",\"I:/orbi chat/.codex/android-ui-polish-task/build-gradle.ps1\"]",
      "environment": "Windows host; NDK27.2 / Rust ARM64 Android, JDK17 / SDK35 / cached Gradle8.11.1; preview build warnings only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-android-ui-evidence/android-apk.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\",\"-NoProfile\",\"-File\",\"screenshare/android/scripts/build-native.ps1\",\"-Sdk\",\"I:/ACLib/.tools/sdk\",\"-TargetDirectory\",\"I:/orbi chat/screenshare/target\"]",
      "environment": "Windows host; NDK27.2 / Rust ARM64 Android, JDK17 / SDK35 / cached Gradle8.11.1; preview build warnings only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-android-ui-evidence/android-native-final.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\",\"-NoProfile\",\"-File\",\"screenshare/android/scripts/build-native.ps1\",\"-Sdk\",\"I:/ACLib/.tools/sdk\",\"-TargetDirectory\",\"I:/orbi chat/screenshare/target\"]",
      "environment": "Windows host; NDK27.2 / Rust ARM64 Android, JDK17 / SDK35 / cached Gradle8.11.1; preview build warnings only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-android-ui-evidence/android-native.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\",\"-NoProfile\",\"-File\",\"I:/orbi chat/.codex/android-ui-polish-task/build-gradle.ps1\",\"-Task\",\":app:assembleUiPreview\"]",
      "environment": "Windows host; NDK27.2 / Rust ARM64 Android, JDK17 / SDK35 / cached Gradle8.11.1; preview build warnings only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-android-ui-evidence/android-preview-apk.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\",\"-NoProfile\",\"-File\",\"I:/orbi chat/.codex/android-ui-polish-task/rebuild-preview.ps1\"]",
      "environment": "Windows host; NDK27.2 / Rust ARM64 Android, JDK17 / SDK35 / cached Gradle8.11.1; preview build warnings only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-android-ui-evidence/android-preview-final.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\",\"-NoProfile\",\"-File\",\"screenshare/android/scripts/build-native.ps1\",\"-Sdk\",\"I:/ACLib/.tools/sdk\",\"-TargetDirectory\",\"I:/orbi chat/screenshare/target\",\"-UiPreview\"]",
      "environment": "Windows host; NDK27.2 / Rust ARM64 Android, JDK17 / SDK35 / cached Gradle8.11.1; preview build warnings only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-android-ui-evidence/android-preview-native.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\",\"-NoProfile\",\"-File\",\"I:/orbi chat/.codex/flint-mobile-task/sign-apk.ps1\",\"-InputApk\",\"screenshare/android/platform/app/build/outputs/apk/release/app-release-unsigned.apk\",\"-OutputApk\",\"screenshare/artifacts/android-ui-0.2.4/final/Flint-0.2.4-arm64.apk\"]",
      "environment": "Windows host; NDK27.2 / Rust ARM64 Android, JDK17 / SDK35 / cached Gradle8.11.1; preview build warnings only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-android-ui-evidence/android-signing-final.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\",\"-NoProfile\",\"-File\",\"I:/orbi chat/.codex/flint-mobile-task/sign-apk.ps1\",\"-InputApk\",\"screenshare/android/platform/app/build/outputs/apk/release/app-release-unsigned.apk\",\"-OutputApk\",\"screenshare/artifacts/android-ui-0.2.4/Flint-0.2.4-arm64.apk\"]",
      "environment": "Windows host; NDK27.2 / Rust ARM64 Android, JDK17 / SDK35 / cached Gradle8.11.1; preview build warnings only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-android-ui-evidence/android-signing.json"
    },
    {
      "platform": "Other",
      "kind": "automated",
      "area": "client",
      "command": "[\"I:/ACLib/.tools/sdk/platform-tools/adb.exe\",\"uninstall\",\"dev.flint.preview\"]",
      "environment": "Samsung SM-S938B Android17/API37, ARM64, USB ADB",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-android-ui-evidence/phone-preview-cleanup.json"
    },
    {
      "platform": "Other",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:/Python312/python.exe\",\"I:/orbi chat/.codex/android-ui-polish-task/phone.py\",\"install-preview\"]",
      "environment": "Samsung SM-S938B Android17/API37, ARM64, USB ADB",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-android-ui-evidence/phone-preview-final-install.json"
    },
    {
      "platform": "Other",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:/Python312/python.exe\",\"I:/orbi chat/.codex/android-ui-polish-task/phone.py\",\"install-preview\"]",
      "environment": "Samsung SM-S938B Android17/API37, ARM64, USB ADB",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-android-ui-evidence/phone-preview-install.json"
    },
    {
      "platform": "Other",
      "kind": "automated",
      "area": "client",
      "command": "[\"I:/ACLib/.tools/sdk/platform-tools/adb.exe\",\"install\",\"-r\",\"screenshare/artifacts/android-ui-0.2.4/final/Flint-0.2.4-arm64.apk\"]",
      "environment": "Samsung SM-S938B Android17/API37, ARM64, USB ADB",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-android-ui-evidence/phone-production-install.json"
    },
    {
      "platform": "Other",
      "kind": "manual",
      "area": "visual",
      "command": "adb shell input tap 430 1778: tap Remember me text; screenshot unchecked; tap text again and tap 720 2038 to enter synthetic fixture. Inspect login/Home/drawer/profile screenshots.",
      "environment": "Actual connected Samsung SM-S938B Android17/API37; dev.flint.preview synthetic-only UI fixture; 1440x3120 at density600",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-android-ui-evidence/phone/login-unchecked.png"
    },
    {
      "platform": "Other",
      "kind": "manual",
      "area": "visual",
      "command": "Open drawer at (105,232); tap profile (540,2885); swipe (1250,2600)->(1250,1600),700ms. Inspect circular rectangular-image crop, online dot, rounded pill. Select Solid, Gradient and second palette sample; inspect selection indicator.",
      "environment": "Actual connected Samsung SM-S938B Android17/API37; dev.flint.preview synthetic-only UI fixture; 1440x3120 at density600",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-android-ui-evidence/phone/profile-top.png and profile-selected-color.png"
    },
    {
      "platform": "Other",
      "kind": "manual",
      "area": "visual",
      "command": "Open drawer and Settings at (440,1262); inspect top. Drag scrollbar (1414,410)->(1414,3005),700ms; verify sound cards and final Restore default sounds remain visible and unobstructed.",
      "environment": "Actual connected Samsung SM-S938B Android17/API37; dev.flint.preview synthetic-only UI fixture; 1440x3120 at density600",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-android-ui-evidence/phone/settings-top.png and settings-bottom.png"
    },
    {
      "platform": "Other",
      "kind": "manual",
      "area": "visual",
      "command": "Open Meetings at (440,1047); inspect incoming/outgoing rows, retained attachment composer; open message options (1287,1210) and Add reaction (960,1413); inspect all menu actions and emoji chooser.",
      "environment": "Actual connected Samsung SM-S938B Android17/API37; dev.flint.preview synthetic-only UI fixture; 1440x3120 at density600",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-android-ui-evidence/phone/chat-actions.png and chat-reaction-picker.png"
    },
    {
      "platform": "Other",
      "kind": "manual",
      "area": "visual",
      "command": "Tap composer (610,2888); adb shell input text UI_preview_check; inspect keyboard. Tap send (1234,1597); inspect the new local fixture message automatically visible at the bottom.",
      "environment": "Actual connected Samsung SM-S938B Android17/API37; dev.flint.preview synthetic-only UI fixture; 1440x3120 at density600",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-android-ui-evidence/phone/chat-keyboard.png and chat-sent.png"
    },
    {
      "platform": "Other",
      "kind": "manual",
      "area": "visual",
      "command": "Initial phone UI: swipe history (800,700)->(800,1340),700ms, with keyboard open; inspect latest-message shortcut.",
      "environment": "Actual connected Samsung SM-S938B Android17/API37; dev.flint.preview synthetic-only UI fixture; 1440x3120 at density600",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/flint-android-ui-evidence/phone/chat-history-settled.png",
      "reason": "Parent two-way at-bottom default masked the child initial binding; shortcut did not appear. Explicitly publish at-bottom on position/revision changes; final phone check passed."
    },
    {
      "platform": "Other",
      "kind": "manual",
      "area": "visual",
      "command": "Final reinstalled preview: open Meetings, swipe (800,1100)->(800,2400),700ms; observe Latest messages. Tap (1040,2555); newest message returns and shortcut disappears.",
      "environment": "Actual connected Samsung SM-S938B Android17/API37; dev.flint.preview synthetic-only UI fixture; 1440x3120 at density600",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-android-ui-evidence/phone/chat-history-final.png and chat-latest-final.png"
    },
    {
      "platform": "Other",
      "kind": "manual",
      "area": "visual",
      "command": "Verify signed production dev.flint APK installed with adb install -r; read versionCode20204/versionName0.2.4, process running and empty package-scoped fatal/error logcat.",
      "environment": "Actual connected Samsung SM-S938B Android17/API37; dev.flint.preview synthetic-only UI fixture; 1440x3120 at density600",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-android-ui-evidence/phone-production-readback.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "Desktop Windows compilation/tests",
      "environment": "Not run for this bounded Android UI milestone",
      "result": "SKIPPED",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Android-only changes; owner requested visual checks only."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "Android cross-compilation/Linux desktop tests",
      "environment": "Not run for this bounded Android UI milestone",
      "result": "SKIPPED",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Android APK built with available Windows NDK; no Linux build required for Android UI changes."
    },
    {
      "platform": "Other",
      "kind": "automated",
      "area": "client",
      "command": "Complete Android instrumentation, codec/media/call/session backend suites",
      "environment": "Not run for this bounded Android UI milestone",
      "result": "SKIPPED",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Owner requested only UI appearance checks. No real-account authentication, capture or communications test was performed."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "GitHub Actions full suites",
      "environment": "Not run for this bounded Android UI milestone",
      "result": "SKIPPED",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Skip-ci marks honor the bounded-check request; required protections will be respected."
    }
  ],
  "limitations": [
    "One actual ARM64 phone/Android version; no emulator/tablet/other-device acceptance.",
    "Appearance verified in a separate APK using the identical Slint UI and synthetic data. Production APK excludes the preview feature and retains real backend/Keystore.",
    "Production app installed and startup checked; actual account login/refresh/logout, camera/microphone/media and external messages NOT RUN at the owner request.",
    "Initial missing latest shortcut retained as FAIL; final corrected phone state and return-to-latest were verified.",
    "19 unused/dead-code warnings occur only in the isolated preview build; SDK XML/deprecation/one existing library-strip warnings are not compile errors.",
    "Local process manifests are not hosted CI. No backend, contract, migration, desktop or production server/feed activation changes."
  ]
}
```
