# Flint0.2.29 release

Integration base `7bd9e65a62dcd60c99e91658830a337912280cc4` includes merged PR216. Release source input `01c17b960999fc8f865aabb68bd05caadebff3ac` repairs its broken shared attachment-picker closure/registration, keeping worker and completion timer inside the handler and registering the file/media callbacks afterward. Native client/helper/authority0.2.29, Arch pkgrel21; Android0.2.29/code20229.

Includes Android drawer swipe gestures, collapsed conversation chips, narrow chat/media sizing, media/file picker controls,32MiB video preload policy and bounded thumbnail/polling work from PR216. These are delivered in the production APK; real-phone gesture/performance acceptance is NOT RUN.

Production Windows/Linux/Android builds,20 Windows and20 Linux shared-chat regressions, native Qt drop test, headless UI/media and archive verification passed. Signed Windows ZIP/installer, Arch regular/updater bridge, Linux tar.gz, signed Android ARM64 APK and both manifests are published with the existing trust identities.

Both updater feeds advertise0.2.29. All13 public HTTPS objects match local size/SHA256. Previous0.2.28 helpers download0.2.29 on Windows and Linux, including Linux rollback staging. Native rollback0.2.28 and Android rollback0.2.27 retained. Web-parent ownership restored; production backend deployment unchanged and readiness HTTP200.

Downloads: https://ghostdrive.zapto.org/native/downloads/0.2.29/ . Local artifacts/receipts: `I:/OrbitChat-cache/reports/flint-0.2.29`. Native metadata SHA256 `c7c9f7011012d542aff08964a9f7935d1e984ba9b49bac52a46fa0d5f6624c50`; Android metadata SHA256 `1e4106168001da177bc9e722514ecdc479433184567d467c686792a0b7e7e09a`. All three platforms share the same source commit; only release evidence follows the runtime inputs.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\", \"I:/OrbitChat-cache/reports/flint-0.2.29/verify-android.py\"]",
      "environment": "Local headless process; existing production trust/caches; no actual host GUI, microphone/camera/screen capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.29\\android-public-readback.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\", \"screenshare/scripts/build-windows-installer.py\", \"--package\", \"I:/OrbitChat-cache/reports/flint-0.2.29/OrbitChat-Rust-0.2.29-native-runtime-windows-x86_64.zip\", \"--public-trust\", \"screenshare/update-core/update-trust.json\", \"--authority-tool\", \"I:/OrbitChat-cache/windows-target/release/orbitchat-release.exe\", \"--output\", \"screenshare/artifacts/release-0.2.29-installer\", \"--source-sha\", \"01c17b960999fc8f865aabb68bd05caadebff3ac\"]",
      "environment": "Local headless process; existing production trust/caches; no actual host GUI, microphone/camera/screen capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.29\\installer-build.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"docker\", \"run\", \"--name\", \"flint-0.2.29-updater-download-v2\", \"--user\", \"10001:10001\", \"-v\", \"/home/scr/flint-release-0.2.29:/input:ro\", \"-v\", \"/home/scr/flint-release-0.2.28/output/arch-runtime:/old:ro\", \"sha256:3fc066b6ef426a888cf7ef104b1c2bd080248f702e4b55301604c56ff63aba5e\", \"bash\", \"/input/check-old-linux-helper.sh\"]",
      "environment": "Local headless process; existing production trust/caches; no actual host GUI, microphone/camera/screen capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.29\\linux-old-helper-download-v2.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"docker\", \"run\", \"--name\", \"flint-0.2.29-updater-download\", \"--user\", \"10001:10001\", \"-v\", \"/home/scr/flint-release-0.2.29:/input:ro\", \"-v\", \"/home/scr/flint-release-0.2.27/output/arch-runtime:/old:ro\", \"sha256:3fc066b6ef426a888cf7ef104b1c2bd080248f702e4b55301604c56ff63aba5e\", \"bash\", \"/input/check-old-linux-helper.sh\"]",
      "environment": "Local headless process; existing production trust/caches; no actual host GUI, microphone/camera/screen capture",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.29\\linux-old-helper-download.json",
      "reason": "Process exited 1; retained, including failures preceding fixes."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"rustfmt\", \"--check\", \"--edition\", \"2021\", \"screenshare/src/chat.rs\"]",
      "environment": "Local headless process; existing production trust/caches; no actual host GUI, microphone/camera/screen capture",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.29\\pr216-parse-before.json",
      "reason": "Process exited 1; retained, including failures preceding fixes."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\", \"I:/OrbitChat-cache/reports/flint-0.2.29/verify-publication.py\"]",
      "environment": "Local headless process; existing production trust/caches; no actual host GUI, microphone/camera/screen capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.29\\public-readback.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"I:\\\\OrbitChat-cache\\\\reports\\\\flint-0.2.29\\\\windows-runtime\\\\Flint.exe\", \"--verify-media\"]",
      "environment": "Local headless process; existing production trust/caches; no actual host GUI, microphone/camera/screen capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.29\\windows-media.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"I:\\\\OrbitChat-cache\\\\reports\\\\flint-0.2.28\\\\windows-runtime\\\\orbitchat-update.exe\", \"download\", \"C:\\\\Users\\\\scr\\\\AppData\\\\Local\\\\OrbitChat\\\\PrivateValidation\\\\flint-0.2.29-updater-check\", \"0.2.28\"]",
      "environment": "Local headless process; existing production trust/caches; no actual host GUI, microphone/camera/screen capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.29\\windows-old-helper-download.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:\\\\Users\\\\scr\\\\AppData\\\\Local\\\\Programs\\\\Python\\\\Python310\\\\python.exe\", \"screenshare/scripts/package-runtime.py\", \"zip-windows\", \"--input\", \"I:\\\\OrbitChat-cache\\\\reports\\\\flint-0.2.29\\\\windows-runtime\", \"--output\", \"I:\\\\OrbitChat-cache\\\\reports\\\\flint-0.2.29\\\\OrbitChat-Rust-0.2.29-native-runtime-windows-x86_64.zip\"]",
      "environment": "Local headless process; existing production trust/caches; no actual host GUI, microphone/camera/screen capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.29\\windows-package.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\", \"-NoProfile\", \"-File\", \"screenshare/scripts/windows-authenticode-sign.ps1\", \"-InputDirectory\", \"I:\\\\OrbitChat-cache\\\\reports\\\\flint-0.2.29\\\\windows-runtime\", \"-PublicTrust\", \"I:\\\\OrbitChat-cache\\\\release-0.2.29\\\\screenshare\\\\update-core\\\\update-trust.json\", \"-Output\", \"I:\\\\OrbitChat-cache\\\\reports\\\\flint-0.2.29\\\\windows-signing.json\"]",
      "environment": "Local headless process; existing production trust/caches; no actual host GUI, microphone/camera/screen capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.29\\windows-sign.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:\\\\Users\\\\scr\\\\AppData\\\\Local\\\\Programs\\\\Python\\\\Python310\\\\python.exe\", \"screenshare/scripts/package-runtime.py\", \"stage-windows\", \"--binary\", \"I:\\\\OrbitChat-cache\\\\windows-target\\\\release\\\\screenshare.exe\", \"--helper\", \"I:\\\\OrbitChat-cache\\\\windows-target\\\\release\\\\orbitchat-update.exe\", \"--output\", \"I:\\\\OrbitChat-cache\\\\reports\\\\flint-0.2.29\\\\windows-runtime\", \"--runtime-directory\", \"I:\\\\OrbitChat-cache\\\\reports\\\\flint-0.2.24\\\\runtime-tools\\\\ffmpeg\\\\bin\"]",
      "environment": "Local headless process; existing production trust/caches; no actual host GUI, microphone/camera/screen capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.29\\windows-stage.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"I:\\\\OrbitChat-cache\\\\reports\\\\flint-0.2.29\\\\windows-runtime\\\\Flint.exe\", \"--verify-ui\"]",
      "environment": "Local headless process; existing production trust/caches; no actual host GUI, microphone/camera/screen capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.29\\windows-ui.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"build\", \"--locked\", \"--release\", \"--workspace\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--bin\", \"orbitchat-update\", \"--bin\", \"orbitchat-release\"]",
      "environment": "Local headless process; existing production trust/caches; no actual host GUI, microphone/camera/screen capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.29\\windows-build\\windows-release.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"chat::tests::\", \"--\", \"--nocapture\"]",
      "environment": "Local headless process; existing production trust/caches; no actual host GUI, microphone/camera/screen capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.29\\windows-checks\\pr216-fixed-chat.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"orbitchat-update-core\", \"--test\", \"archive\"]",
      "environment": "Local headless process; existing production trust/caches; no actual host GUI, microphone/camera/screen capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.29\\linux-evidence\\linux-archive.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"chat::tests::\", \"--\", \"--nocapture\"]",
      "environment": "Local headless process; existing production trust/caches; no actual host GUI, microphone/camera/screen capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.29\\linux-evidence\\linux-chat-tests.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/build/release/screenshare\", \"--verify-media\"]",
      "environment": "Local headless process; existing production trust/caches; no actual host GUI, microphone/camera/screen capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.29\\linux-evidence\\linux-media.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--test\", \"native_file_drop\", \"--\", \"--ignored\", \"--nocapture\"]",
      "environment": "Local headless process; existing production trust/caches; no actual host GUI, microphone/camera/screen capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.29\\linux-evidence\\linux-native-drop.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\", \"screenshare/scripts/package-arch.py\", \"--input\", \"/output/arch-runtime\", \"--output\", \"/output/arch-package\"]",
      "environment": "Local headless process; existing production trust/caches; no actual host GUI, microphone/camera/screen capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.29\\linux-evidence\\linux-package.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"build\", \"--locked\", \"--release\", \"--workspace\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--bin\", \"orbitchat-update\", \"--bin\", \"orbitchat-release\"]",
      "environment": "Local headless process; existing production trust/caches; no actual host GUI, microphone/camera/screen capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.29\\linux-evidence\\linux-release.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\", \"screenshare/scripts/package-runtime.py\", \"stage-arch\", \"--binary\", \"/build/release/screenshare\", \"--helper\", \"/build/release/orbitchat-update\", \"--output\", \"/output/arch-runtime\"]",
      "environment": "Local headless process; existing production trust/caches; no actual host GUI, microphone/camera/screen capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.29\\linux-evidence\\linux-stage.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/build/release/screenshare\", \"--verify-ui\"]",
      "environment": "Local headless process; existing production trust/caches; no actual host GUI, microphone/camera/screen capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.29\\linux-evidence\\linux-ui.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\", \"screenshare/scripts/package-arch.py\", \"--input\", \"/output/arch-runtime\", \"--output\", \"/output/arch-updater-package\", \"--legacy-updater\"]",
      "environment": "Local headless process; existing production trust/caches; no actual host GUI, microphone/camera/screen capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.29\\linux-evidence\\linux-updater-package.json"
    },
    {
      "platform": "Other",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -File screenshare/android/scripts/release-android.ps1 -Version 0.2.29 -VersionCode 20229 -Mode BuildOnly -Sdk I:/ACLib/.tools/sdk -JavaHome C:/Program Files/Java/jdk-17 -TargetDirectory I:/OrbitChat-cache/android-target -Jobs 4 -ArtifactDirectory I:/OrbitChat-cache/reports/flint-0.2.29/android -NonInteractive",
      "environment": "Windows ARM64 Android cross-build; existing SDK35/NDK27/JDK17/Gradle; unchanged production APK signer",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.29\\android\\report.json"
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "visual",
      "command": "Native GUI drag/drop and installed-client update/restart",
      "environment": "Not executed",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Release used headless fixtures; no installed app restart or actual desktop automation."
    },
    {
      "platform": "Other",
      "kind": "manual",
      "area": "visual",
      "command": "Android installation, real-phone drawer gestures and scrolling/performance",
      "environment": "Not executed",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Built and verified production APK/JNI/signature; no device interaction or physical media capture."
    }
  ],
  "limitations": [
    "PR216 was already merged into integration. Its source failed parsing due to misplaced attachment-picker closure/registration; this release fixes it. The parse FAIL receipt/log is retained;20 Windows and20 Linux chat regressions pass after the fix. Windows focused tests preceded metadata-only version stamping; runtime source is unchanged apart from version metadata.",
    "Initial Linux old-helper test mounted0.2.27 while asserting0.2.28 and stopped before download; original runner, FAIL receipt/log retained. Correct0.2.28 mount passes candidate download and rollback staging.",
    "PR216 and PR217 source checks did not execute due to the GitHub Actions budget; annotations inspected. Local evidence is not hosted CI.",
    "Native rollback0.2.28 and Android rollback0.2.27 retained. APK signer/package/ABI and native Ed25519/Windows publisher identities unchanged. Backend deployment unchanged; public readiness HTTP200."
  ]
}
```
