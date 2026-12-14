# Flint client verification

## Android 0.2.32

The attachment button, message field, and microphone or send button share a vertical center. Screen sharing requests 60 FPS and ignores obsolete frame-rate preferences. The camera keeps its existing 30 FPS configuration.

On Windows with Gradle 8.11.1, JDK 17, and Android SDK 35, `:app:testDebugUnitTest` passed 36 tests. On an isolated Android API 36 x86_64 emulator the following instrumentation command passed all three tests after the fix. Each test failed against the previous client code.

```sh
adb -s emulator-5564 shell am instrument -w -r -e class dev.flint.FlintUiTest#composerControlsStayCenteredWithAccessibleTouchTargets,dev.flint.FlintUiTest#screenSharingDisplaysOnly60Fps,dev.flint.LegacyPreferencesTest dev.flint.kotlin.test/androidx.test.runner.AndroidJUnitRunner
```

The emulator used a debug APK with local endpoints. Physical devices, delivered frame rate and Linux desktop were outside the local test scope.

## Earlier verification

The Kotlin client builds from `screenshare/android/kotlin` with JDK 17, Android SDK 35, build tools 35.0.0, and Gradle 8.11.1. The debug build uses Android application ID `dev.flint.kotlin`.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "gradle -p screenshare/android/kotlin --offline --no-daemon --max-workers=3 :app:testDebugUnitTest :app:assembleDebug :app:assembleDebugAndroidTest",
      "environment": "Linux, Gradle 8.11.1, JDK 17, Android SDK 35",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Local Gradle unit-test XML and debug APK outputs. Ten unit tests passed."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "adb -s emulator-5572 install -r -g screenshare/android/kotlin/app/build/outputs/apk/debug/app-x86_64-debug.apk && adb -s emulator-5572 install -r -t screenshare/android/kotlin/app/build/outputs/apk/androidTest/debug/app-debug-androidTest.apk && adb -s emulator-5572 shell am instrument -w -r dev.flint.kotlin.test/androidx.test.runner.AndroidJUnitRunner",
      "environment": "Headless Android API 35 x86_64 emulator with host audio disabled",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "AndroidJUnitRunner output: OK (17 tests). Checks include streamed video playback, inline audio controls, playable WAV recording, history pull-to-load, the growing composer, and shared-media layout."
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "client",
      "command": "1. Install the ARM64 debug APK with adb install -r. 2. Launch FlintActivity with adb shell am start -W. 3. Verify that Android reports a successful package update and launch.",
      "environment": "USB-connected Vivo ARM64 Android phone",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "ADB reported Success for installation and Status: ok for the cold launch."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "gradle -p screenshare/android/platform --offline --no-daemon --max-workers=2 :app:compileReleaseJavaWithJavac",
      "environment": "Previous integration baseline, Linux, Gradle 8.11.1, JDK 17, Android SDK 35",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Local Gradle output: BUILD SUCCESSFUL."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo +1.100.1 rustc --offline --locked --manifest-path screenshare/android/Cargo.toml --target aarch64-linux-android --release --lib -- -C link-arg=-Wl,-z,max-page-size=16384",
      "environment": "Previous integration baseline, Linux, Rust 1.100.1, Android SDK 35, NDK 27.2.12479018",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Local ARM64 libflint_android.so."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --offline --locked --manifest-path screenshare/Cargo.toml --test chat-history-scroll",
      "environment": "Linux, Rust 1.100.1, headless Slint software renderer",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Four Rust integration tests passed. The audio layout test checks the compact height before and after the attachment is available."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "Windows client build and tests",
      "environment": "No Windows runner used",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Verification ran on Linux and Android."
    }
  ],
  "limitations": [
    "The first streaming build failed at compilation because its cancellation callback could receive a null call. The corrected build and tests passed.",
    "The phone check verified installation and launch. Video rendering and WAV recording used synthetic emulator media, and upload and download contracts used a test server.",
    "The first desktop layout check failed because its viewport allowance excluded the measured compact height. The corrected threshold and the full chat-history test suite passed.",
    "These are local results. Hosted CI and signed release packaging are outside this evidence."
  ]
}
```
