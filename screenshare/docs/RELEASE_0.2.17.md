# Flint 0.2.17 — published

Windows x64, Linux/Arch x64 (regular and legacy updater bridge), Android ARM64 / dev.flint / 20217. Runtime source `08189d8180c9311cbba32e3d962862e9e2743c78`; local branch `fix/screen-stream-latency`.

Removed the placeholder painted over a live screen. Receiver stats no longer stall video consumption; each fresh desktop frame is consumed once at 16ms polling. Android downsamples its UI preview before texture readback, retaining original encoder input. No backend, database, capture resolution or bitrate preference change.

Physical Samsung -> Windows decoder passed: 522 frames at 1440x3120; 320 source-clock samples, median 98ms/p95 107ms with deliberately delayed 1500ms stats. Approximate clock alignment uncertainty +/-34ms; GUI/display refresh excluded. See [SCREEN_LATENCY_REPAIR.md](SCREEN_LATENCY_REPAIR.md) for exact acceptance and limits. Production-signed 0.2.17 installed on phone; owned test package removed; account data retained.

Native and Android updater feeds activated. Server and independent public HTTPS readback matched 13 files, sizes and SHA-256. Existing Ed25519/Authenticode/APK identities retained; previous 0.2.16 kept and web-parent ownership restored. Windows build 172.156s, Android native 124.859s, Linux 355.070s, run in parallel. No GitHub CI or source push/merge in this task.

Download: https://ghostdrive.zapto.org/native/downloads/0.2.17/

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
      "environment": "Local Windows / headless Arch container / existing authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.17-evidence/windows-release.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\", \"-NoProfile\", \"-File\", \"I:/orbi chat/.codex/release-0.2.17/package-windows.ps1\"]",
      "environment": "Local Windows / headless Arch container / existing authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.17-evidence/windows-package.json"
    },
    {
      "platform": "Android",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\", \"-NoProfile\", \"-File\", \"screenshare/android/scripts/build-native.ps1\", \"-Sdk\", \"I:/ACLib/.tools/sdk\", \"-TargetDirectory\", \"I:/orbi chat/.codex/updater-server-task/target-android\"]",
      "environment": "Local Windows / headless Arch container / existing authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.17-evidence/android-native.json"
    },
    {
      "platform": "Android",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:/Users/scr/.gradle/wrapper/dists/gradle-8.11.1-bin/bpt9gzteqjrbo1mjrsomdt32c/gradle-8.11.1/bin/gradle.bat\", \"-p\", \"screenshare/android/platform\", \"assembleRelease\", \"--offline\", \"--no-daemon\"]",
      "environment": "Local Windows / headless Arch container / existing authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.17-evidence/android-apk.json"
    },
    {
      "platform": "Android",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\", \"-NoProfile\", \"-File\", \"I:/orbi chat/.codex/release-0.2.17/sign-android.ps1\"]",
      "environment": "Local Windows / headless Arch container / existing authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.17-evidence/android-sign.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"build\", \"--offline\", \"--locked\", \"--workspace\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--bin\", \"orbitchat-update\", \"--bin\", \"orbitchat-release\", \"--release\", \"--timings\"]",
      "environment": "Local Windows / headless Arch container / existing authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.17-evidence/linux-release.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\", \"screenshare/scripts/package-arch.py\", \"--input\", \"screenshare/artifacts/release-0.2.17/arch-runtime\", \"--output\", \"screenshare/artifacts/release-0.2.17/arch-package\"]",
      "environment": "Local Windows / headless Arch container / existing authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.17-evidence/linux-package.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\", \"screenshare/scripts/package-arch.py\", \"--input\", \"screenshare/artifacts/release-0.2.17/arch-runtime\", \"--output\", \"screenshare/artifacts/release-0.2.17/arch-updater-package\", \"--legacy-updater\"]",
      "environment": "Local Windows / headless Arch container / existing authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.17-evidence/linux-bridge-package.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "[\"pwsh\", \"-NoProfile\", \"-File\", \"I:/orbi chat/.codex/release-0.2.17/sign-manifest.ps1\"]",
      "environment": "Local Windows / headless Arch container / existing authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.17-evidence/native-manifest-sign.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "[\"python3\", \"/home/scr/flint-release-0.2.17/protected-publish.py\", \"dry-run\"]",
      "environment": "Local Windows / headless Arch container / existing authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.17-evidence/native-dry-run.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "[\"python3\", \"/home/scr/flint-release-0.2.17/protected-publish.py\", \"activate\"]",
      "environment": "Local Windows / headless Arch container / existing authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.17-evidence/native-activate.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "[\"python3\", \"/home/scr/flint-release-0.2.17/protected-publish.py\", \"extras\"]",
      "environment": "Local Windows / headless Arch container / existing authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.17-evidence/extras-activate.json"
    },
    {
      "platform": "Android",
      "kind": "automated",
      "area": "infrastructure",
      "command": "[\"python3\", \"/home/scr/flint-release-0.2.17/android/publish-android.py\"]",
      "environment": "Local Windows / headless Arch container / existing authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.17-evidence/android-activate.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "[\"python3\", \"/home/scr/flint-release-0.2.17/readback.py\", \"server\"]",
      "environment": "Local Windows / headless Arch container / existing authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.17-evidence/server-readback.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "[\"C:/Python312/python.exe\", \"I:/orbi chat/.codex/release-0.2.17/readback.py\", \"public\"]",
      "environment": "Local Windows / headless Arch container / existing authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.17-evidence/public-readback.json"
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
    "Physical latency ends at Windows decoded-frame availability, not GUI/display refresh. No comparable before/after latency baseline was measured.",
    "No Windows/Linux GUI performance test or microphone/camera test.",
    "No GitHub CI/push/merge or backend deployment; source remains on the local fix branch."
  ]
}
```
