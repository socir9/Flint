# Flint GUI and Android 0.2.2 — 2026-10-11

Base `integration` fcf3121; supplied `G:\pobrane\flint-gui.zip` SHA256
`b6494d4eb457deac7e86055ee9f7c0ad69e3502bdd6b8363c88a6d51d6bbc2a6`.
Historical duplicate changes are excluded; the original ZIP is retained. The owner
explicitly enabled Android, overriding the earlier deferred roadmap for this task.

Desktop ports the new supplied custom palette editor and persisted theme modes.
Authentication/vault, realtime, history, reactions, verified multi-attachments,
codec policy and signed updater are retained. Android uses the supplied touch
layout/native adapters and the same production Rust auth/chat/profile adapters by
path, with Android Keystore and the supported LiveKit Android 2.29.0 bridge.
No backend, contracts, infra or hosted workflow is changed.

## Optimization and corrections

Before testing: reuse existing Cargo/Gradle/native-WebRTC caches, four jobs,
debug=0/incremental=0, normal-profile tests and no mobile release LTO. Build only
ARM64; share the existing emoji inventory/font, remove unused prototype copies,
keep screenshots opt-in and comparisons in memory. Android fixture clips total
28.6KB. Adding the previously absent SDK35/NDK/ARM64 Rust target is unavoidable;
existing caches, branches/worktrees, release histories and test results remain.

Retained failures include missing palette-editor export, merge-duplicate bindings,
missing Android dependencies, SDK environment setup, preview SVG/image features,
and outdated settings preview coordinates. A headless preview reused one window
for two components; separate windows corrected its Escape test. Layout-only
checks do not authenticate navigation callbacks; those are checked on the phone.

Actual phone review corrected a missing font-based menu icon to SVG, system/IME
insets and mismatched native touch coordinates (explicit edge-to-edge layout),
wide emoji-font ASCII digits to system text fonts, and UTC fallback to the local
Android 24-hour clock. JNI activity references now rebind on resume and only clear
the matching destroyed activity; the previous unconditional clear caused closed
activity feedback and interrupted native services. Fresh sign-in, protected
restart restore, exact peer message readback and native call retry passed.

The first fixture HTTP attempt omitted the existing native Origin; subsequent
attempts established four disposable accounts with approved Origin. Message
seeding required the existing Idempotency-Key header. ADB key synthesis loses
some shifted characters in this NativeActivity backend; alphanumeric fixtures
avoid treating that automation behavior as a successful password check. No
personal account or raw trace is used as test evidence.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "C:/Python312/python.exe screenshare/android/scripts/device-checks.py --adb I:/ACLib/.tools/sdk/platform-tools/adb.exe --output screenshare/artifacts/flint-mobile-0.2.2/android-instrumentation-status.json",
      "environment": "Windows 11 / cached Rust+Gradle / no host display or capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/android-device-final.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "powershell.exe -NoProfile -Command & C:/Users/scr/.gradle/wrapper/dists/gradle-8.11.1-bin/bpt9gzteqjrbo1mjrsomdt32c/gradle-8.11.1/bin/gradle.bat -p screenshare/android/platform --no-daemon :app:assembleRelease :app:assembleReleaseAndroidTest",
      "environment": "Windows 11 / cached Rust+Gradle / no host display or capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/android-gradle-final-1.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "powershell.exe -NoProfile -Command & C:/Users/scr/.gradle/wrapper/dists/gradle-8.11.1-bin/bpt9gzteqjrbo1mjrsomdt32c/gradle-8.11.1/bin/gradle.bat -p screenshare/android/platform --no-daemon :app:assembleRelease :app:assembleReleaseAndroidTest",
      "environment": "Windows 11 / cached Rust+Gradle / no host display or capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/android-gradle-final-2.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "powershell.exe -NoProfile -Command & C:/Users/scr/.gradle/wrapper/dists/gradle-8.11.1-bin/bpt9gzteqjrbo1mjrsomdt32c/gradle-8.11.1/bin/gradle.bat -p screenshare/android/platform --no-daemon :app:assembleRelease :app:assembleReleaseAndroidTest",
      "environment": "Windows 11 / cached Rust+Gradle / no host display or capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/android-gradle-lifecycle-final.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "powershell.exe -NoProfile -Command & C:/Users/scr/.gradle/wrapper/dists/gradle-8.11.1-bin/bpt9gzteqjrbo1mjrsomdt32c/gradle-8.11.1/bin/gradle.bat -p screenshare/android/platform --no-daemon :app:assembleRelease",
      "environment": "Windows 11 / cached Rust+Gradle / no host display or capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/android-gradle-release-1.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "powershell.exe -NoProfile -Command & C:/Users/scr/.gradle/wrapper/dists/gradle-8.11.1-bin/bpt9gzteqjrbo1mjrsomdt32c/gradle-8.11.1/bin/gradle.bat -p screenshare/android/platform --no-daemon :app:assembleReleaseAndroidTest :app:compileReleaseKotlin :app:compileReleaseJavaWithJavac",
      "environment": "Windows 11 / cached Rust+Gradle / no host display or capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/android-gradle-test-build-1.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "powershell.exe -NoProfile -Command & C:/Users/scr/.gradle/wrapper/dists/gradle-8.11.1-bin/bpt9gzteqjrbo1mjrsomdt32c/gradle-8.11.1/bin/gradle.bat -p screenshare/android/platform --no-daemon :app:compileDebugKotlin",
      "environment": "Windows 11 / cached Rust+Gradle / no host display or capture",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/android-kotlin-build-1.json",
      "reason": "Intermediate attempt failed; retained evidence. See corrections below."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "powershell.exe -NoProfile -Command & C:/Users/scr/.gradle/wrapper/dists/gradle-8.11.1-bin/bpt9gzteqjrbo1mjrsomdt32c/gradle-8.11.1/bin/gradle.bat -p screenshare/android/platform --no-daemon :app:compileDebugKotlin :app:compileDebugJavaWithJavac",
      "environment": "Windows 11 / cached Rust+Gradle / no host display or capture",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/android-kotlin-build-2.json",
      "reason": "Intermediate attempt failed; retained evidence. See corrections below."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "powershell.exe -NoProfile -Command & C:/Users/scr/.gradle/wrapper/dists/gradle-8.11.1-bin/bpt9gzteqjrbo1mjrsomdt32c/gradle-8.11.1/bin/gradle.bat -p screenshare/android/platform --no-daemon :app:compileDebugKotlin :app:compileDebugJavaWithJavac",
      "environment": "Windows 11 / cached Rust+Gradle / no host display or capture",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/android-kotlin-build-3.json",
      "reason": "Intermediate attempt failed; retained evidence. See corrections below."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo build --manifest-path screenshare/android/Cargo.toml --target aarch64-linux-android --lib --release",
      "environment": "Windows 11 / cached Rust+Gradle / no host display or capture",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/android-native-build-1.json",
      "reason": "Intermediate attempt failed; retained evidence. See corrections below."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo build --manifest-path screenshare/android/Cargo.toml --target aarch64-linux-android --lib --release",
      "environment": "Windows 11 / cached Rust+Gradle / no host display or capture",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/android-native-build-2.json",
      "reason": "Intermediate attempt failed; retained evidence. See corrections below."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo build --offline --locked --manifest-path screenshare/android/Cargo.toml --target aarch64-linux-android --lib --release",
      "environment": "Windows 11 / cached Rust+Gradle / no host display or capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/android-native-build-3.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -File screenshare/android/scripts/build-native.ps1 -Sdk I:/ACLib/.tools/sdk -TargetDirectory I:/orbi chat/screenshare/target",
      "environment": "Windows 11 / cached Rust+Gradle / no host display or capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/android-native-clock-final.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -File screenshare/android/scripts/build-native.ps1 -Sdk I:/ACLib/.tools/sdk -TargetDirectory I:/orbi chat/screenshare/target",
      "environment": "Windows 11 / cached Rust+Gradle / no host display or capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/android-native-final-2.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -File screenshare/android/scripts/build-native.ps1 -Sdk I:/ACLib/.tools/sdk -TargetDirectory I:/orbi chat/screenshare/target",
      "environment": "Windows 11 / cached Rust+Gradle / no host display or capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/android-native-final-3.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -File screenshare/android/scripts/build-native.ps1 -Sdk I:/ACLib/.tools/sdk -TargetDirectory I:/orbi chat/screenshare/target",
      "environment": "Windows 11 / cached Rust+Gradle / no host display or capture",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/android-native-final.json",
      "reason": "Intermediate attempt failed; retained evidence. See corrections below."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -File screenshare/android/scripts/build-native.ps1 -Sdk I:/ACLib/.tools/sdk -TargetDirectory I:/orbi chat/screenshare/target",
      "environment": "Windows 11 / cached Rust+Gradle / no host display or capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/android-native-frozen.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -File screenshare/android/scripts/build-native.ps1 -Sdk I:/ACLib/.tools/sdk -TargetDirectory I:/orbi chat/screenshare/target",
      "environment": "Windows 11 / cached Rust+Gradle / no host display or capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/android-native-insets-2.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -File screenshare/android/scripts/build-native.ps1 -Sdk I:/ACLib/.tools/sdk -TargetDirectory I:/orbi chat/screenshare/target",
      "environment": "Windows 11 / cached Rust+Gradle / no host display or capture",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/android-native-insets.json",
      "reason": "Intermediate attempt failed; retained evidence. See corrections below."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -File screenshare/android/scripts/build-native.ps1 -Sdk I:/ACLib/.tools/sdk -TargetDirectory I:/orbi chat/screenshare/target",
      "environment": "Windows 11 / cached Rust+Gradle / no host display or capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/android-native-lifecycle-final.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "I:/orbi chat/screenshare/target/debug/examples/call-preview.exe",
      "environment": "Windows 11 / cached Rust+Gradle / no host display or capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/desktop-call-preview.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --offline --locked --workspace --manifest-path screenshare/Cargo.toml --lib --bins --tests --features synthetic-media-tests",
      "environment": "Windows 11 / cached Rust+Gradle / no host display or capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/desktop-final-tests.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo build --offline --locked --manifest-path screenshare/Cargo.toml --example theme-preview --example call-preview --example settings-preview",
      "environment": "Windows 11 / cached Rust+Gradle / no host display or capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/desktop-preview-build.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "I:/orbi chat/screenshare/target/debug/examples/settings-preview.exe",
      "environment": "Windows 11 / cached Rust+Gradle / no host display or capture",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/desktop-settings-preview.json",
      "reason": "Intermediate attempt failed; retained evidence. See corrections below."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "I:/orbi chat/screenshare/target/debug/examples/theme-preview.exe",
      "environment": "Windows 11 / cached Rust+Gradle / no host display or capture",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/desktop-theme-preview.json",
      "reason": "Intermediate attempt failed; retained evidence. See corrections below."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --offline --locked --workspace --manifest-path screenshare/Cargo.toml --lib --bins --features synthetic-media-tests",
      "environment": "Windows 11 / cached Rust+Gradle / no host display or capture",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/desktop-unit-1.json",
      "reason": "Intermediate attempt failed; retained evidence. See corrections below."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --offline --locked --workspace --manifest-path screenshare/Cargo.toml --lib --bins --features synthetic-media-tests",
      "environment": "Windows 11 / cached Rust+Gradle / no host display or capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/desktop-unit-2.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "/build/debug/examples/call-preview",
      "environment": "Arch Linux Docker / reused Cargo+native WebRTC volumes / headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/linux-call-preview.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --offline --locked --manifest-path screenshare/Cargo.toml --bin screenshare",
      "environment": "Arch Linux Docker / reused Cargo+native WebRTC volumes / headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/linux-final-client-unit.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo build --offline --locked --manifest-path screenshare/Cargo.toml --bin screenshare --release",
      "environment": "Arch Linux Docker / reused Cargo+native WebRTC volumes / headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/linux-final-release.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "/build/flint-release-0.2.2/arch-runtime/orbitchat-rust --verify-media",
      "environment": "Arch Linux Docker / reused Cargo+native WebRTC volumes / headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/linux-package-verify-media.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "/build/flint-release-0.2.2/arch-runtime/orbitchat-rust --verify-ui",
      "environment": "Arch Linux Docker / reused Cargo+native WebRTC volumes / headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/linux-package-verify-ui.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo build --offline --locked --manifest-path screenshare/Cargo.toml --example theme-preview --example settings-preview --example call-preview",
      "environment": "Arch Linux Docker / reused Cargo+native WebRTC volumes / headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/linux-preview-build.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo build --offline --locked --workspace --manifest-path screenshare/Cargo.toml --bin screenshare --bin orbitchat-update --bin orbitchat-release --release",
      "environment": "Arch Linux Docker / reused Cargo+native WebRTC volumes / headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/linux-release-build.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "/build/debug/examples/settings-preview",
      "environment": "Arch Linux Docker / reused Cargo+native WebRTC volumes / headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/linux-settings-preview.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "/build/debug/examples/theme-preview",
      "environment": "Arch Linux Docker / reused Cargo+native WebRTC volumes / headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/linux-theme-preview.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --offline --locked --workspace --manifest-path screenshare/Cargo.toml --lib --bins --tests --features synthetic-media-tests",
      "environment": "Arch Linux Docker / reused Cargo+native WebRTC volumes / headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/linux-unit.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo build --offline --manifest-path screenshare/android/preview/Cargo.toml",
      "environment": "Windows 11 / cached Rust+Gradle / no host display or capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/mobile-layout-build-2.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo build --offline --manifest-path screenshare/android/preview/Cargo.toml",
      "environment": "Windows 11 / cached Rust+Gradle / no host display or capture",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/mobile-layout-build.json",
      "reason": "Intermediate attempt failed; retained evidence. See corrections below."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo build --offline --locked --manifest-path screenshare/android/preview/Cargo.toml",
      "environment": "Windows 11 / cached Rust+Gradle / no host display or capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/mobile-layout-final-build.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "I:/orbi chat/screenshare/target/debug/flint-mobile-layout-check.exe",
      "environment": "Windows 11 / cached Rust+Gradle / no host display or capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/mobile-layout-final-run.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "I:/orbi chat/screenshare/target/debug/flint-mobile-layout-check.exe",
      "environment": "Windows 11 / cached Rust+Gradle / no host display or capture",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/mobile-layout-run.json",
      "reason": "Intermediate attempt failed; retained evidence. See corrections below."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo build --offline --locked --manifest-path screenshare/Cargo.toml --example theme-preview --example settings-preview",
      "environment": "Windows 11 / cached Rust+Gradle / no host display or capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/windows-final-preview-build.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "I:/orbi chat/screenshare/target/debug/examples/settings-preview.exe",
      "environment": "Windows 11 / cached Rust+Gradle / no host display or capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/windows-final-settings-preview.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "I:/orbi chat/screenshare/target/debug/examples/theme-preview.exe",
      "environment": "Windows 11 / cached Rust+Gradle / no host display or capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/windows-final-theme-preview.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --offline --locked --manifest-path screenshare/Cargo.toml --bin screenshare",
      "environment": "Windows 11 / cached Rust+Gradle / no host display or capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/windows-final-unit-build.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "screenshare/artifacts/release-0.2.2/windows-runtime/orbitchat.exe --verify-media",
      "environment": "Windows 11 / cached Rust+Gradle / no host display or capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/windows-package-verify-media.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "screenshare/artifacts/release-0.2.2/windows-runtime/orbitchat.exe --verify-ui",
      "environment": "Windows 11 / cached Rust+Gradle / no host display or capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/windows-package-verify-ui.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo build --offline --locked --workspace --manifest-path screenshare/Cargo.toml --bin screenshare --bin orbitchat-update --bin orbitchat-release --release",
      "environment": "Windows 11 / cached Rust+Gradle / no host display or capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/windows-release-build.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo build --offline --locked --manifest-path screenshare/Cargo.toml --bin screenshare --release",
      "environment": "Windows 11 / cached Rust+Gradle / no host display or capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/windows-source-final-release.json"
    },
    {
      "platform": "Other",
      "kind": "manual",
      "area": "integration",
      "command": "USB adb: install signed dev.flint APK; log in with disposable account; open Meetings; receive seeded peer message; type finalphonecheck; tap the visible send-button center; confirm exact content at peer API; force-stop/relaunch and restore session; start call; accept from disposable realtime peer; grant microphone Only this time; redial; observe native connected duration/microphone indicator; mute/hang up; verify own call ended at backend.",
      "environment": "Samsung SM-S938B / Android17 API37 / arm64-v8a / Windows ADB / production HTTPS backend",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/phone-acceptance.json"
    },
    {
      "platform": "Other",
      "kind": "automated",
      "area": "integration",
      "command": "C:/Python312/python.exe screenshare/android/scripts/device-checks.py --adb I:/ACLib/.tools/sdk/platform-tools/adb.exe --output screenshare/artifacts/flint-mobile-0.2.2/android-instrumentation-status.json",
      "environment": "Signed companion APK on Samsung SM-S938B, Android17/API37, ARM64; fixture assets total 28619 bytes",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/android-instrumentation-status.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "GitHub Actions / hosted CI",
      "environment": "GitHub",
      "result": "SKIPPED",
      "source": "self-reported",
      "artifact": "none - owner requested skip",
      "reason": "Explicit user instruction to ignore GitHub Actions/CI."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "bash screenshare/android/scripts/build-apk.sh",
      "environment": "Linux Android cross-build",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none - not run",
      "reason": "Android cross-build was performed on Windows and installed on the actual ARM64 phone; Linux desktop coverage passed."
    },
    {
      "platform": "Other",
      "kind": "manual",
      "area": "integration",
      "command": "Physical camera/screenshare, second media receiver, background calling, sustained high-FPS encoder/network stress",
      "environment": "Android physical media and independent internet peers",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none - not run",
      "reason": "This acceptance covers actual codec decoding, SDK join/microphone consent and hangup; it does not establish those broader capabilities."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "C:/Python312/python.exe I:/orbi chat/.codex/flint-mobile-task/sign-manifest.py (protected key on stdin; orbitchat-release manifest then verify-manifest)",
      "environment": "Windows11 release authority; Authenticode-signed native Windows ZIP and actual unprivileged-makepkg Arch artifact; existing Ed25519 trust",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-mobile-ui-evidence/release-digests.json; windows-authenticode-final.json"
    }
  ],
  "limitations": [
    "PR text is self-reported; committed local-process manifests derive PASS/FAIL from child exit status, not hosted CI.",
    "Android instrumentation parser checks OK (5 tests), not merely adb exit 0.",
    "One tested phone/OS; ARM64 APK minSdk28; no x86/iOS APK.",
    "Native join/microphone publication has no second media receiver or recorded microphone-content evidence.",
    "Physical camera/screenshare/background/high-FPS/encoder interoperability and independent internet media remain unverified.",
    "Four disposable production users were created; all traffic and evidence are synthetic. Existing users/data were not touched.",
    "Android framework instrumentation temporarily interrupted remembered sign-in during intermediate testing; fresh protected login and force-stop restore passed after lifecycle correction.",
    "The desktop legacy executable/package/profile/update identities remain compatible."
  ]
}
```

## Packaging and delivery

Version 0.2.2; legacy desktop names remain `orbitchat`, `ScreenShare`,
`orbitchat-update` and `orbitchat-rust`. Android package is `dev.flint`, ARM64,
versionCode20202, Android9/API28 minimum. Private Android release key and DPAPI
credential stay outside Git; APK v3 signer is preserved for updates. Android
backup/cleartext are disabled. HTTPS update downloads validate size/hash and the
installed package signer before Android asks for installation.

Desktop publication uses the existing signed two-platform manifest/CAS publisher,
retaining rollback releases. Android uses a separate immutable HTTPS release path.
Actual publication readback is recorded after PR merge, not claimed here in advance.
