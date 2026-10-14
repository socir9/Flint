# Flint 0.2.13 — publication

Published 2026-10-13T10:14:03.354195+00:00. Runtime source: `03a6570e29929ad0354d067957143f852c128093` on local branch `fix/pr179-local-verification`, based on integration `5d4f510cd5e3526188ce4a38411c6eba705c3837`. No GitHub push or merge in this publication task.

Windows x64, Linux/Arch x64 (regular flint-chat and legacy updater bridge), Android ARM64 versionCode 20213. Existing Ed25519/Authenticode/APK identities retained. Native and Android feeds activated under expected previous hashes. All 13 files verified on the server and independently through public HTTPS; 0.2.12 payloads and rollback metadata retained. Web parent owner/mode restored. No backend or database changes.

Download: https://ghostdrive.zapto.org/native/downloads/0.2.13/

## Package inventory

| File | Bytes | SHA-256 |
|---|---:|---|
| OrbitChat-Rust-0.2.13-native-runtime-windows-x86_64.zip | 203754045 | `093b428cb911348147b7ee4757115fd7611f27dbb8709018b8001c0295609d9c` |
| orbitchat-rust-0.2.13-1-x86_64.pkg.tar.zst | 34781036 | `a6ac5acaddcf49991e31bac2d83f688b8d60bc8a4f77632f0ad2d47cd1845ebf` |
| flint-chat-0.2.13-1-x86_64.pkg.tar.zst | 69349742 | `bf3a4d6da91c7f629a280028e1d9e1b85ba1db5b64a1e89a0f96dc7473996ea4` |
| Flint-0.2.13-arm64.apk | 66417354 | `2728b66dfbe1aef5d27a577e3655441da723de8c5e9085e68bbd918d002e2f6f` |

## Test Evidence

Self-reported descriptions link actual local-process exit receipts. Public/server readback reports contain the independently observed hashes: [public report](release-0.2.13-evidence/public-readback-report.json), [server report](release-0.2.13-evidence/server-readback-report.json).

```json
{
  "version": 1,
  "tests": [
    {"platform": "Android", "kind": "automated", "area": "infrastructure", "command": "[\"python3\", \"/home/scr/flint-pr179-release-20261013/android/publish-android.py\"]", "environment": "Local build/signing or authorized existing 192.168.1.16 updater feed", "result": "PASS", "source": "self-reported", "artifact": "release-0.2.13-evidence/android-activate.json"},
    {"platform": "Android", "kind": "automated", "area": "client", "command": "[\"C:/Users/scr/.gradle/wrapper/dists/gradle-8.11.1-bin/bpt9gzteqjrbo1mjrsomdt32c/gradle-8.11.1/bin/gradle.bat\", \"-p\", \"screenshare/android/platform\", \"assembleRelease\", \"--offline\", \"--no-daemon\"]", "environment": "Local build/signing or authorized existing 192.168.1.16 updater feed", "result": "PASS", "source": "self-reported", "artifact": "release-0.2.13-evidence/android-apk.json"},
    {"platform": "Android", "kind": "automated", "area": "client", "command": "[\"pwsh\", \"-NoProfile\", \"-File\", \"screenshare/android/scripts/build-native.ps1\", \"-Sdk\", \"I:/ACLib/.tools/sdk\", \"-TargetDirectory\", \"I:/orbi chat/.codex/updater-server-task/target-android\"]", "environment": "Local build/signing or authorized existing 192.168.1.16 updater feed", "result": "PASS", "source": "self-reported", "artifact": "release-0.2.13-evidence/android-native.json"},
    {"platform": "Android", "kind": "automated", "area": "client", "command": "[\"pwsh\", \"-NoProfile\", \"-File\", \"I:/orbi chat/.codex/pr179-release-0.2.13/sign-android.ps1\"]", "environment": "Local build/signing or authorized existing 192.168.1.16 updater feed", "result": "PASS", "source": "self-reported", "artifact": "release-0.2.13-evidence/android-sign.json"},
    {"platform": "Linux", "kind": "automated", "area": "infrastructure", "command": "[\"python3\", \"/home/scr/flint-pr179-release-20261013/protected-publish.py\", \"extras\"]", "environment": "Local build/signing or authorized existing 192.168.1.16 updater feed", "result": "PASS", "source": "self-reported", "artifact": "release-0.2.13-evidence/extras-activate.json"},
    {"platform": "Linux", "kind": "automated", "area": "client", "command": "[\"python\", \"screenshare/scripts/package-arch.py\", \"--input\", \"screenshare/artifacts/release-0.2.13/arch-runtime-final\", \"--output\", \"screenshare/artifacts/release-0.2.13/arch-updater-package\", \"--legacy-updater\"]", "environment": "Local build/signing or authorized existing 192.168.1.16 updater feed", "result": "PASS", "source": "self-reported", "artifact": "release-0.2.13-evidence/linux-bridge-package.json"},
    {"platform": "Linux", "kind": "automated", "area": "client", "command": "[\"python\", \"screenshare/scripts/package-arch.py\", \"--input\", \"screenshare/artifacts/release-0.2.13/arch-runtime-final\", \"--output\", \"screenshare/artifacts/release-0.2.13/arch-package\"]", "environment": "Local build/signing or authorized existing 192.168.1.16 updater feed", "result": "PASS", "source": "self-reported", "artifact": "release-0.2.13-evidence/linux-package.json"},
    {"platform": "Linux", "kind": "automated", "area": "client", "command": "[\"cargo\", \"build\", \"--offline\", \"--locked\", \"--workspace\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--bin\", \"orbitchat-update\", \"--bin\", \"orbitchat-release\", \"--release\", \"--timings\"]", "environment": "Local build/signing or authorized existing 192.168.1.16 updater feed", "result": "PASS", "source": "self-reported", "artifact": "release-0.2.13-evidence/linux-release.json"},
    {"platform": "Linux", "kind": "automated", "area": "client", "command": "[\"python\", \"screenshare/scripts/package-runtime.py\", \"stage-arch\", \"--binary\", \"/build/release/screenshare\", \"--helper\", \"/build/release/orbitchat-update\", \"--output\", \"screenshare/artifacts/release-0.2.13/arch-runtime-final\"]", "environment": "Local build/signing or authorized existing 192.168.1.16 updater feed", "result": "PASS", "source": "self-reported", "artifact": "release-0.2.13-evidence/linux-stage-fixed.json"},
    {"platform": "Linux", "kind": "automated", "area": "client", "command": "[\"python\", \"screenshare/scripts/package-runtime.py\", \"stage-arch\", \"--binary\", \"/build/release/screenshare\", \"--helper\", \"/build/release/orbitchat-update\", \"--output\", \"screenshare/artifacts/release-0.2.13/arch-runtime\"]", "environment": "Local build/signing or authorized existing 192.168.1.16 updater feed", "result": "FAIL", "source": "self-reported", "artifact": "release-0.2.13-evidence/linux-stage.json", "reason": "Linux runtime stage lacked root LICENSE in the scoped source archive; supplied the unchanged Git LICENSE and repeated packaging only. Successful release build retained."},
    {"platform": "Linux", "kind": "automated", "area": "infrastructure", "command": "[\"python3\", \"/home/scr/flint-pr179-release-20261013/protected-publish.py\", \"activate\"]", "environment": "Local build/signing or authorized existing 192.168.1.16 updater feed", "result": "PASS", "source": "self-reported", "artifact": "release-0.2.13-evidence/native-activate.json"},
    {"platform": "Linux", "kind": "automated", "area": "infrastructure", "command": "[\"python3\", \"/home/scr/flint-pr179-release-20261013/protected-publish.py\", \"dry-run\"]", "environment": "Local build/signing or authorized existing 192.168.1.16 updater feed", "result": "PASS", "source": "self-reported", "artifact": "release-0.2.13-evidence/native-dry-run.json"},
    {"platform": "Windows", "kind": "automated", "area": "client", "command": "[\"pwsh\", \"-NoProfile\", \"-File\", \"I:/orbi chat/.codex/pr179-release-0.2.13/sign-manifest.ps1\"]", "environment": "Local build/signing or authorized existing 192.168.1.16 updater feed", "result": "PASS", "source": "self-reported", "artifact": "release-0.2.13-evidence/native-manifest-sign.json"},
    {"platform": "Windows", "kind": "automated", "area": "infrastructure", "command": "[\"C:/Python312/python.exe\", \"I:/orbi chat/.codex/pr179-release-0.2.13/readback.py\", \"public\"]", "environment": "Local build/signing or authorized existing 192.168.1.16 updater feed", "result": "PASS", "source": "self-reported", "artifact": "release-0.2.13-evidence/public-readback.json"},
    {"platform": "Linux", "kind": "automated", "area": "infrastructure", "command": "[\"python3\", \"/home/scr/flint-pr179-release-20261013/readback.py\", \"server\"]", "environment": "Local build/signing or authorized existing 192.168.1.16 updater feed", "result": "PASS", "source": "self-reported", "artifact": "release-0.2.13-evidence/server-readback.json"},
    {"platform": "Windows", "kind": "automated", "area": "client", "command": "[\"pwsh\", \"-NoProfile\", \"-File\", \"I:/orbi chat/.codex/pr179-release-0.2.13/package-windows.ps1\"]", "environment": "Local build/signing or authorized existing 192.168.1.16 updater feed", "result": "PASS", "source": "self-reported", "artifact": "release-0.2.13-evidence/windows-package.json"},
    {"platform": "Windows", "kind": "automated", "area": "client", "command": "[\"cargo\", \"build\", \"--offline\", \"--locked\", \"--workspace\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--bin\", \"orbitchat-update\", \"--bin\", \"orbitchat-release\", \"--release\", \"--timings\"]", "environment": "Local build/signing or authorized existing 192.168.1.16 updater feed", "result": "PASS", "source": "self-reported", "artifact": "release-0.2.13-evidence/windows-release.json"}
  ],
  "limitations": [
    "GitHub CI NOT RUN at user request. No installers or graphical update transactions exercised in this publication task.",
    "Functional regressions and physical Samsung microphone/image acceptance ran in the immediately preceding PR179 verification; this task changes version metadata, builds once per platform and checks packages/signatures/publication.",
    "No backend deployment or migration; PR179 backend configuration changes are not deployed by this client publication.",
    "Source/release commits remain local; this task publishes packages, not GitHub changes.",
    "Initial Linux staging failed on omitted root LICENSE; legal files supplied and only staging/packaging repeated. The failed process receipt is retained."
  ]
}
```

Functional evidence: [PR179_LOCAL_VERIFICATION.md](PR179_LOCAL_VERIFICATION.md).
