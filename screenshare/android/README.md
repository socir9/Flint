# Flint Android 0.2.4

Phone layout and native document/audio/media adapters come from the supplied
2026-10-11 `flint-gui.zip`. The owner explicitly enabled Android for this milestone.
Production authentication, session epochs, realtime chat, history, reactions,
verified attachments and direct-call signaling share the existing desktop Rust
adapters by path. This is not the supplied demo backend.

- `dev.flint`, ARM64, Android 9/API28 or newer; versionCode 20209 (0.2.9).
- Fixed HTTPS OrbitChat endpoint and production contracts; no server edits.
- Remembered cookies encrypted with a non-exportable Android Keystore AES key;
  no raw credentials in preferences or Android backups.
- Native LiveKit Android 2.29.0 bridge; microphone/camera and MediaProjection
  remain Android consent flows. Only accepted, locally requested calls join media.
- Native document pickers and streaming save, media playback and bounded previews.
- Default Dark/Light and supplied custom palettes, mobile drawer/Back, system/IME
  insets, cached emoji SVGs, local 24-hour HH:MM labels and system text fonts.
- HTTPS APK updates verify size/hash, package/version and the installed signer
  before handing installation to Android. No signing keys are checked in.

## Phone releases

Use the Kotlin/Compose project for the phone updater. The release script builds
the ARM64 split from `kotlin/app` and passes `flintVersionName` and
`flintVersionCode` to Gradle. Check the client identity before signing and again
on the signed package. The legacy Slint APK has the same package and launcher
and must stay out of the phone feed.

## Legacy Slint development build

Install Rust `aarch64-linux-android`, JDK17, Android SDK35/build tools35,
NDK27.2.12479018 and Gradle8.11.1. Reuse SDK/Cargo/Gradle caches. Four Cargo jobs,
no debug symbols/incremental copies, one ARM64 ABI and no release LTO limit storage.
Windows, from repository root:

```powershell
$env:JAVA_HOME = 'C:/Program Files/Java/jdk-17'
pwsh -NoProfile -File screenshare/android/scripts/build-native.ps1 -Sdk YOUR_SDK -TargetDirectory YOUR_EXISTING_CARGO_TARGET
# local.properties is ignored; set sdk.dir to the installed SDK.
gradle -p screenshare/android/platform --no-daemon :app:assembleRelease :app:assembleReleaseAndroidTest
```

The output is an unsigned release APK. Align with `zipalign -P 16`, sign with the
existing private Android release key and verify with `apksigner` before updating.
Release key/DPAPI material stays outside the repository. Preserve that signer for
future `adb install -r`/Android updates; keep user data.

## Repeatable local release (PowerShell 7.2+)

```powershell
# Read-only preflight; no version edits, key access, build or upload.
.\screenshare\android\scripts\release-android.ps1 -Version 0.2.24 -Mode DryRun
# Default: update the three version files, build, align, sign, verify and prepare metadata.
.\screenshare\android\scripts\release-android.ps1 -Version 0.2.24
# Explicit publication only, with immutable releases, CAS and retained previous APK/metadata.
.\screenshare\android\scripts\release-android.ps1 -Version 0.2.24 -Mode Publish
```

`VerifyOnly -ApkPath PATH` checks an existing signed APK without rebuilding or
publishing it. All real modes save one aggregate
`artifacts/releases/VERSION/report.json` (including retries and stage seconds).
Re-running BuildOnly/Publish reuses an unchanged, hash-verified APK; a changed
source cannot silently reuse or overwrite an older artifact. Version code advances
once; retries preserve it. Review/commit the generated version edits after release.

Use an up-to-date checkout based on `origin/integration`. Unrelated dirty files
are rejected, not reset/stashed. A retry accepts only its recorded version edits.
Existing SDK/NDK/JDK/Gradle are discovered, never installed. Override with `-Sdk`,
`-JavaHome`, `-Gradle`. Native output uses `FLINT_ANDROID_TARGET_DIR` or
`CARGO_TARGET_DIR`, then the existing legacy cache, otherwise the main checkout's
ignored `screenshare/android/target` (stable across worktrees). No cache cleanup.
Jobs respect `-Jobs`/`CARGO_BUILD_JOBS`, otherwise CPU/free-memory capped at eight.
Production compiler flags remain unchanged; Gradle reuses daemon/build caches.

Signing uses the existing key and DPAPI credential under
`%LOCALAPPDATA%/OrbitChat/PrivateRelease/android`, never secrets in arguments/logs.
Public signer/SDK/feed policy is in `scripts/release-policy.json`. Publish requires
existing SSH/sudo authorization (`-NonInteractive` fails closed without it), checks
the exact handoff and verifies APK plus both manifests over HTTPS. It does not
touch desktop feeds or backend. Keep the previous immutable release for rollback.
The remote publisher requires Linux libc's `renameat2` (glibc host); unsupported
hosts fail before mutations. It rechecks trusted directories after temporarily
protecting the web parent, then always restores its original owner.

JNI provenance compares Cargo output with Gradle input, then **Gradle's stripped
output** with the APK entry. Raw and stripped hashes intentionally may differ.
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

Production uses `build-native.ps1` without `-UiPreview`, then `assembleRelease`.
The final signed dev.flint APK remains connected to the real backend.

To inspect the same UI on a phone without touching its real account or sending
messages, build the separate visual fixture:

```powershell
pwsh -NoProfile -File screenshare/android/scripts/build-native.ps1 -Sdk I:/ACLib/.tools/sdk -TargetDirectory YOUR_EXISTING_CARGO_TARGET -UiPreview
gradle -p screenshare/android/platform --offline --no-daemon :app:assembleUiPreview
adb install -r screenshare/android/platform/app/build/outputs/apk/uiPreview/app-uiPreview.apk
adb shell am start -n dev.flint.preview/dev.flint.FlintActivity
```

The compile-time ui-preview feature does not create a production Hub and refuses
to run under a package other than dev.flint.preview. Its JNI source set, private
files and provider identity are separate from dev.flint. Demo login/message data
exist only in this fixture; production does not include the feature. Remove only
this newly installed preview package after visual inspection.

No codec/media/instrumentation suite is required for this visual workflow. The
actual task evidence records compilation, phone screenshots/actions and APK
signature/version checks, with Windows/Linux/phone coverage and limits.
