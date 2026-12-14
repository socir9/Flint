# Android reference alignment — 2026-10-12

Branch: integration; base d157d53e338a5d947578feb5e5021b735c667efb.
Archive SHA256: b6494d4eb457deac7e86055ee9f7c0ad69e3502bdd6b8363c88a6d51d6bbc2a6.
Attached README/START-HERE content was treated as reference material, not user instructions.

The integration client already contained the supplied Android screens and 144 identical reference assets. Restore the ZIP's `You` label for own messages. Reserve the profile pill area and scroll drawer destinations on short screens: at 844x390 the old Updates target opened Profile. Keep normal phone layout, colors/fonts/assets and real production adapters.

The mobile preview now exercises opening/closing navigation, selecting every destination including the current page, outside dismissal, all pages/login/register and four sizes. The parity runner accepts `--android-only` so phone work does not require unrelated desktop comparisons. Linux build-apk.sh supplies ANDROID_NDK for Slint/Skia.

Final outcomes: 60/60 exact reference render comparisons PASS; mobile navigation PASS; ARM64 production native library PASS; formatting/shell syntax/reference assets PASS. Full build-apk.sh FAIL at Gradle dependency resolution (JitPack HTTP403). No fresh APK or device acceptance is claimed.

Screenshots are headless renders with synthetic data: [Home](android-reference-evidence-2026-10-12/phone-home.png), [Meetings](android-reference-evidence-2026-10-12/phone-chat.png), [Settings](android-reference-evidence-2026-10-12/phone-settings.png), [Profile](android-reference-evidence-2026-10-12/phone-profile.png). Source hashes and full logs are beside the local-process manifests.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "[\"docker\",\"exec\",\"-e\",\"CARGO_HOME=/workspace/work/cargo\",\"-e\",\"CARGO_TARGET_DIR=/workspace/work/target\",\"flint-android-check\",\"cargo\",\"run\",\"--locked\",\"--manifest-path\",\"/workspace/OrbitChat/screenshare/android/preview/Cargo.toml\"]",
      "environment": "Linux x64 cloud; headless Docker rust:slim@sha256:2752b332db73fdbb7dc576f06c82ed1f312005784ef913d7e04a28f5f55dc581; Rust 1.99.0 / Slint 1.18.1; no host GUI or media",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/android-reference-evidence-2026-10-12/mobile-navigation-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"docker\",\"exec\",\"-e\",\"CURL_CA_BUNDLE=/run/ca.pem\",\"-e\",\"ANDROID_NDK=/workspace/work/android-sdk/ndk/27.2.12479018\",\"-e\",\"ANDROID_JAR=/workspace/work/android-sdk/platforms/android-35/android.jar\",\"-e\",\"CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=/workspace/work/android-sdk/ndk/27.2.12479018/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android28-clang\",\"-e\",\"CC_aarch64_linux_android=/workspace/work/android-sdk/ndk/27.2.12479018/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android28-clang\",\"-e\",\"AR_aarch64_linux_android=/workspace/work/android-sdk/ndk/27.2.12479018/toolchains/llvm/prebuilt/linux-x86_64/bin/llvm-ar\",\"flint-android-check\",\"cargo\",\"rustc\",\"--offline\",\"--locked\",\"--manifest-path\",\"/workspace/OrbitChat/screenshare/android/Cargo.toml\",\"--target\",\"aarch64-linux-android\",\"--release\",\"--lib\",\"--\",\"-C\",\"link-arg=-Wl,-z,max-page-size=16384\"]",
      "environment": "Linux x64 cloud; headless Docker rust:slim@sha256:2752b332db73fdbb7dc576f06c82ed1f312005784ef913d7e04a28f5f55dc581; Rust 1.99.0 / Slint 1.18.1; no host GUI or media; Android SDK35 / NDK27.2.12479018 / JDK21 / Gradle8.11.1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/android-reference-evidence-2026-10-12/android-native-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "[\"docker\",\"exec\",\"-e\",\"CARGO_HOME=/workspace/work/cargo\",\"-e\",\"CARGO_TARGET_DIR=/workspace/work/target\",\"-e\",\"FLINT_REFERENCE_ROOT=/workspace/work/flint-gui\",\"-e\",\"FLINT_PARITY_ARTIFACTS=/workspace/work/parity-current\",\"flint-android-check\",\"cargo\",\"run\",\"--locked\",\"--manifest-path\",\"/workspace/OrbitChat/screenshare/tests/flint-parity/Cargo.toml\",\"--\",\"--android-only\"]",
      "environment": "Linux x64 cloud; headless Docker rust:slim@sha256:2752b332db73fdbb7dc576f06c82ed1f312005784ef913d7e04a28f5f55dc581; Rust 1.99.0 / Slint 1.18.1; no host GUI or media",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/android-reference-evidence-2026-10-12/parity-current.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"docker\",\"exec\",\"-e\",\"CURL_CA_BUNDLE=/run/ca.pem\",\"-e\",\"GRADLE_USER_HOME=/workspace/work/gradle-home\",\"flint-android-check\",\"bash\",\"-c\",\"export PATH=\\\"/workspace/work/gradle-8.11.1/bin:$PATH\\\"; bash /workspace/OrbitChat/screenshare/android/scripts/build-apk.sh\"]",
      "environment": "Linux x64 cloud; headless Docker rust:slim@sha256:2752b332db73fdbb7dc576f06c82ed1f312005784ef913d7e04a28f5f55dc581; Rust 1.99.0 / Slint 1.18.1; no host GUI or media; Android SDK35 / NDK27.2.12479018 / JDK21 / Gradle8.11.1",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/android-reference-evidence-2026-10-12/android-apk.json",
      "reason": "Native Rust compilation and library staging succeeded; Gradle :app:checkReleaseAarMetadata failed because policy denies jitpack.io (HTTP403), required by LiveKit audioswitch at pinned commit 039a35aefab7747c557242fa216c9ea11743b604. No APK produced."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"bash\",\"-c\",\"git diff --check && bash -n screenshare/android/scripts/build-apk.sh && docker exec flint-android-check cargo fmt --manifest-path /workspace/OrbitChat/screenshare/android/preview/Cargo.toml -- --check && docker exec flint-android-check cargo fmt --manifest-path /workspace/OrbitChat/screenshare/tests/flint-parity/Cargo.toml -- --check && python3 screenshare/scripts/check-flint-reference.py /workspace/attachments/a001cf8e-6c85-46d3-829b-428b66af3602/flint-gui.zip\"]",
      "environment": "Linux x64 cloud; headless Docker rust:slim@sha256:2752b332db73fdbb7dc576f06c82ed1f312005784ef913d7e04a28f5f55dc581; Rust 1.99.0 / Slint 1.18.1; no host GUI or media",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/android-reference-evidence-2026-10-12/source-checks.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "docker exec -e CARGO_HOME=/workspace/work/cargo -e CARGO_TARGET_DIR=/workspace/work/target -e FLINT_REFERENCE_ROOT=/workspace/work/flint-gui -e FLINT_PARITY_ARTIFACTS=/workspace/work/parity flint-android-check cargo run --locked --manifest-path /workspace/OrbitChat/screenshare/tests/flint-parity/Cargo.toml -- --android-only",
      "environment": "Linux x64 cloud; headless Docker rust:slim@sha256:2752b332db73fdbb7dc576f06c82ed1f312005784ef913d7e04a28f5f55dc581; Rust 1.99.0 / Slint 1.18.1; no host GUI or media",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/android-reference-evidence-2026-10-12/parity-baseline.log",
      "reason": "Before chat fix: 193 different pixels at 390x844 Meetings (own author label). Final 60 comparisons passed."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "docker exec -e CARGO_HOME=/workspace/work/cargo -e CARGO_TARGET_DIR=/workspace/work/target flint-android-check cargo run --locked --manifest-path /workspace/OrbitChat/screenshare/android/preview/Cargo.toml",
      "environment": "Linux x64 cloud; headless Docker rust:slim@sha256:2752b332db73fdbb7dc576f06c82ed1f312005784ef913d7e04a28f5f55dc581; Rust 1.99.0 / Slint 1.18.1; no host GUI or media",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/android-reference-evidence-2026-10-12/mobile-navigation.log",
      "reason": "Before drawer fix: landscape Updates tap opened Profile (page 3 instead of 4). Final navigation passed all four sizes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo rustc --locked --manifest-path /workspace/OrbitChat/screenshare/android/Cargo.toml --target aarch64-linux-android --release --lib -- -C link-arg=-Wl,-z,max-page-size=16384",
      "environment": "Linux x64 cloud; headless Docker rust:slim@sha256:2752b332db73fdbb7dc576f06c82ed1f312005784ef913d7e04a28f5f55dc581; Rust 1.99.0 / Slint 1.18.1; no host GUI or media",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/android-reference-evidence-2026-10-12/android-native.log",
      "reason": "Initial cross-build lacked ANDROID_NDK; fixed in build-apk.sh. Fresh image also needed Python/curl/libclang before final success."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "Windows native build and desktop suites",
      "environment": "Not available/run in this task",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none \u2014 not run",
      "reason": "Linux-only worker; Android-only changes. No Windows runtime or desktop regression run."
    },
    {
      "platform": "Other",
      "kind": "automated",
      "area": "client",
      "command": "adb install -r app-release.apk; adb shell am instrument -w -r dev.flint.test/android.test.InstrumentationTestRunner",
      "environment": "Not available/run in this task",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none \u2014 not run",
      "reason": "adb devices -l returned no devices; no emulator/KVM. APK packaging blocked. No phone installation, launch, codecs, account, keyboard, permissions or media acceptance."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "GitHub Actions and production backend acceptance",
      "environment": "Not available/run in this task",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none \u2014 not run",
      "reason": "Not run in this task. Local build/renderer results do not establish hosted CI or real-account/chat/call behavior."
    }
  ],
  "limitations": [
    "60 screenshots match the supplied software-rendered reference exactly; this does not claim Qt/device pixel parity. Drawer overflow was intentionally fixed and is covered by separate interaction checks, not reference snapshots.",
    "Phone portrait 390x844, small 360x780, landscape 844x390 and tablet 800x1200 are logical test sizes. Touch targets use synthetic pointer events; scrolling is verified through synthetic scroll events.",
    "Native ARM64 library compiled and linked; llvm-readelf confirms AArch64 and four LOAD alignments of 0x4000. Complete APK is blocked by JitPack policy; Java/Kotlin compilation and device operation are not verified.",
    "Google Maven used its allowed official dl.google.com endpoint through the inherited proxy with the session CA. No blocked JitPack fetch was bypassed or dependency replaced.",
    "Machine JSON records derive results from subprocess exit status and are local-process evidence, not hosted CI. Initial environment setup needed pkg-config/fontconfig, NDK, Python/curl/libclang and session Java trust.",
    "Existing production backend/session/JNI/media contracts and package version 0.2.4 remain unchanged. No publication, signing, installation, data changes or release-key access."
  ]
}
```
