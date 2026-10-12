# Flint Android 0.2.4

Phone layout and native document/audio/media adapters come from the supplied
2026-10-11 `flint-gui.zip`. The owner explicitly enabled Android for this milestone.
Production authentication, session epochs, realtime chat, history, reactions,
verified attachments and direct-call signaling share the existing desktop Rust
adapters by path. This is not the supplied demo backend.

- `dev.flint`, ARM64, Android 9/API28 or newer; versionCode 20208 (0.2.8).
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

## Build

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

## Verification and limits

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
