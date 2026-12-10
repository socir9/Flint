# Flint Android Kotlin client - baseline and environment report

> Streszczenie po polsku: środowisko AVD (utworzony `Flint_DeepDebug_API36_Root`, root przez
> `adb root`), baseline na `140eb93` (czerwony pobór pliku, crash lintu release, test procfs) oraz
> pomiary skali czatu 100/1000/10000 (brak zależności od rozmiaru historii po odjęciu rozgrzewania
> procesu). Raport końcowy po polsku: `FINAL_REPORT.md`.

Date: 2026-12-10. Branch `work/android-kotlin-audit-20261209`, base `origin/integration` = `140eb93`
(pinned for the whole audit). All numbers below are from this environment only.

## Emulator environment

| Property | Value |
|----------|-------|
| AVD | `Flint_DeepDebug_API36_Root` (created in this environment: no AVD existed on disk) |
| Serial | `emulator-5554` |
| System image | `system-images;android-36-ext19;google_apis;x86_64` (userdebug) |
| API / ABI | 36 / x86_64 |
| Root | `adb root` then `id` -> `uid=0(root) ... context=u:r:su:s0` |
| GPU | `swiftshader_indirect` (`ro.hardware.egl=emulation`) |
| Display | 1080x2400, 420 dpi, 60.00 Hz |
| Profilers | `simpleperf`, `perfetto`, `dumpsys`, `top` present in `/system/bin` |

`simeperf` note: the emulator exposes no hardware PMU events, so `simpleperf record` falls back
to `cpu-clock` (`Hardware events are not available, switch to cpu-clock`, 49 samples in 3 s on the
idle login screen). Sampling profiles are possible; cycle-accurate counters are not.

The AVD was created because the handoff's AVD did not exist in this machine's `~/.android/avd`.
There was no existing AVD data to preserve; the AVD uses the `google_apis` x86_64 image listed above.

## Baseline at `140eb93` (before any change in this audit)

| Suite | Command | Result |
|-------|---------|--------|
| Kotlin client unit | `:app:testDebugUnitTest` (gradle 8.11.1, JDK 17, SDK 35) | 7/8 PASS - `OrbitApiTest.downloadChecksIntegrityBeforeReplacingFile` FAILED (`IOException: Cannot save attachment` at `OrbitApi.kt:353`) |
| Kotlin client instrumentation | `am instrument ... AndroidJUnitRunner` on `emulator-5554` | 11/11 PASS (`FlintUiTest`) |
| Shared platform unit | `:app:testReleaseUnitTest` | 120/121 PASS - `ImportStoreTest.regression` FAILED (`NoSuchFileException`, `/proc/self/status` on Windows) |
| Kotlin client release build | `:app:assembleRelease` | FAILED - `lintVitalAnalyzeRelease` crashed (`IncompatibleClassChangeError`, `NonNullableMutableLiveDataDetector`) |
| Shared platform release compile | `:app:compileReleaseKotlin` | PASS |

## Chat scale scenarios (emulator, debug build)

`ChatScaleTest` builds a chat with 100, 1000 or 10000 messages and measures the first frame, a
programmatic scroll to the oldest message, a scroll back, and ten typed characters at both ends.
Each scenario was run in its own cold process (`-e class dev.flint.ChatScaleTest#...`) so warm-up
cost is identical for all three sizes.

| Messages | First frame | Scroll to oldest | Scroll back | 10 keystrokes at oldest | 10 keystrokes at bottom |
|----------|-------------|------------------|-------------|------------------------|------------------------|
| 100 | 1449 ms | 425 ms | 151 ms | 2391 ms | 1564 ms |
| 1000 | 1488 ms | 427 ms | 158 ms | 2361 ms | 1582 ms |
| 10000 | 1449 ms | 411 ms | 157 ms | 2392 ms | 1531 ms |

All values are within noise of each other (+/-3%). The client therefore has **no history-size
dependent cost** in these scenarios: the keyed `reverseLayout` `LazyColumn` virtualises rows.
A second cold run reproduced this (`E:\Temp\opencode\evidence\chat-scale-cold.log`): first frame
1518 / 1529 / 1551 ms and typing at the oldest 2128 / 2175 / 2145 ms for 100 / 1000 / 10000.

A first, naive run measured 10k at 1537 ms first frame vs 254 ms for 100. Isolating the phases
(`model_ms`, `set_content_ms`, `wait_idle_ms`) and repeating the 10k composition in a warm process
(1260 ms cold -> 271 ms warm, while 100 messages took 107-330 ms) showed this was ART
class-loading/JIT warm-up of the Compose lazy-list path, not O(n) work in the client. It is
recorded here so the earlier number is not mistaken for a scale regression.

These are **debug-build emulator** numbers on a software GPU: useful for before/after on this AVD,
not for release FPS claims. The typing numbers are dominated by the Compose test harness
(semantics sync per keystroke, IME) and are only comparable with each other.

## Merge benchmark (JVM unit test, `ChatMergeTest.benchmarkMerge`)

Per call, 300 iterations after 200 warm-up iterations, on the host JVM:

| Loaded history | Append new message (before -> after) | Page unchanged (before -> after) |
|----------------|--------------------------------------|-----------------------------------|
| 100 | 28.0 us -> 9.4 us | 12.1 us -> 6.6 us |
| 1000 | 109.8 us -> 5.2 us | 108.4 us -> 4.9 us |
| 10000 | 605.4 us -> 29.7 us | 445.5 us -> 4.1 us |

"before" is the pre-change algorithm (`filter` + `distinctBy` + full list equality) reproduced
verbatim in the test; "after" is `mergeLatestPage`.

## Media copy measurement (`MediaCopyTest`)

`Bitmap.copyPixelsFromBuffer` for one 960x540 RGBA frame on the UI thread: **0.37 ms** per copy on
this AVD (200 iterations after warm-up). At ~40 frames/s that is ~1.5% of the UI thread, so the
main-thread copy is documented and not treated as a P2.

## APK artifacts

| Variant | Path | SHA-256 |
|---------|------|---------|
| debug x86_64 | `screenshare/android/kotlin/app/build/outputs/apk/debug/app-x86_64-debug.apk` | `47AA6E92071676E3591ED9B1BCC24407CB6A181BF17BED48E3A70D0D5E9AE137` |
| release x86_64, signed locally with the debug key (never published) | `E:\Temp\opencode\flint-release-x86_64-signed.apk` | `CEF4558FDDC0D2F68AD88995ED13AA2E7547CD226045936F18B261BB72BCE5F2` |

The release APK is signed with the local debug keystore only to install it on the AVD; no release
key was used and nothing was published. Launch on `emulator-5554`: process started, login screen
rendered, no `FATAL`/`AndroidRuntime` (screenshot `E:\Temp\opencode\flint-release-final5.png`).
