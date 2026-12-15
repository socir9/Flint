## Summary

Android 0.2.50 (20250) makes HTTP and HTTPS addresses in chat and attachment captions tappable and underlined. Preserve the original text, reject credentials, non-web schemes and direction overrides. Avoid expanding the touch target over neighboring lines.

Remove the persistent remoteMessaging notification. Keep private message alerts on the existing Messages channel and leave calls and screen-sharing services intact. Realtime delivery uses the active socket. Schedule network-constrained unread checks every 15 minutes while signed in with alerts enabled. Android can delay those checks. Only remembered sessions can resume after process death or reboot. The job checks recent activity, read state and the latest 20 messages per changed chat. It does not mark them read. No server API changes.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {"platform":"Windows","kind":"automated","area":"client","command":"gradle -p screenshare/android/kotlin --offline --console=plain --max-workers=3 -PflintLocalStack=true -PflintLocalApi=http://127.0.0.1:39137/api/v1/ :app:assembleDebug :app:assembleDebugAndroidTest :app:testDebugUnitTest","environment":"Windows, Gradle 8.11.1, JDK 17, Android SDK 35","result":"PASS","source":"self-reported","artifact":"E:/Temp/flint-android-050/debug6.log"},
    {"platform":"Windows","kind":"automated","area":"integration","command":"adb -s emulator-5590 shell am instrument -w -e class dev.flint.MessageLinksTest,dev.flint.MessageLifecycleTest,dev.flint.MessageNotifierTest,dev.flint.IncomingCallLifecycleTest dev.flint.kotlin.test/androidx.test.runner.AndroidJUnitRunner","environment":"Android 16 API 36 x86_64 headless AVD, loopback MockWebServer, private synthetic notifications","result":"PASS","source":"self-reported","artifact":"E:/Temp/flint-android-050/device6.txt"},
    {"platform":"Linux","kind":"automated","area":"client","command":"NOT RUN","environment":"Linux desktop","result":"NOT RUN","source":"self-reported","artifact":"none","reason":"Only the Android Kotlin application changed."}
  ],
  "limitations": ["45 JVM and 6 instrumented tests passed. Earlier emulator runs caught overlapping link touch targets and concurrent cold checks. Both were corrected. Link dispatch was intercepted. A scheduled job was forced on the emulator, and an isolated saved session was restored after model detachment. No physical phone, actual reboot, extended Doze, production account, force-stop delivery or external browser launch tested. CI pending at submission. Retain the previous 0.2.48 APK and manifest. Android requires a higher code to replace an installed release."]
}
```
