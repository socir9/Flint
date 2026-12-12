## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "DISABLE_TELEMETRY=1 cargo test --offline --locked --manifest-path screenshare/Cargo.toml --test chat-hover",
      "environment": "Arch Linux x86_64, headless Slint software renderer",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "desktop-chat.json (local receipt, seven tests passed)"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "Run the Rust show_system_notification implementation under dbus-run-session with a synthetic org.freedesktop.Notifications service",
      "environment": "Arch Linux x86_64, isolated D-Bus session and real notify-send executable",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Local D-Bus smoke test received the expected message and call notifications"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "DISABLE_TELEMETRY=1 gradle -p screenshare/android/kotlin --offline --no-daemon --max-workers=3 :app:testDebugUnitTest :app:assembleDebug :app:assembleDebugAndroidTest",
      "environment": "Linux, Gradle 8.11.1, JDK 17, Android SDK 35",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Local Gradle reports, 38 unit tests passed and both debug APK types built"
    },
    {
      "platform": "Other",
      "kind": "automated",
      "area": "integration",
      "command": "adb -s emulator-5564 shell am instrument -w -e class dev.flint.ChatEmojiTest,dev.flint.MessageNotifierTest dev.flint.kotlin.test/androidx.test.runner.AndroidJUnitRunner",
      "environment": "Read-only Android API 35 x86_64 emulator with software CPU emulation",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "Debug app and instrumentation APKs compiled",
      "reason": "The Android notification service was still in first-boot setup at publication."
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "integration",
      "command": "Launch an incoming DM with a signed-in Flint client and observe the Windows notification center",
      "environment": "Windows desktop",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "A Windows desktop session was unavailable on the local Linux host."
    }
  ],
  "limitations": [
    "Delivery acknowledgement and peer receipt recovery after replay gaps depend on backend work tracked in GitHub issue 252.",
    "Android live alerts depend on the app process and its authenticated connection. No China ROM device or system push provider was available."
  ]
}
```

[Backend receipt and push issue](https://github.com/socir9/OrbitChat/issues/252)
