# Flint 0.2.26

Built from integration `7a05f2c962920f86d04981d8827ecc613b142400`, including merged PR #207 and #208. Runtime source-preparation commit: `07bc01bbd405e731a6f54ab0fb2e434494c90cec`. Final report changes do not change runtime inputs. Desktop/helper/authority0.2.26 and Android0.2.26/code20226 retain the existing signers, trust and application IDs.

Includes the merged UI/runtime work, native Qt drops on Linux, encrypted local Linux sessions and safer Wayland capture framing. Windows ZIP/installer, Linux regular/updater packages17 and tar.gz, and Android ARM64 APK are published. Both updater feeds advertise0.2.26; previous0.2.25 artifacts/manifests remain recoverable.

Linux uses isolated builder `sha256:3fc066b6ef426a888cf7ef104b1c2bd080248f702e4b55301604c56ff63aba5e`, derived from the verified prior image, Qt6.12.0, Rust1.99.0, and matching official repository snapshot2026-10-11. `ldd` found Qt6Widgets and no missing libraries. Host packages and the old builder are unchanged.

Qt native-drop:1 test; remember-me/settings-scroll/layout:5 tests; encrypted vault:2; cookie restore:1; synthetic capture:2. Windows drop callback:1; registration validation:1. Production UI/media checks passed on both desktop platforms. Updater0.2.25 downloaded0.2.26 on Windows and Linux; Linux also staged rollback. Neither check installed or restarted a client.

Public origin: https://ghostdrive.zapto.org/native/downloads/0.2.26/ . Local artifacts, exact hashes and receipts: `I:\OrbitChat-cache\reports\flint-0.2.26` (`artifact-inventory.json`, `https-readback.json`, `android-publication.json`, `publication-activate.json`). All13 checked HTTPS files match size/SHA256. Backend readiness HTTP200; backend code/deployment unchanged.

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
      "environment": "Local Windows production binaries; headless checks; no installed GUI access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.26\\windows-build\\windows-release.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"I:\\\\OrbitChat-cache\\\\reports\\\\flint-0.2.26\\\\windows-runtime\\\\Flint.exe\", \"--verify-ui\"]",
      "environment": "Local Windows production binaries; headless checks; no installed GUI access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.26\\windows-ui.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"I:\\\\OrbitChat-cache\\\\reports\\\\flint-0.2.26\\\\windows-runtime\\\\Flint.exe\", \"--verify-media\"]",
      "environment": "Local Windows production binaries; headless checks; no installed GUI access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.26\\windows-media.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\", \"-NoProfile\", \"-File\", \"screenshare/scripts/windows-authenticode-sign.ps1\", \"-InputDirectory\", \"I:\\\\OrbitChat-cache\\\\reports\\\\flint-0.2.26\\\\windows-runtime\", \"-PublicTrust\", \"I:\\\\OrbitChat-cache\\\\release-0.2.26\\\\screenshare\\\\update-core\\\\update-trust.json\", \"-Output\", \"I:\\\\OrbitChat-cache\\\\reports\\\\flint-0.2.26\\\\windows-signing.json\"]",
      "environment": "Local Windows production binaries; headless checks; no installed GUI access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.26\\windows-sign.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:\\\\Users\\\\scr\\\\AppData\\\\Local\\\\Programs\\\\Python\\\\Python310\\\\python.exe\", \"screenshare/scripts/package-runtime.py\", \"zip-windows\", \"--input\", \"I:\\\\OrbitChat-cache\\\\reports\\\\flint-0.2.26\\\\windows-runtime\", \"--output\", \"I:\\\\OrbitChat-cache\\\\reports\\\\flint-0.2.26\\\\OrbitChat-Rust-0.2.26-native-runtime-windows-x86_64.zip\"]",
      "environment": "Local Windows production binaries; headless checks; no installed GUI access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.26\\windows-package.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"file_drop_callback_stages_multiple_files_and_rejects_logged_out_or_settings_drops\", \"--\", \"--test-threads=1\"]",
      "environment": "Local Windows production binaries; headless checks; no installed GUI access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.26\\windows-drop-callback.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"login::tests::\", \"--\", \"--test-threads=1\"]",
      "environment": "Local Windows production binaries; headless checks; no installed GUI access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.26\\windows-login-retry.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"I:\\\\OrbitChat-cache\\\\reports\\\\flint-0.2.25\\\\windows-runtime\\\\orbitchat-update.exe\", \"download\", \"C:\\\\Users\\\\scr\\\\AppData\\\\Local\\\\OrbitChat\\\\PrivateValidation\\\\flint-0.2.26-updater-check\", \"0.2.25\"]",
      "environment": "Local Windows production binaries; headless checks; no installed GUI access",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.26\\windows-old-helper-download.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"build\", \"--locked\", \"--release\", \"--workspace\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--bin\", \"orbitchat-update\", \"--bin\", \"orbitchat-release\"]",
      "environment": "Isolated pinned Qt6 Arch builder; offscreen Qt; synthetic accounts; no host display/devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.26\\linux-evidence\\linux-release.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--test\", \"native_file_drop\", \"--\", \"--ignored\", \"--nocapture\"]",
      "environment": "Isolated pinned Qt6 Arch builder; offscreen Qt; synthetic accounts; no host display/devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.26\\linux-evidence\\linux-native-drop.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--test\", \"remember_me\", \"--test\", \"settings_scroll\", \"--test\", \"ui_layout\"]",
      "environment": "Isolated pinned Qt6 Arch builder; offscreen Qt; synthetic accounts; no host display/devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.26\\linux-evidence\\linux-session.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/build/release/screenshare\", \"--verify-ui\"]",
      "environment": "Isolated pinned Qt6 Arch builder; offscreen Qt; synthetic accounts; no host display/devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.26\\linux-evidence\\linux-ui.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/build/release/screenshare\", \"--verify-media\"]",
      "environment": "Isolated pinned Qt6 Arch builder; offscreen Qt; synthetic accounts; no host display/devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.26\\linux-evidence\\linux-media.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\", \"screenshare/scripts/package-arch.py\", \"--input\", \"/output/arch-runtime\", \"--output\", \"/output/arch-package\"]",
      "environment": "Isolated pinned Qt6 Arch builder; offscreen Qt; synthetic accounts; no host display/devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.26\\linux-evidence\\linux-package.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\", \"screenshare/scripts/package-arch.py\", \"--input\", \"/output/arch-runtime\", \"--output\", \"/output/arch-updater-package\", \"--legacy-updater\"]",
      "environment": "Isolated pinned Qt6 Arch builder; offscreen Qt; synthetic accounts; no host display/devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.26\\linux-evidence\\linux-updater-package.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--lib\", \"network::vault::local_vault::tests::\", \"--\", \"--test-threads=1\"]",
      "environment": "Isolated pinned Qt6 Arch builder; offscreen Qt; synthetic accounts; no host display/devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.26\\linux-evidence\\linux-local-vault-targeted.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--lib\", \"saved_secure_cookie_is_reloaded_without_login_preferences\", \"--\", \"--test-threads=1\"]",
      "environment": "Isolated pinned Qt6 Arch builder; offscreen Qt; synthetic accounts; no host display/devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.26\\linux-evidence\\linux-cookie-restore.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--lib\", \"wayland_direct::tests::\", \"--\", \"--test-threads=1\"]",
      "environment": "Isolated pinned Qt6 Arch builder; offscreen Qt; synthetic accounts; no host display/devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.26\\linux-evidence\\linux-capture-pipeline.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "python screenshare/scripts/build-windows-installer.py --package I:/OrbitChat-cache/reports/flint-0.2.26/OrbitChat-Rust-0.2.26-native-runtime-windows-x86_64.zip --public-trust screenshare/update-core/update-trust.json --authority-tool I:/OrbitChat-cache/windows-target/release/orbitchat-release.exe --output screenshare/artifacts/release-0.2.26-installer --source-sha 07bc01bbd405e731a6f54ab0fb2e434494c90cec",
      "environment": "Clean source; existing Authenticode signer; installer built, not installed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.26\\installer.log"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "screenshare/android/scripts/release-android.ps1 -Version 0.2.26 -VersionCode 20226 -Mode BuildOnly -Sdk I:/ACLib/.tools/sdk -TargetDirectory I:/OrbitChat-cache/android-target -ArtifactDirectory I:/OrbitChat-cache/reports/flint-0.2.26/android -Jobs 4",
      "environment": "Android ARM64 cross-build; Rust/Gradle/sign/verify PASS; BuildOnly publish/HTTPS SKIPPED, completed separately",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.26\\android\\report.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -File I:/OrbitChat-cache/reports/flint-0.2.26/sign-manifest.ps1",
      "environment": "Existing DPAPI Ed25519 key/trust; signed and verified 720-hour manifest",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.26\\manifest-signing.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "python3 /home/scr/flint-release-0.2.26/publish.py dry-run; python3 /home/scr/flint-release-0.2.26/publish.py activate",
      "environment": "Native CAS activation PASS; previous0.2.25 retained; web-parent ownership restored",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.26\\publication-activate.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker run --rm --name flint-old-helper-check-0.2.26 --user 10001:10001 -e DISABLE_TELEMETRY=1 -v /home/scr/flint-release-0.2.25/output/arch-runtime:/old:ro -v /home/scr/flint-release-0.2.26/check-old-linux-helper.sh:/check.sh:ro sha256:3fc066b6ef426a888cf7ef104b1c2bd080248f702e4b55301604c56ff63aba5e sh /check.sh",
      "environment": "Old helper0.2.25 downloaded candidate0.2.26 and rollback0.2.25; no install",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.26\\linux-old-helper-download.log"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "python I:/OrbitChat-cache/reports/flint-0.2.26/verify-publication.py",
      "environment": "Independent public HTTPS streamed hash/size verification:13 files; backend HTTP200 ready",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.26\\https-readback.json"
    }
  ],
  "limitations": [
    "Hosted PR208 jobs NOT RUN: Actions budget (GitHub check-run annotation confirmed); local receipts are not hosted CI.",
    "No installed GUI upgrade, physical Android install, real Wayland/X11 compositor sharing, camera/microphone use or live user-login acceptance.",
    "Windows login::tests:: filter executed one registration-validation test; it is not proof of login retry.",
    "Initial Linux local-vault selector matched zero tests; retained, excluded as coverage. Correct network::vault::local_vault::tests:: selector ran2 tests PASS.",
    "Initial Dockerfile FROM image-ID syntax and current-mirror404 attempts failed; logs retained. Verified local base tag plus official matching Arch archive snapshot succeeded; no host package changes.",
    "Python3.10 metadata preparation initially rejected hashlib.file_digest; corrected to streamed SHA256 before publication.",
    "Linux encrypted session store replaces legacy keyring; an existing user may need one login."
  ]
}
```
