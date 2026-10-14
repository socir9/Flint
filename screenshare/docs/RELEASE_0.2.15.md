# Flint 0.2.15 — published

Windows x64, Linux/Arch x64 (regular package and legacy updater bridge), Android ARM64 / `dev.flint` / versionCode 20215. Runtime source `8ba49aaf0744cdd1a7a857e863507ac43c7f5a2e`, based on latest integration `ba171a8` plus retained client fixes, including point-anchored image zoom and Android touch-focus outline repair.

Both native and Android updater manifests now offer 0.2.15. Existing Authenticode, Ed25519 and APK identities retained. Server and independent public HTTPS readback matched all 13 files, their sizes and SHA-256. Previous 0.2.14 packages/manifests retained; web parent ownership restored. No backend/database deployment.

Download: https://ghostdrive.zapto.org/native/downloads/0.2.15/

Builds ran in parallel: Windows 194.735 s, Android native 139.266 s, Linux 336.729 s. Local phone acceptance and headless zoom regression: [ANDROID_POINT_ZOOM.md](ANDROID_POINT_ZOOM.md).

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"build\", \"--offline\", \"--locked\", \"--workspace\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--bin\", \"orbitchat-update\", \"--bin\", \"orbitchat-release\", \"--release\", \"--timings\"]",
      "environment": "Local Windows or headless Arch container; existing authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.15-evidence/windows-release-aligned.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\", \"-NoProfile\", \"-File\", \"I:/orbi chat/.codex/release-0.2.15/package-windows.ps1\"]",
      "environment": "Local Windows or headless Arch container; existing authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.15-evidence/windows-package.json"
    },
    {
      "platform": "Android",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\", \"-NoProfile\", \"-File\", \"screenshare/android/scripts/build-native.ps1\", \"-Sdk\", \"I:/ACLib/.tools/sdk\", \"-TargetDirectory\", \"I:/orbi chat/.codex/updater-server-task/target-android\"]",
      "environment": "Local Windows or headless Arch container; existing authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.15-evidence/android-native.json"
    },
    {
      "platform": "Android",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:/Users/scr/.gradle/wrapper/dists/gradle-8.11.1-bin/bpt9gzteqjrbo1mjrsomdt32c/gradle-8.11.1/bin/gradle.bat\", \"-p\", \"screenshare/android/platform\", \"assembleRelease\", \"--offline\", \"--no-daemon\"]",
      "environment": "Local Windows or headless Arch container; existing authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.15-evidence/android-apk.json"
    },
    {
      "platform": "Android",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\", \"-NoProfile\", \"-File\", \"I:/orbi chat/.codex/release-0.2.15/sign-android.ps1\"]",
      "environment": "Local Windows or headless Arch container; existing authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.15-evidence/android-sign.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"build\", \"--offline\", \"--locked\", \"--workspace\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--bin\", \"orbitchat-update\", \"--bin\", \"orbitchat-release\", \"--release\", \"--timings\"]",
      "environment": "Local Windows or headless Arch container; existing authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.15-evidence/linux-release.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\", \"screenshare/scripts/package-arch.py\", \"--input\", \"screenshare/artifacts/release-0.2.15/arch-runtime\", \"--output\", \"screenshare/artifacts/release-0.2.15/arch-package\"]",
      "environment": "Local Windows or headless Arch container; existing authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.15-evidence/linux-package.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\", \"screenshare/scripts/package-arch.py\", \"--input\", \"screenshare/artifacts/release-0.2.15/arch-runtime\", \"--output\", \"screenshare/artifacts/release-0.2.15/arch-updater-package\", \"--legacy-updater\"]",
      "environment": "Local Windows or headless Arch container; existing authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.15-evidence/linux-bridge-package.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "[\"pwsh\", \"-NoProfile\", \"-File\", \"I:/orbi chat/.codex/release-0.2.15/sign-manifest.ps1\"]",
      "environment": "Local Windows or headless Arch container; existing authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.15-evidence/native-manifest-sign.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "[\"python3\", \"/home/scr/flint-release-0.2.15/protected-publish.py\", \"dry-run\"]",
      "environment": "Local Windows or headless Arch container; existing authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.15-evidence/native-dry-run.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "[\"python3\", \"/home/scr/flint-release-0.2.15/protected-publish.py\", \"activate\"]",
      "environment": "Local Windows or headless Arch container; existing authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.15-evidence/native-activate.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "[\"python3\", \"/home/scr/flint-release-0.2.15/protected-publish.py\", \"extras\"]",
      "environment": "Local Windows or headless Arch container; existing authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.15-evidence/extras-activate.json"
    },
    {
      "platform": "Android",
      "kind": "automated",
      "area": "infrastructure",
      "command": "[\"python3\", \"/home/scr/flint-release-0.2.15/android/publish-android.py\"]",
      "environment": "Local Windows or headless Arch container; existing authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.15-evidence/android-activate.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "[\"python3\", \"/home/scr/flint-release-0.2.15/readback.py\", \"server\"]",
      "environment": "Local Windows or headless Arch container; existing authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.15-evidence/server-readback.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "[\"C:/Python312/python.exe\", \"I:/orbi chat/.codex/release-0.2.15/readback.py\", \"public\"]",
      "environment": "Local Windows or headless Arch container; existing authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.15-evidence/public-readback.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "[\"cargo\", \"build\", \"--offline\", \"--locked\", \"--workspace\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--bin\", \"orbitchat-update\", \"--bin\", \"orbitchat-release\", \"--release\", \"--timings\"]",
      "environment": "Initial release preparation",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "release-0.2.15-evidence/windows-release.json",
      "reason": "Corrected helper lock version or CRLF shell arguments before final successful build. No failed/old package was published."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "[\"cargo\", \"build\", \"--offline\", \"--locked\", \"--workspace\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--bin\", \"orbitchat-update\", \"--bin\", \"orbitchat-release\\r\", \"--release\", \"--timings\"]",
      "environment": "Initial release preparation",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "release-0.2.15-evidence/failed-linux-linux-release.json",
      "reason": "Corrected helper lock version or CRLF shell arguments before final successful build. No failed/old package was published."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "[\"python\", \"screenshare/scripts/package-arch.py\", \"--input\", \"screenshare/artifacts/release-0.2.15/arch-runtime\", \"--output\", \"screenshare/artifacts/release-0.2.15/arch-package\\r\"]",
      "environment": "Initial release preparation",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "release-0.2.15-evidence/failed-linux-linux-package.json",
      "reason": "Corrected helper lock version or CRLF shell arguments before final successful build. No failed/old package was published."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "[\"python\", \"screenshare/scripts/package-arch.py\", \"--input\", \"screenshare/artifacts/release-0.2.15/arch-runtime\", \"--output\", \"screenshare/artifacts/release-0.2.15/arch-updater-package\", \"--legacy-updater\\r\"]",
      "environment": "Initial release preparation",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "release-0.2.15-evidence/failed-linux-linux-bridge-package.json",
      "reason": "Corrected helper lock version or CRLF shell arguments before final successful build. No failed/old package was published."
    },
    {
      "platform": "GitHub",
      "kind": "automated",
      "area": "infrastructure",
      "command": "NOT RUN: GitHub CI",
      "environment": "GitHub",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "User instruction"
    }
  ],
  "limitations": [
    "GitHub CI NOT RUN by instruction; no GitHub push or merge in this release task. Runtime source is the local release branch, containing latest integration ba171a8 plus preserved client fixes.",
    "No new physical-device or desktop/Linux GUI test in this publication task. Phone acceptance for the same runtime behavior precedes version-only changes; see ANDROID_POINT_ZOOM.md.",
    "First container could not write its new source mount; corrected ownership only in the task source directory. Subsequent CRLF shell attempt failed; failed receipts retained. Initial old-version staging used a malformed CR-suffixed directory and was never published.",
    "Backend, database and running services unchanged; no migration deployed."
  ]
}
```
