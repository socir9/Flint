# Flint0.2.27 release

Integration base `63d16b479b7b8ea28c0deaacee5c20cf93d6cfaa`, including merged PR210,211,212. Release source preparation: `7f83bc7e7ec562584eada0d7035657a368884fa9`. Desktop/client/helper/authority0.2.27; Android0.2.27/code20227. This adds version metadata only to the fetched client source; existing trust, Windows publisher, Android signer/package and profile identities are preserved.

Includes the merged GPU/audio and Codex corrections, message menus, shared wheel behavior, Flint launcher/icon changes, bounded media decoding/protocol policy and updater archive corrections. Windows ZIP and signed installer, Arch regular/updater bridge packages19, Linux tar.gz and Android ARM64 APK are published. Both feeds advertise0.2.27; previous0.2.26 artifacts and rollback metadata remain available.

Linux uses the pinned Qt6 builder `sha256:3fc066b6ef426a888cf7ef104b1c2bd080248f702e4b55301604c56ff63aba5e`, Rust1.99.0/Qt6.12.0. Native Qt drop, UI/media/layout, library, archive and packaging checks passed. The loader check found Qt6Widgets and no missing libraries. No host packages, capture devices or display sockets were mounted.

Native Ed25519 metadata, APK and installer use their existing signing identities. Previous0.2.26 helpers downloaded0.2.27 on Windows and Linux without installing/restarting a client; Linux also staged the retained rollback package. All13 public HTTPS files match local size and SHA256. Backend readiness returned HTTP200; production backend deployment is unchanged.

Downloads: https://ghostdrive.zapto.org/native/downloads/0.2.27/ . Local files/receipts: `I:\OrbitChat-cache\reports\flint-0.2.27` (`artifact-inventory.json`, `https-readback.json`, `publication-activate.json`, `android-publication.json`). The source/archive hashes and separate Android build source are in public `SOURCE.json`. Final report-only changes do not require rebuilding unchanged runtime inputs.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\", \"screenshare/scripts/build-windows-installer.py\", \"--package\", \"I:/OrbitChat-cache/reports/flint-0.2.27/OrbitChat-Rust-0.2.27-native-runtime-windows-x86_64.zip\", \"--public-trust\", \"screenshare/update-core/update-trust.json\", \"--authority-tool\", \"I:/OrbitChat-cache/windows-target/release/orbitchat-release.exe\", \"--output\", \"screenshare/artifacts/release-0.2.27-installer\", \"--source-sha\", \"7f83bc7e7ec562584eada0d7035657a368884fa9\"]",
      "environment": "Local process; release/headless checks, no host GUI/camera/microphone access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.27\\installer-build.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"build\", \"--locked\", \"--release\", \"--workspace\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--bin\", \"orbitchat-update\", \"--bin\", \"orbitchat-release\"]",
      "environment": "Local process; release/headless checks, no host GUI/camera/microphone access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.27\\windows-build\\windows-release.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"orbitchat-update-core\", \"--test\", \"archive\"]",
      "environment": "Local process; release/headless checks, no host GUI/camera/microphone access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.27\\windows-checks\\windows-archive.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--test\", \"settings_scroll\", \"--test\", \"chat-history-scroll\", \"--test\", \"ui_layout\"]",
      "environment": "Local process; release/headless checks, no host GUI/camera/microphone access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.27\\windows-checks\\windows-layout.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--lib\"]",
      "environment": "Local process; release/headless checks, no host GUI/camera/microphone access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.27\\windows-checks\\windows-library.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"media::tests::\"]",
      "environment": "Local process; release/headless checks, no host GUI/camera/microphone access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.27\\windows-checks\\windows-media-tests.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"I:\\\\OrbitChat-cache\\\\reports\\\\flint-0.2.27\\\\windows-runtime\\\\Flint.exe\", \"--verify-media\"]",
      "environment": "Local process; release/headless checks, no host GUI/camera/microphone access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.27\\windows-media.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"I:\\\\OrbitChat-cache\\\\reports\\\\flint-0.2.26\\\\windows-runtime\\\\orbitchat-update.exe\", \"download\", \"C:\\\\Users\\\\scr\\\\AppData\\\\Local\\\\OrbitChat\\\\PrivateValidation\\\\flint-0.2.27-updater-check\", \"0.2.26\"]",
      "environment": "Local process; release/headless checks, no host GUI/camera/microphone access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.27\\windows-old-helper-download.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:\\\\Users\\\\scr\\\\AppData\\\\Local\\\\Programs\\\\Python\\\\Python310\\\\python.exe\", \"screenshare/scripts/package-runtime.py\", \"zip-windows\", \"--input\", \"I:\\\\OrbitChat-cache\\\\reports\\\\flint-0.2.27\\\\windows-runtime\", \"--output\", \"I:\\\\OrbitChat-cache\\\\reports\\\\flint-0.2.27\\\\OrbitChat-Rust-0.2.27-native-runtime-windows-x86_64.zip\"]",
      "environment": "Local process; release/headless checks, no host GUI/camera/microphone access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.27\\windows-package.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\", \"-NoProfile\", \"-File\", \"screenshare/scripts/windows-authenticode-sign.ps1\", \"-InputDirectory\", \"I:\\\\OrbitChat-cache\\\\reports\\\\flint-0.2.27\\\\windows-runtime\", \"-PublicTrust\", \"I:\\\\OrbitChat-cache\\\\release-0.2.27\\\\screenshare\\\\update-core\\\\update-trust.json\", \"-Output\", \"I:\\\\OrbitChat-cache\\\\reports\\\\flint-0.2.27\\\\windows-signing.json\"]",
      "environment": "Local process; release/headless checks, no host GUI/camera/microphone access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.27\\windows-sign.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:\\\\Users\\\\scr\\\\AppData\\\\Local\\\\Programs\\\\Python\\\\Python310\\\\python.exe\", \"screenshare/scripts/package-runtime.py\", \"stage-windows\", \"--binary\", \"I:\\\\OrbitChat-cache\\\\windows-target\\\\release\\\\screenshare.exe\", \"--helper\", \"I:\\\\OrbitChat-cache\\\\windows-target\\\\release\\\\orbitchat-update.exe\", \"--output\", \"I:\\\\OrbitChat-cache\\\\reports\\\\flint-0.2.27\\\\windows-runtime\", \"--runtime-directory\", \"I:\\\\OrbitChat-cache\\\\reports\\\\flint-0.2.24\\\\runtime-tools\\\\ffmpeg\\\\bin\"]",
      "environment": "Local process; release/headless checks, no host GUI/camera/microphone access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.27\\windows-stage.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"I:\\\\OrbitChat-cache\\\\reports\\\\flint-0.2.27\\\\windows-runtime\\\\Flint.exe\", \"--verify-ui\"]",
      "environment": "Local process; release/headless checks, no host GUI/camera/microphone access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.27\\windows-ui.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"orbitchat-update-core\", \"--test\", \"archive\"]",
      "environment": "Pinned unprivileged Qt6 Arch container; offscreen/dummy inputs, no host display or devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.27\\linux-evidence\\linux-archive.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--lib\"]",
      "environment": "Pinned unprivileged Qt6 Arch container; offscreen/dummy inputs, no host display or devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.27\\linux-evidence\\linux-library.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"media::tests::\"]",
      "environment": "Pinned unprivileged Qt6 Arch container; offscreen/dummy inputs, no host display or devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.27\\linux-evidence\\linux-media-tests-dummy.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"media::tests::\"]",
      "environment": "Initial Linux recorder environment lacked SDL dummy output; no host devices mounted",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.27\\linux-evidence\\linux-media-tests.json",
      "reason": "FFplay had no synthetic audio sink. The corrected environment matches the standard headless runner; linux-media-tests-dummy.json passed."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/build/release/screenshare\", \"--verify-media\"]",
      "environment": "Pinned unprivileged Qt6 Arch container; offscreen/dummy inputs, no host display or devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.27\\linux-evidence\\linux-media.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--test\", \"native_file_drop\", \"--\", \"--ignored\", \"--nocapture\"]",
      "environment": "Pinned unprivileged Qt6 Arch container; offscreen/dummy inputs, no host display or devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.27\\linux-evidence\\linux-native-drop.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\", \"screenshare/scripts/package-arch.py\", \"--input\", \"/output/arch-runtime\", \"--output\", \"/output/arch-package\"]",
      "environment": "Pinned unprivileged Qt6 Arch container; offscreen/dummy inputs, no host display or devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.27\\linux-evidence\\linux-package.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\", \"-m\", \"unittest\", \"discover\", \"-s\", \"screenshare/scripts\", \"-p\", \"test_package_arch.py\"]",
      "environment": "Pinned unprivileged Qt6 Arch container; offscreen/dummy inputs, no host display or devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.27\\linux-evidence\\linux-packaging-tests.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"build\", \"--locked\", \"--release\", \"--workspace\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--bin\", \"orbitchat-update\", \"--bin\", \"orbitchat-release\"]",
      "environment": "Pinned unprivileged Qt6 Arch container; offscreen/dummy inputs, no host display or devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.27\\linux-evidence\\linux-release.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--test\", \"remember_me\", \"--test\", \"settings_scroll\", \"--test\", \"ui_layout\", \"--test\", \"chat-history-scroll\"]",
      "environment": "Pinned unprivileged Qt6 Arch container; offscreen/dummy inputs, no host display or devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.27\\linux-evidence\\linux-session.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\", \"screenshare/scripts/package-runtime.py\", \"stage-arch\", \"--binary\", \"/build/release/screenshare\", \"--helper\", \"/build/release/orbitchat-update\", \"--output\", \"/output/arch-runtime\"]",
      "environment": "Pinned unprivileged Qt6 Arch container; offscreen/dummy inputs, no host display or devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.27\\linux-evidence\\linux-stage.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/build/release/screenshare\", \"--verify-ui\"]",
      "environment": "Pinned unprivileged Qt6 Arch container; offscreen/dummy inputs, no host display or devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.27\\linux-evidence\\linux-ui.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\", \"screenshare/scripts/package-arch.py\", \"--input\", \"/output/arch-runtime\", \"--output\", \"/output/arch-updater-package\", \"--legacy-updater\"]",
      "environment": "Pinned unprivileged Qt6 Arch container; offscreen/dummy inputs, no host display or devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.27\\linux-evidence\\linux-updater-package.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "screenshare/android/scripts/release-android.ps1 -Version 0.2.27 -VersionCode 20227 -Mode BuildOnly -Sdk I:/ACLib/.tools/sdk -TargetDirectory I:/OrbitChat-cache/android-target -ArtifactDirectory I:/OrbitChat-cache/reports/flint-0.2.27/android -Jobs 4",
      "environment": "Android ARM64 cross-build; Rust/Gradle/JNI chain/sign/verify PASS; BuildOnly publication skips were completed separately",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.27\\android\\report.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "python I:/OrbitChat-cache/reports/flint-0.2.27/verify-publication.py",
      "environment": "Independent public HTTPS hash/size readback:13 files; backend readiness HTTP200",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.27\\https-readback.json"
    }
  ],
  "limitations": [
    "Hosted CI did not execute because of the Actions budget; verified source PR212 annotation. Local receipts are not hosted CI.",
    "No installed GUI upgrade or physical Android installation, live user microphone/camera/screen capture, real compositor sharing, or fresh GPU performance acceptance. Unchanged GPU/media review evidence is retained separately.",
    "The first Linux launcher failed before Cargo because of CRLF line endings; linux-launch-failure-state.json and linux-launch-crlf.log retain the failure. The LF-only second launcher built production binaries; its initial media test failed because the direct recorder environment lacked SDL dummy output. The third launcher completed the remaining checks and packaging with the standard dummy environment. Both failures are retained; no runtime source change or production rebuild was needed.",
    "Android BuildOnly report skips Publish/HTTPS by design; separate android-publication.json and HTTPS readback prove those later actions.",
    "Backend source changes from integration were fetched locally; this client release does not deploy the backend. Existing backend readiness was checked independently."
  ]
}
```
