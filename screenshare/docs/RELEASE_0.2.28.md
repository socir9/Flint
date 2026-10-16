# Flint 0.2.28 desktop release

Source input `ca301e2d5f6381f08775544e27fee8396b4b1dcd`, integration base `186d9c8430d1e24acd0eefe8831a6e87c53b4ed9` (PR214). Native Windows file drops reach attachment drafts; multiple files are batched, limited to the active chat area and sent only after Send. Desktop client/helper/authority0.2.28 and Arch pkgrel20. Android stays0.2.27.

Production Windows and pinned Qt6 Linux builds, native Windows-event/Qt-drop regressions, headless UI/media verification, signed Windows ZIP/installer, Arch regular/updater bridge and Linux tar.gz completed. Native metadata is Ed25519-signed using the existing key; Windows uses the existing private publisher identity.

Native feed0.2.28 is active. Prior0.2.27 artifacts and rollback metadata are retained. All10 public native download files match local size/SHA256; previous0.2.27 helpers downloaded0.2.28 on Windows and Linux, with Linux rollback staged. Android feed bytes and web-parent uid/gid/mode remained unchanged. Backend readiness HTTP200; backend deployment unchanged.

Downloads: https://ghostdrive.zapto.org/native/downloads/0.2.28/ . Local deliverables and receipts: `I:/OrbitChat-cache/reports/flint-0.2.28`. Native manifest SHA256 `5639241b038daadd48219cfc21e3d4f553c22cb1f5a50865df4f4defd6097e16`. Only release evidence follows the runtime source commit.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\", \"screenshare/scripts/build-windows-installer.py\", \"--package\", \"I:/OrbitChat-cache/reports/flint-0.2.28/OrbitChat-Rust-0.2.28-native-runtime-windows-x86_64.zip\", \"--public-trust\", \"screenshare/update-core/update-trust.json\", \"--authority-tool\", \"I:/OrbitChat-cache/windows-target/release/orbitchat-release.exe\", \"--output\", \"screenshare/artifacts/release-0.2.28-installer\", \"--source-sha\", \"ca301e2d5f6381f08775544e27fee8396b4b1dcd\"]",
      "environment": "Local process receipt; headless/owned fixtures; no actual host GUI, camera or microphone access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.28\\installer-build-full-sha.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\", \"screenshare/scripts/build-windows-installer.py\", \"--package\", \"I:/OrbitChat-cache/reports/flint-0.2.28/OrbitChat-Rust-0.2.28-native-runtime-windows-x86_64.zip\", \"--public-trust\", \"screenshare/update-core/update-trust.json\", \"--authority-tool\", \"I:/OrbitChat-cache/windows-target/release/orbitchat-release.exe\", \"--output\", \"screenshare/artifacts/release-0.2.28-installer\", \"--source-sha\", \"ca301e2\"]",
      "environment": "Local process receipt; headless/owned fixtures; no actual host GUI, camera or microphone access",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.28\\installer-build.json",
      "reason": "Process exited 1; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"docker\", \"run\", \"--name\", \"flint-0.2.28-updater-download\", \"--user\", \"10001:10001\", \"-v\", \"/home/scr/flint-release-0.2.28:/input:ro\", \"-v\", \"/home/scr/flint-release-0.2.27/output/arch-runtime:/old:ro\", \"sha256:3fc066b6ef426a888cf7ef104b1c2bd080248f702e4b55301604c56ff63aba5e\", \"bash\", \"/input/check-old-linux-helper.sh\"]",
      "environment": "Local process receipt; headless/owned fixtures; no actual host GUI, camera or microphone access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.28\\linux-old-helper-download.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\", \"I:/OrbitChat-cache/reports/flint-0.2.28/verify-publication.py\"]",
      "environment": "Local process receipt; headless/owned fixtures; no actual host GUI, camera or microphone access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.28\\public-readback-canonical-android-path.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\", \"I:/OrbitChat-cache/reports/flint-0.2.28/verify-publication.py\"]",
      "environment": "Local process receipt; headless/owned fixtures; no actual host GUI, camera or microphone access",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.28\\public-readback.json",
      "reason": "Process exited 1; retained, including failures preceding fixes."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"I:\\\\OrbitChat-cache\\\\reports\\\\flint-0.2.28\\\\windows-runtime\\\\Flint.exe\", \"--verify-media\"]",
      "environment": "Local process receipt; headless/owned fixtures; no actual host GUI, camera or microphone access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.28\\windows-media.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"I:\\\\OrbitChat-cache\\\\reports\\\\flint-0.2.27\\\\windows-runtime\\\\orbitchat-update.exe\", \"download\", \"C:\\\\Users\\\\scr\\\\AppData\\\\Local\\\\OrbitChat\\\\PrivateValidation\\\\flint-0.2.28-updater-check\", \"0.2.27\"]",
      "environment": "Local process receipt; headless/owned fixtures; no actual host GUI, camera or microphone access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.28\\windows-old-helper-download.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:\\\\Users\\\\scr\\\\AppData\\\\Local\\\\Programs\\\\Python\\\\Python310\\\\python.exe\", \"screenshare/scripts/package-runtime.py\", \"zip-windows\", \"--input\", \"I:\\\\OrbitChat-cache\\\\reports\\\\flint-0.2.28\\\\windows-runtime\", \"--output\", \"I:\\\\OrbitChat-cache\\\\reports\\\\flint-0.2.28\\\\OrbitChat-Rust-0.2.28-native-runtime-windows-x86_64.zip\"]",
      "environment": "Local process receipt; headless/owned fixtures; no actual host GUI, camera or microphone access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.28\\windows-package.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\", \"-NoProfile\", \"-File\", \"screenshare/scripts/windows-authenticode-sign.ps1\", \"-InputDirectory\", \"I:\\\\OrbitChat-cache\\\\reports\\\\flint-0.2.28\\\\windows-runtime\", \"-PublicTrust\", \"I:\\\\OrbitChat-cache\\\\release-0.2.28\\\\screenshare\\\\update-core\\\\update-trust.json\", \"-Output\", \"I:\\\\OrbitChat-cache\\\\reports\\\\flint-0.2.28\\\\windows-signing.json\"]",
      "environment": "Local process receipt; headless/owned fixtures; no actual host GUI, camera or microphone access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.28\\windows-sign.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:\\\\Users\\\\scr\\\\AppData\\\\Local\\\\Programs\\\\Python\\\\Python310\\\\python.exe\", \"screenshare/scripts/package-runtime.py\", \"stage-windows\", \"--binary\", \"I:\\\\OrbitChat-cache\\\\windows-target\\\\release\\\\screenshare.exe\", \"--helper\", \"I:\\\\OrbitChat-cache\\\\windows-target\\\\release\\\\orbitchat-update.exe\", \"--output\", \"I:\\\\OrbitChat-cache\\\\reports\\\\flint-0.2.28\\\\windows-runtime\", \"--runtime-directory\", \"I:\\\\OrbitChat-cache\\\\reports\\\\flint-0.2.24\\\\runtime-tools\\\\ffmpeg\\\\bin\"]",
      "environment": "Local process receipt; headless/owned fixtures; no actual host GUI, camera or microphone access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.28\\windows-stage.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"I:\\\\OrbitChat-cache\\\\reports\\\\flint-0.2.28\\\\windows-runtime\\\\Flint.exe\", \"--verify-ui\"]",
      "environment": "Local process receipt; headless/owned fixtures; no actual host GUI, camera or microphone access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.28\\windows-ui.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"build\", \"--locked\", \"--release\", \"--workspace\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--bin\", \"orbitchat-update\", \"--bin\", \"orbitchat-release\"]",
      "environment": "Local process receipt; headless/owned fixtures; no actual host GUI, camera or microphone access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.28\\windows-build\\windows-release.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"drop\", \"--\", \"--nocapture\"]",
      "environment": "Local process receipt; headless/owned fixtures; no actual host GUI, camera or microphone access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.28\\windows-checks\\windows-drop-tests.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"orbitchat-update-core\", \"--test\", \"archive\"]",
      "environment": "Local process receipt; headless/owned fixtures; no actual host GUI, camera or microphone access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.28\\linux-evidence\\linux-archive.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"drop\", \"--\", \"--nocapture\"]",
      "environment": "Local process receipt; headless/owned fixtures; no actual host GUI, camera or microphone access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.28\\linux-evidence\\linux-drop-tests.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/build/release/screenshare\", \"--verify-media\"]",
      "environment": "Local process receipt; headless/owned fixtures; no actual host GUI, camera or microphone access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.28\\linux-evidence\\linux-media.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--test\", \"native_file_drop\", \"--\", \"--ignored\", \"--nocapture\"]",
      "environment": "Local process receipt; headless/owned fixtures; no actual host GUI, camera or microphone access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.28\\linux-evidence\\linux-native-drop.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\", \"screenshare/scripts/package-arch.py\", \"--input\", \"/output/arch-runtime\", \"--output\", \"/output/arch-package\"]",
      "environment": "Local process receipt; headless/owned fixtures; no actual host GUI, camera or microphone access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.28\\linux-evidence\\linux-package.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"build\", \"--locked\", \"--release\", \"--workspace\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--bin\", \"orbitchat-update\", \"--bin\", \"orbitchat-release\"]",
      "environment": "Local process receipt; headless/owned fixtures; no actual host GUI, camera or microphone access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.28\\linux-evidence\\linux-release.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\", \"screenshare/scripts/package-runtime.py\", \"stage-arch\", \"--binary\", \"/build/release/screenshare\", \"--helper\", \"/build/release/orbitchat-update\", \"--output\", \"/output/arch-runtime\"]",
      "environment": "Local process receipt; headless/owned fixtures; no actual host GUI, camera or microphone access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.28\\linux-evidence\\linux-stage.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/build/release/screenshare\", \"--verify-ui\"]",
      "environment": "Local process receipt; headless/owned fixtures; no actual host GUI, camera or microphone access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.28\\linux-evidence\\linux-ui.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\", \"screenshare/scripts/package-arch.py\", \"--input\", \"/output/arch-runtime\", \"--output\", \"/output/arch-updater-package\", \"--legacy-updater\"]",
      "environment": "Local process receipt; headless/owned fixtures; no actual host GUI, camera or microphone access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.28\\linux-evidence\\linux-updater-package.json"
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "visual",
      "command": "Explorer/OLE drop and installed-client updater/restart",
      "environment": "Not executed",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "No visible host GUI or installed application update performed in this release."
    }
  ],
  "limitations": [
    "Hosted CI did not execute: PR214 checks report an Actions budget block; GitGuardian and Graphite checks succeeded. Local receipts are not CI.",
    "Android stays on 0.2.27, not rebuilt or republished; both existing Android manifest URLs match the prior bytes. Backend deployment unchanged; public readiness HTTP200.",
    "Initial installer invocation rejected a short source SHA before building; full-SHA retry passed. Initial HTTP checker queried nonexistent /native/mobile-update-manifest.json after native files had verified; corrected canonical Android URL check passed. Both failed receipts/logs retained."
  ]
}
```
