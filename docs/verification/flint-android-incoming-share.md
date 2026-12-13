## Flint Android — incoming shares

Tested the Kotlin Android changes based on cd6d630. Android SEND and SEND_MULTIPLE open a recipient picker. Selecting a friend appends content to a draft for review. Only the composer sends the message. The picker accepts up to ten files and 4,000 characters including existing draft content.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows", "kind": "automated", "area": "client",
      "command": "gradle -p screenshare/android/kotlin :app:testDebugUnitTest",
      "environment": "Windows with Android SDK", "result": "NOT RUN", "source": "self-reported",
      "artifact": "none", "reason": "The Android build and emulator ran on a Linux host only."
    },
    {
      "platform": "Linux", "kind": "automated", "area": "client",
      "command": "gradle -p screenshare/android/kotlin --offline --max-workers=3 :app:testDebugUnitTest :app:assembleDebug :app:assembleDebugAndroidTest",
      "environment": "Linux x86_64, JDK 17, Gradle 8.11.1", "result": "PASS", "source": "self-reported",
      "artifact": "Local finalshare.json, exit 0. All 42 tests passed in app/build/test-results/testDebugUnitTest."
    },
    {
      "platform": "Linux", "kind": "automated", "area": "integration",
      "command": "adb shell am instrument -w -e class dev.flint.IncomingShareTest dev.flint.kotlin.test/androidx.test.runner.AndroidJUnitRunner",
      "environment": "Android x86_64 emulator on Linux, debug APK", "result": "PASS", "source": "self-reported",
      "artifact": "Local ui.log, OK (5 tests). Intent resolution, search, draft preservation, cancellation, unreadable file and ordered photos."
    },
    {
      "platform": "Linux", "kind": "automated", "area": "integration",
      "command": "adb shell am instrument -w -e class dev.flint.FlintUiTest#returningToAConversationKeepsItsOwnImportLocked,dev.flint.FlintUiTest#sendingInAnotherConversationKeepsThisComposerUsable,dev.flint.FlintUiTest#importingInAnotherConversationKeepsThisComposerUsable dev.flint.kotlin.test/androidx.test.runner.AndroidJUnitRunner",
      "environment": "Android x86_64 emulator on Linux, debug APK", "result": "PASS", "source": "self-reported",
      "artifact": "Local reg.log, OK (3 tests)."
    },
    {
      "platform": "Linux", "kind": "manual", "area": "visual",
      "command": "1. Open a shared link in dark mode and two photos with a caption in light mode using synthetic contacts. 2. Inspect the preview, search field and recipient rows in both screenshots.",
      "environment": "Android x86_64 emulator on Linux", "result": "PASS", "source": "self-reported",
      "artifact": "Local flint-share-preview.png"
    }
  ],
  "limitations": ["CI NOT RUN before publication. No physical phone or live message delivery tested. Desktop and backend unchanged."]
}
```
