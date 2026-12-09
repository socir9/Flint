# Flint Android verification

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
      "artifact": "Local Gradle unit-test XML and debug APK outputs. Eight unit tests passed."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "adb -s emulator-5572 install -r -g screenshare/android/kotlin/app/build/outputs/apk/debug/app-x86_64-debug.apk && adb -s emulator-5572 install -r -t screenshare/android/kotlin/app/build/outputs/apk/androidTest/debug/app-debug-androidTest.apk && adb -s emulator-5572 shell am instrument -w -r dev.flint.kotlin.test/androidx.test.runner.AndroidJUnitRunner",
      "environment": "Headless Android API 35 x86_64 emulator with host audio disabled",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "AndroidJUnitRunner output: OK (11 tests). Checks include gestures, authentication fields, reactions, search highlights, reply previews, and a playable AAC voice draft."
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "client",
      "command": "1. Install the ARM64 debug APK with adb install -r. 2. Verify that Android reports a successful package update.",
      "environment": "USB-connected Vivo ARM64 Android phone",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "ADB install output: Success."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "gradle -p screenshare/android/platform --offline --no-daemon --max-workers=2 :app:compileReleaseJavaWithJavac",
      "environment": "Linux, Gradle 8.11.1, JDK 17, Android SDK 35",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Local Gradle output: BUILD SUCCESSFUL."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo +1.100.1 rustc --offline --locked --manifest-path screenshare/android/Cargo.toml --target aarch64-linux-android --release --lib -- -C link-arg=-Wl,-z,max-page-size=16384",
      "environment": "Linux, Rust 1.100.1, Android SDK 35, NDK 27.2.12479018",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Local ARM64 libflint_android.so."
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
      "reason": "Verification used the Linux Android toolchain."
    }
  ],
  "limitations": [
    "The first voice-draft emulator run checked for the recording button before Android finished releasing the recorder. The passing run waits for cleanup.",
    "The first offline Rust invocation used a registry cache missing an Android dependency. The compile passed with the project cache.",
    "The phone check verified installation. The voice draft was tested with synthetic emulator audio, without sending to a live conversation.",
    "These are local results. Hosted CI and signed release packaging are outside this evidence."
  ]
}
```
