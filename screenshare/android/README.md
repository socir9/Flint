# Flint Android

The only phone application is the Kotlin/Compose project under `kotlin/app`.
It owns the update client, RTC implementations, and Android resources.
The Rust library and headless preview have independent tests and do not produce
a phone APK.

- Production package `dev.flint`, ARM64, Android 9/API 28 or newer.
- Debug package `dev.flint.kotlin`, with ARM64, ARMv7 and x86_64 splits.
- HTTPS updates verify the size, SHA-256, package, version and installed signer.

## Build and test

Use JDK 17, Android SDK 35 and build tools 35.0.0. From the repository root:

```powershell
.\gradlew.bat :compose:app:assembleDebug :compose:app:testDebugUnitTest :compose:app:testReleaseUnitTest
.\gradlew.bat :compose:app:assembleDebugAndroidTest
python .github/scripts/check_android_apks.py
```

## Phone releases

Use the Kotlin/Compose project for the phone updater. The release script builds
the ARM64 split from `kotlin/app` and passes `flintVersionName` and
`flintVersionCode` to Gradle. Check the client identity before signing and again
on the signed package. The legacy Slint APK has the same package and launcher
and must stay out of the phone feed.

The version defaults live in `kotlin/gradle.properties`. Release automation
advances the version name and code beyond the current feed and previous
reservations. The Android release has its own version, independent of Cargo.

## Repeatable local release (PowerShell 7.2+)

```powershell
# Set $Version and $Code to the reserved release values first.
# Read-only preflight; no version edits, key access, build or upload.
.\screenshare\android\scripts\release-android.ps1 -Version $Version -VersionCode $Code -Mode DryRun
# Default: update the Compose version fields, build, align, sign, verify and prepare metadata.
.\screenshare\android\scripts\release-android.ps1 -Version $Version -VersionCode $Code
# Explicit publication only, with immutable releases, CAS and retained previous APK/metadata.
.\screenshare\android\scripts\release-android.ps1 -Version $Version -VersionCode $Code -Mode Publish
```

`VerifyOnly -ApkPath PATH` checks an existing signed APK without rebuilding or
publishing it. All real modes save one aggregate
`artifacts/releases/VERSION/report.json` (including retries and stage seconds).
Re-running BuildOnly/Publish reuses an unchanged, hash-verified APK; a changed
source cannot silently reuse or overwrite an older artifact. Version code advances
once; retries preserve it. Review/commit the generated version edits after release.

Use an up-to-date checkout based on `origin/integration`. Unrelated dirty files
are rejected, not reset/stashed. A retry accepts only its recorded version edits.
Existing SDK/JDK/Gradle are discovered, never installed. Override with `-Sdk`,
`-JavaHome`, `-Gradle`. Gradle reuses its build cache.

Signing uses the existing key and DPAPI credential under
`%LOCALAPPDATA%/OrbitChat/PrivateRelease/android`, never secrets in arguments/logs.
Public signer/SDK/feed policy is in `scripts/release-policy.json`. Publish requires
existing SSH/sudo authorization (`-NonInteractive` fails closed without it), checks
the exact handoff and verifies APK plus both manifests over HTTPS. It does not
touch desktop feeds or backend. Keep the previous immutable release for rollback.
The remote publisher requires Linux libc's `renameat2` (glibc host); unsupported
hosts fail before mutations. It rechecks trusted directories after temporarily
protecting the web parent, then always restores its original owner.

Focused script checks, without emulator or full builds:

```powershell
pwsh -NoProfile -File screenshare/android/scripts/test-release-android.ps1
python -m unittest discover -s screenshare/android/scripts -p test_publish_android.py
```

## Verification and limits

### Release-workflow checks (2026-10-14)

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {"platform":"Windows","kind":"automated","area":"client","command":"pwsh -NoProfile -File screenshare/android/scripts/test-release-android.ps1; python -m unittest discover -s screenshare/android/scripts -p test_publish_android.py","environment":"Windows, PowerShell 7, Python 3; isolated fixtures","result":"PASS","source":"self-reported","artifact":"scripts/test-release-android.ps1; scripts/test_publish_android.py"},
    {"platform":"Windows","kind":"automated","area":"client","command":"release-android.ps1 -Version 0.2.24 -Mode DryRun; release-android.ps1 -Version 0.2.23 -Mode VerifyOnly -ApkPath existing-0.2.23.apk; Sign-AndroidApk then Test-AndroidApk on a local copy","environment":"Existing JDK17, SDK35, NDK27, production signer; no upload","result":"PASS","source":"self-reported","artifact":"ignored artifacts/verify-existing/report.json"},
    {"platform":"Linux","kind":"automated","area":"infrastructure","command":"FLINT_PUBLISH_FIXTURE=1 python -m unittest discover -s /source -p test_publish_android.py","environment":"Isolated local Linux glibc container, root only inside container, no network, read-only source, /tmp and /var/www tmpfs","result":"PASS","source":"self-reported","artifact":"scripts/test_publish_android.py"},
    {"platform":"Linux","kind":"automated","area":"infrastructure","command":"publish-android.py --mode Publish","environment":"Production Linux publisher","result":"NOT RUN","source":"self-reported","artifact":"none - production unchanged","reason":"Optimization only; publication/CAS/rollback exercised on isolated synthetic fixtures, never production"}
  ],
  "limitations":["No new Rust/Gradle build, emulator or production publication; cold ARM64 target cache was absent. End-to-end 7-15 minutes is a target, not a measured result.","Measured DryRun 0.544s; existing APK VerifyOnly 2.390s then 1.332s (verification stage 0.415s/0.417s). Signing and verification also passed on a local copy with the existing signer.","Initial DryRun selected an incomplete SDK; fixed discovery. Initial JNI unit test exposed reserved PowerShell input; renamed it. Initial isolated publication on Alpine lacked libc renameat2; added early capability rejection and ran seven tests on a glibc fixture host (0.023s before extra adversarial cases). All corrected checks passed."]
}
```

See [structured evidence](../../docs/verification/flint-mobile-ui-2026-10-11.md).
Windows/Linux desktop tests and headless mobile layouts acknowledge real process
results. Connected-phone instrumentation checks actual H.264/HEVC/AV1 decoding
with 29KB of synthetic fixtures and protected-session roundtrip/corruption.
Phone testing uses disposable accounts and sanitized evidence only.

Physical camera/screenshare, background calling, sustained high frame rates,
Android encoder interoperability and other device/OS combinations need separate
acceptance. Host microphones/cameras/screens/visible GUIs are not used. Android
cross-compilation on Linux and hosted CI are not run in this milestone.

## 0.2.4 UI polish and visual-only phone preview

The supplied Android layout/assets remain the source of the phone UI. Desktop
fixes are ported without replacing Android spacing, touch panning, drawer, IME
handling or native services: checkbox/focus, message plus/spacing, sticky history,
circular profile pictures/swatches and rounded backgrounds, Settings overlap
and unamplified wheel deltas. Shared authentication retains Android Keystore and
no longer discards the nonsecret restore marker on temporary storage failures.

The old Slint phone preview APK was retired with its Android application
project. Use the Compose debug APK and instrumentation tests described above.
