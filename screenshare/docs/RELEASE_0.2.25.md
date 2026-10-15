# Flint 0.2.25 release preparation

Integration base: `092be724d55667f999ee869242dd6a2696e0c0f3` after merging PR #204 (verified Windows owner aliases/canonical shortcuts) and #205 (responsive desktop/Android Settings and non-overlapping sound cards). Application/helper/authority versions are 0.2.25; Android versionCode is 20225. Existing Ed25519 trust, Windows publisher and Android signer/package remain unchanged.

UI source validation from the merged PR remains valid: seven actual Slint viewport sizes and default mobile touch navigation passed. This release additionally rebuilt production Windows, Arch and Android native binaries and verified package identities. Signed installer, metadata activation and full public-readback receipts are retained in the external release directory after this source-preparation commit.

The first Android package was rejected before publication because automatic versionCode increment from integration's 20223 selected already-published 20224. The publisher safely rejected reuse. Native source/version and built .so bytes were unchanged; Gradle/signing were repeated with code20225, and both JNI chain and final APK identity/signer were reverified. Initial artifacts and rejection are retained; none replaced published 0.2.24 artifacts.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"build\", \"--locked\", \"--release\", \"--workspace\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--bin\", \"orbitchat-update\", \"--bin\", \"orbitchat-release\"]",
      "environment": "local-process; existing Windows/isolated Arch caches; no visible GUI or physical media/device access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.25\\windows-build\\windows-release.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:\\\\Users\\\\scr\\\\AppData\\\\Local\\\\Programs\\\\Python\\\\Python310\\\\python.exe\", \"screenshare/scripts/package-runtime.py\", \"stage-windows\", \"--binary\", \"I:\\\\OrbitChat-cache\\\\windows-target\\\\release\\\\screenshare.exe\", \"--helper\", \"I:\\\\OrbitChat-cache\\\\windows-target\\\\release\\\\orbitchat-update.exe\", \"--output\", \"I:\\\\OrbitChat-cache\\\\reports\\\\flint-0.2.25\\\\windows-runtime\", \"--runtime-directory\", \"I:\\\\OrbitChat-cache\\\\reports\\\\flint-0.2.24\\\\runtime-tools\\\\ffmpeg\\\\bin\"]",
      "environment": "local-process; existing Windows/isolated Arch caches; no visible GUI or physical media/device access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.25\\windows-stage.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"I:\\\\OrbitChat-cache\\\\reports\\\\flint-0.2.25\\\\windows-runtime\\\\Flint.exe\", \"--verify-ui\"]",
      "environment": "local-process; existing Windows/isolated Arch caches; no visible GUI or physical media/device access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.25\\windows-ui.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"I:\\\\OrbitChat-cache\\\\reports\\\\flint-0.2.25\\\\windows-runtime\\\\Flint.exe\", \"--verify-media\"]",
      "environment": "local-process; existing Windows/isolated Arch caches; no visible GUI or physical media/device access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.25\\windows-media.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\", \"-NoProfile\", \"-File\", \"screenshare/scripts/windows-authenticode-sign.ps1\", \"-InputDirectory\", \"I:\\\\OrbitChat-cache\\\\reports\\\\flint-0.2.25\\\\windows-runtime\", \"-PublicTrust\", \"I:\\\\OrbitChat-cache\\\\release-0.2.25\\\\screenshare\\\\update-core\\\\update-trust.json\", \"-Output\", \"I:\\\\OrbitChat-cache\\\\reports\\\\flint-0.2.25\\\\windows-signing.json\"]",
      "environment": "local-process; existing Windows/isolated Arch caches; no visible GUI or physical media/device access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.25\\windows-sign.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:\\\\Users\\\\scr\\\\AppData\\\\Local\\\\Programs\\\\Python\\\\Python310\\\\python.exe\", \"screenshare/scripts/package-runtime.py\", \"zip-windows\", \"--input\", \"I:\\\\OrbitChat-cache\\\\reports\\\\flint-0.2.25\\\\windows-runtime\", \"--output\", \"I:\\\\OrbitChat-cache\\\\reports\\\\flint-0.2.25\\\\OrbitChat-Rust-0.2.25-native-runtime-windows-x86_64.zip\"]",
      "environment": "local-process; existing Windows/isolated Arch caches; no visible GUI or physical media/device access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.25\\windows-package.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\", \"-NoProfile\", \"-File\", \"I:\\\\OrbitChat-cache\\\\reports\\\\flint-0.2.25\\\\repack-android.ps1\"]",
      "environment": "local-process; existing Windows/isolated Arch caches; no visible GUI or physical media/device access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.25\\android-repack.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"build\", \"--offline\", \"--locked\", \"--release\", \"--workspace\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--bin\", \"orbitchat-update\", \"--bin\", \"orbitchat-release\"]",
      "environment": "local-process; existing Windows/isolated Arch caches; no visible GUI or physical media/device access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.25\\linux-evidence\\linux-release.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/build/release/screenshare\", \"--verify-ui\"]",
      "environment": "local-process; existing Windows/isolated Arch caches; no visible GUI or physical media/device access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.25\\linux-evidence\\linux-ui.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/build/release/screenshare\", \"--verify-media\"]",
      "environment": "local-process; existing Windows/isolated Arch caches; no visible GUI or physical media/device access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.25\\linux-evidence\\linux-media.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\", \"screenshare/scripts/package-runtime.py\", \"stage-arch\", \"--binary\", \"/build/release/screenshare\", \"--helper\", \"/build/release/orbitchat-update\", \"--output\", \"/output/arch-runtime\"]",
      "environment": "local-process; existing Windows/isolated Arch caches; no visible GUI or physical media/device access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.25\\linux-evidence\\linux-stage.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\", \"screenshare/scripts/package-arch.py\", \"--input\", \"/output/arch-runtime\", \"--output\", \"/output/arch-package\"]",
      "environment": "local-process; existing Windows/isolated Arch caches; no visible GUI or physical media/device access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.25\\linux-evidence\\linux-package.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\", \"screenshare/scripts/package-arch.py\", \"--input\", \"/output/arch-runtime\", \"--output\", \"/output/arch-updater-package\", \"--legacy-updater\"]",
      "environment": "local-process; existing Windows/isolated Arch caches; no visible GUI or physical media/device access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.25\\linux-evidence\\linux-updater-package.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "screenshare/android/scripts/release-android.ps1 -Version 0.2.25 -Mode BuildOnly; metadata-only Gradle repackage with versionCode 20225; -Mode VerifyOnly",
      "environment": "Android ARM64; current SDK35/NDK27.2/JDK17; same APK signer and package; JNI hash chain verified",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.25\\android\\report.json; I:\\OrbitChat-cache\\reports\\flint-0.2.25\\android-v2\\report.json; I:\\OrbitChat-cache\\reports\\flint-0.2.25\\android-v2\\native-reuse.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "GitHub Actions required checks for PR #204 and #205",
      "environment": "GitHub hosted runners",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "https://github.com/socir9/OrbitChat/pull/204; https://github.com/socir9/OrbitChat/pull/205",
      "reason": "Actions budget prevented jobs from starting. User explicitly requested merge/publish after this blocked-CI status was disclosed; merged normally, without force push or main changes."
    }
  ],
  "limitations": [
    "Local-process results are not hosted CI.",
    "No installed GUI upgrade or physical Android/device test in this release build.",
    "Metadata/installer/publication/readback steps have separate final external receipts."
  ]
}
```
