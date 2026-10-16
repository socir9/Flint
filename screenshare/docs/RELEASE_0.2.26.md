# Flint 0.2.26 release preparation

Integration base `7a05f2c962920f86d04981d8827ecc613b142400`, including merged PR #207 and #208. Desktop/helper/authority and Android are version0.2.26; Android code20226. Existing signers, trust and app identities are retained.

The desktop changes include Qt native drops on Linux, account-local encrypted Linux sessions, startup/session fixes, safer Wayland frame dimensions and the merged UI improvements. Android is rebuilt because backend/chat/login/network API code is shared. The Linux builder adds Qt6 dependencies in an isolated derived image from the verified old base, using its repository snapshot (2026-10-11), without changing server-host packages or replacing the previous image.

This source-preparation snapshot records completed Windows/Android checks; Linux and final installer/publication evidence will be added before delivery. Hosted PR208 jobs did not start because of the Actions budget. No hosted CI PASS or physical-device/installed-GUI acceptance is claimed.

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
      "environment": "local-process; production Windows build; no host GUI/media access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.26\\windows-build\\windows-release.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:\\\\Users\\\\scr\\\\AppData\\\\Local\\\\Programs\\\\Python\\\\Python310\\\\python.exe\", \"screenshare/scripts/package-runtime.py\", \"stage-windows\", \"--binary\", \"I:\\\\OrbitChat-cache\\\\windows-target\\\\release\\\\screenshare.exe\", \"--helper\", \"I:\\\\OrbitChat-cache\\\\windows-target\\\\release\\\\orbitchat-update.exe\", \"--output\", \"I:\\\\OrbitChat-cache\\\\reports\\\\flint-0.2.26\\\\windows-runtime\", \"--runtime-directory\", \"I:\\\\OrbitChat-cache\\\\reports\\\\flint-0.2.24\\\\runtime-tools\\\\ffmpeg\\\\bin\"]",
      "environment": "local-process; production Windows build; no host GUI/media access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.26\\windows-stage.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"I:\\\\OrbitChat-cache\\\\reports\\\\flint-0.2.26\\\\windows-runtime\\\\Flint.exe\", \"--verify-ui\"]",
      "environment": "local-process; production Windows build; no host GUI/media access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.26\\windows-ui.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"I:\\\\OrbitChat-cache\\\\reports\\\\flint-0.2.26\\\\windows-runtime\\\\Flint.exe\", \"--verify-media\"]",
      "environment": "local-process; production Windows build; no host GUI/media access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.26\\windows-media.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\", \"-NoProfile\", \"-File\", \"screenshare/scripts/windows-authenticode-sign.ps1\", \"-InputDirectory\", \"I:\\\\OrbitChat-cache\\\\reports\\\\flint-0.2.26\\\\windows-runtime\", \"-PublicTrust\", \"I:\\\\OrbitChat-cache\\\\release-0.2.26\\\\screenshare\\\\update-core\\\\update-trust.json\", \"-Output\", \"I:\\\\OrbitChat-cache\\\\reports\\\\flint-0.2.26\\\\windows-signing.json\"]",
      "environment": "local-process; production Windows build; no host GUI/media access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.26\\windows-sign.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:\\\\Users\\\\scr\\\\AppData\\\\Local\\\\Programs\\\\Python\\\\Python310\\\\python.exe\", \"screenshare/scripts/package-runtime.py\", \"zip-windows\", \"--input\", \"I:\\\\OrbitChat-cache\\\\reports\\\\flint-0.2.26\\\\windows-runtime\", \"--output\", \"I:\\\\OrbitChat-cache\\\\reports\\\\flint-0.2.26\\\\OrbitChat-Rust-0.2.26-native-runtime-windows-x86_64.zip\"]",
      "environment": "local-process; production Windows build; no host GUI/media access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.26\\windows-package.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "screenshare/android/scripts/release-android.ps1 -Version 0.2.26 -VersionCode 20226 -Mode BuildOnly -Sdk I:/ACLib/.tools/sdk -TargetDirectory I:/OrbitChat-cache/android-target -ArtifactDirectory I:/OrbitChat-cache/reports/flint-0.2.26/android -Jobs 4",
      "environment": "Android ARM64 cross-build; existing signer/package; JNI and APK verification",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.26\\android\\report.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "Production Arch build and offscreen Qt native drop/session checks",
      "environment": "Isolated derived Qt6 builder; pinned base and archive snapshot",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "Final Linux receipts pending at this source-preparation snapshot",
      "reason": "Build in progress; final report will be updated before desktop feed publication."
    }
  ],
  "limitations": [
    "Source-preparation snapshot; final release receipts pending.",
    "No physical device or installed GUI upgrade in this release task."
  ]
}
```
