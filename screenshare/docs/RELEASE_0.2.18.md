# Flint 0.2.18 — published

Windows x64, Linux/Arch x64 (regular plus legacy updater bridge), Android ARM64 / dev.flint / 20218. Runtime source `b0ea99eecfb4e1678b74151c492ed009604ba45a`. Local branch `fix/android-video-codecs-color-stability`; no source push/PR merge in this task.

Corrected desktop RGB/alpha memory order, released per-frame JNI local references and moved Android video presentation to bounded latest-frame GPU workers with explicit hardware-first codec factories. Physical phone evidence and remaining limits: [ANDROID_VIDEO_REPAIR.md](ANDROID_VIDEO_REPAIR.md).

Physical Samsung H264 receiver: 59 FPS at 1280x720, c2.qti.avc.decoder, 758 JNI reads without retained heap growth. Physical Samsung whole-screen capture to Windows: RGB/gray passed, 610 frames at 1440x3120, clock p95 113 ms / maximum gap 100 ms. Approximate clock alignment +/-33 ms; excludes desktop GUI display latency. No universal FPS claim.

Native and separate Android updater feeds activated. Public HTTPS readback matched 13 files by size and SHA256; previous 0.2.17 retained; web-parent ownership restored. Existing Ed25519, Authenticode and APK signer identities preserved. Production signed 0.2.18 installed on phone, owned test APK removed; account data retained. Production APK contains no private test assets. No backend or database change. No GitHub CI, real microphone/camera test or Linux/Windows visible GUI test.

Download: https://ghostdrive.zapto.org/native/downloads/0.2.18/

Readback file inventories: [public HTTPS](release-0.2.18-evidence/public-readback-report.json), [server](release-0.2.18-evidence/server-readback-report.json). Process receipts remain separate.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Android",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:/Users/scr/.gradle/wrapper/dists/gradle-8.11.1-bin/bpt9gzteqjrbo1mjrsomdt32c/gradle-8.11.1/bin/gradle.bat\", \"-p\", \"screenshare/android/platform\", \"assembleRelease\", \"--offline\", \"--no-daemon\"]",
      "environment": "Local Windows / headless Arch container / authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.18-evidence/android-apk.json"
    },
    {
      "platform": "Android",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\", \"-NoProfile\", \"-File\", \"screenshare/android/scripts/build-native.ps1\", \"-Sdk\", \"I:/ACLib/.tools/sdk\", \"-TargetDirectory\", \"I:/orbi chat/.codex/updater-server-task/target-android\"]",
      "environment": "Local Windows / headless Arch container / authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.18-evidence/android-native.json"
    },
    {
      "platform": "Android",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\", \"-NoProfile\", \"-File\", \"I:/orbi chat/.codex/release-0.2.18/sign-android.ps1\"]",
      "environment": "Local Windows / headless Arch container / authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.18-evidence/android-sign.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\", \"-NoProfile\", \"-File\", \"I:/orbi chat/.codex/release-0.2.18/sign-manifest.ps1\"]",
      "environment": "Local Windows / headless Arch container / authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.18-evidence/native-manifest.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:/Python312/python.exe\", \"I:/orbi chat/.codex/release-0.2.18/readback.py\", \"public\"]",
      "environment": "Local Windows / headless Arch container / authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.18-evidence/public-readback.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\", \"-NoProfile\", \"-File\", \"I:/orbi chat/.codex/release-0.2.18/package-windows.ps1\"]",
      "environment": "Local Windows / headless Arch container / authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.18-evidence/windows-package.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"build\", \"--offline\", \"--locked\", \"--workspace\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--bin\", \"orbitchat-update\", \"--bin\", \"orbitchat-release\", \"--release\", \"--timings\"]",
      "environment": "Local Windows / headless Arch container / authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.18-evidence/windows-release.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\", \"screenshare/scripts/package-arch.py\", \"--input\", \"screenshare/artifacts/release-0.2.18/arch-runtime\", \"--output\", \"screenshare/artifacts/release-0.2.18/arch-updater-package\", \"--legacy-updater\"]",
      "environment": "Local Windows / headless Arch container / authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.18-evidence/linux-bridge-package.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\", \"screenshare/scripts/package-arch.py\", \"--input\", \"screenshare/artifacts/release-0.2.18/arch-runtime\", \"--output\", \"screenshare/artifacts/release-0.2.18/arch-package\"]",
      "environment": "Local Windows / headless Arch container / authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.18-evidence/linux-package.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"build\", \"--offline\", \"--locked\", \"--workspace\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--bin\", \"orbitchat-update\", \"--bin\", \"orbitchat-release\", \"--release\", \"--timings\"]",
      "environment": "Local Windows / headless Arch container / authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.18-evidence/linux-release.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\", \"screenshare/scripts/package-runtime.py\", \"stage-arch\", \"--binary\", \"/build/release/screenshare\", \"--helper\", \"/build/release/orbitchat-update\", \"--output\", \"screenshare/artifacts/release-0.2.18/arch-runtime\"]",
      "environment": "Local Windows / headless Arch container / authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.18-evidence/linux-stage.json"
    },
    {
      "platform": "Android",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/home/scr/flint-release-0.2.18/android/publish-android.py\"]",
      "environment": "Local Windows / headless Arch container / authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.18-evidence/android-activate.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/home/scr/flint-release-0.2.18/protected-publish.py\", \"extras\"]",
      "environment": "Local Windows / headless Arch container / authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.18-evidence/extras-activate.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/home/scr/flint-release-0.2.18/protected-publish.py\", \"activate\"]",
      "environment": "Local Windows / headless Arch container / authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.18-evidence/native-activate.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/home/scr/flint-release-0.2.18/protected-publish.py\", \"dry-run\"]",
      "environment": "Local Windows / headless Arch container / authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.18-evidence/native-dry-run.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/home/scr/flint-release-0.2.18/readback.py\", \"server\"]",
      "environment": "Local Windows / headless Arch container / authorized updater feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "release-0.2.18-evidence/server-readback.json"
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "visual",
      "command": "NOT RUN: graphical stream viewing",
      "environment": "Graphical client validation not included in this bounded release",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Physical phone production decoder and native Windows headless receiver tested instead"
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "visual",
      "command": "NOT RUN: graphical stream viewing",
      "environment": "Graphical client validation not included in this bounded release",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Physical phone production decoder and native Windows headless receiver tested instead"
    }
  ],
  "limitations": [
    "GitHub CI NOT RUN per user instruction",
    "Physical phone and native synthetic peers; no actual conversation/audio test",
    "Intermediate failed attempts documented in ANDROID_VIDEO_REPAIR.md",
    "No backend deployment or migrations required"
  ]
}
```
