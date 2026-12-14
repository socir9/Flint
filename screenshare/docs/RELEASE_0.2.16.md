# Flint 0.2.16 — published

Windows x64, Linux/Arch x64 (regular package and legacy updater bridge), Android ARM64 / dev.flint / versionCode 20216. Runtime source `a8a3545dc3120a8b2d179732035f075576b9c63a` on `fix/android-screen-and-fullscreen-fit`.

Windows now accepts full portrait phone frames within the same 4K pixel budget. Android local preview uses the actual published screen track, with aspect/rotation preserved. Fullscreen message video fits the available viewport proportionally, while explicit 1:1 remains available. Added bounded first-frame/rejection diagnostics. No original media, backend or database change.

Physical Samsung -> production Windows decoder: 182 frames at 1440x3120, 117 color buckets; local preview/JUnit passed. Headless frame bounds and fullscreen/zoom checks passed; the initial static-fixture failure is preserved in [SCREEN_FULLSCREEN_REPAIR.md](SCREEN_FULLSCREEN_REPAIR.md). Final signed 0.2.16 installed on the phone without removing account data; test package removed.

Both updater feeds activated; signatures/identities retained. Server and independent public HTTPS readback matched 13 files, sizes and SHA-256. Previous 0.2.15 retained and web parent ownership restored. Builds ran in parallel: Windows 155.313 s, Android native 118.078 s, Linux 358.469 s. No GitHub CI/push/merge or fresh Windows/Linux GUI inspection.

Download: https://ghostdrive.zapto.org/native/downloads/0.2.16/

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
      "environment": "Local Windows / headless Arch container / authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.16-evidence/windows-release.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\", \"-NoProfile\", \"-File\", \"I:/orbi chat/.codex/release-0.2.16/package-windows.ps1\"]",
      "environment": "Local Windows / headless Arch container / authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.16-evidence/windows-package.json"
    },
    {
      "platform": "Android",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\", \"-NoProfile\", \"-File\", \"screenshare/android/scripts/build-native.ps1\", \"-Sdk\", \"I:/ACLib/.tools/sdk\", \"-TargetDirectory\", \"I:/orbi chat/.codex/updater-server-task/target-android\"]",
      "environment": "Local Windows / headless Arch container / authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.16-evidence/android-native.json"
    },
    {
      "platform": "Android",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:/Users/scr/.gradle/wrapper/dists/gradle-8.11.1-bin/bpt9gzteqjrbo1mjrsomdt32c/gradle-8.11.1/bin/gradle.bat\", \"-p\", \"screenshare/android/platform\", \"assembleRelease\", \"--offline\", \"--no-daemon\"]",
      "environment": "Local Windows / headless Arch container / authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.16-evidence/android-apk.json"
    },
    {
      "platform": "Android",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\", \"-NoProfile\", \"-File\", \"I:/orbi chat/.codex/release-0.2.16/sign-android.ps1\"]",
      "environment": "Local Windows / headless Arch container / authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.16-evidence/android-sign.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"build\", \"--offline\", \"--locked\", \"--workspace\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--bin\", \"orbitchat-update\", \"--bin\", \"orbitchat-release\", \"--release\", \"--timings\"]",
      "environment": "Local Windows / headless Arch container / authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.16-evidence/linux-release.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\", \"screenshare/scripts/package-arch.py\", \"--input\", \"screenshare/artifacts/release-0.2.16/arch-runtime\", \"--output\", \"screenshare/artifacts/release-0.2.16/arch-package\"]",
      "environment": "Local Windows / headless Arch container / authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.16-evidence/linux-package.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\", \"screenshare/scripts/package-arch.py\", \"--input\", \"screenshare/artifacts/release-0.2.16/arch-runtime\", \"--output\", \"screenshare/artifacts/release-0.2.16/arch-updater-package\", \"--legacy-updater\"]",
      "environment": "Local Windows / headless Arch container / authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.16-evidence/linux-bridge-package.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "[\"pwsh\", \"-NoProfile\", \"-File\", \"I:/orbi chat/.codex/release-0.2.16/sign-manifest.ps1\"]",
      "environment": "Local Windows / headless Arch container / authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.16-evidence/native-manifest-sign.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "[\"python3\", \"/home/scr/flint-release-0.2.16/protected-publish.py\", \"dry-run\"]",
      "environment": "Local Windows / headless Arch container / authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.16-evidence/native-dry-run.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "[\"python3\", \"/home/scr/flint-release-0.2.16/protected-publish.py\", \"activate\"]",
      "environment": "Local Windows / headless Arch container / authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.16-evidence/native-activate.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "[\"python3\", \"/home/scr/flint-release-0.2.16/protected-publish.py\", \"extras\"]",
      "environment": "Local Windows / headless Arch container / authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.16-evidence/extras-activate.json"
    },
    {
      "platform": "Android",
      "kind": "automated",
      "area": "infrastructure",
      "command": "[\"python3\", \"/home/scr/flint-release-0.2.16/android/publish-android.py\"]",
      "environment": "Local Windows / headless Arch container / authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.16-evidence/android-activate.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "[\"python3\", \"/home/scr/flint-release-0.2.16/readback.py\", \"server\"]",
      "environment": "Local Windows / headless Arch container / authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.16-evidence/server-readback.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "[\"C:/Python312/python.exe\", \"I:/orbi chat/.codex/release-0.2.16/readback.py\", \"public\"]",
      "environment": "Local Windows / headless Arch container / authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.16-evidence/public-readback.json"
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
    "Physical acceptance uses production screen capture and decode in a disposable screen-only room, not the real-contact call UI.",
    "Windows/Linux GUI not inspected in this task. No microphone/camera test or backend deployment.",
    "Source remains on the local fix branch; no GitHub CI or merge was invoked."
  ]
}
```
