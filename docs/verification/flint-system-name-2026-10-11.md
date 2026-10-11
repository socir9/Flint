# Flint system application name — 2026-10-11

Native desktop 0.2.3 exposes Flint in Windows PE product metadata, the signed
installer's Start menu/Installed Apps registration and Arch desktop search.
Verified existing Inno registrations accept the legacy name and migrate to Flint
after exact-root/publisher/uninstaller/current-runtime validation. Missing or
foreign registrations remain untouched. The existing local 0.2.2 Start menu
shortcut was renamed to Flint with target/publisher readback; its running process
was preserved. No installation/GUI search is claimed.

Restored the reviewed Inno compiler/signing wrapper into screenshare ownership,
using the current static-CRT helper, current logo and byte-identical Flint.exe.
Public trust, backend, account/session/data and AppId are retained. Android's
unchanged signed 0.2.2 APK already has the Flint launcher label, embeds the normal
HTTPS API and shares real production Rust backend adapters. Current public
server readiness passed. Previous actual phone chat/call checks remain separate.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:/Python312/python.exe\",\"-m\",\"unittest\",\"discover\",\"-s\",\"screenshare/scripts\",\"-p\",\"test_*.py\",\"-v\"]",
      "environment": "19 packaging/installer tests, real Inno syntax compilation without executing installer",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-system-name-evidence/windows-packaging-v2.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\",\"test\",\"--offline\",\"--locked\",\"--manifest-path\",\"screenshare/Cargo.toml\",\"-p\",\"orbitchat-update-core\",\"windows_metadata\",\"--lib\"]",
      "environment": "6 disposable registry fixtures; migration, rollback, ownership rejection",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-system-name-evidence/windows-metadata-v3.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\",\"test\",\"--offline\",\"--locked\",\"--manifest-path\",\"screenshare/Cargo.toml\",\"-p\",\"orbitchat-update-core\",\"windows_metadata\",\"--lib\"]",
      "environment": "Original locked Cargo attempt",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/flint-system-name-evidence/windows-metadata.json",
      "reason": "Version bump required changing only the four owned local-package Cargo.lock versions before retry."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\",\"test\",\"--offline\",\"--locked\",\"--manifest-path\",\"screenshare/Cargo.toml\",\"-p\",\"orbitchat-update-core\",\"windows_metadata\",\"--lib\"]",
      "environment": "Incorrect helper working directory attempt",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/flint-system-name-evidence/windows-metadata-v2.json",
      "reason": "Root helper path was relative to the feature worktree; corrected to absolute paths before retry."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\",\"build\",\"--offline\",\"--locked\",\"--workspace\",\"--manifest-path\",\"screenshare/Cargo.toml\",\"--bin\",\"screenshare\",\"--bin\",\"orbitchat-update\",\"--bin\",\"orbitchat-release\",\"--release\"]",
      "environment": "Original locked release attempt",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/flint-system-name-evidence/windows-release.json",
      "reason": "Owned package lock versions were not yet updated; retained FAIL before corrected release build."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\",\"build\",\"--offline\",\"--locked\",\"--workspace\",\"--manifest-path\",\"screenshare/Cargo.toml\",\"--bin\",\"screenshare\",\"--bin\",\"orbitchat-update\",\"--bin\",\"orbitchat-release\",\"--release\"]",
      "environment": "Cached native release build; debug/incremental disabled, four jobs",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-system-name-evidence/windows-release-v2.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:/Python312/python.exe\",\"I:/orbi chat/.codex/flint-name-task/linux-checks.py\"]",
      "environment": "Owned cached Arch Docker image, no display/media/network",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/flint-system-name-evidence/linux-checks.json",
      "reason": "Default builder could not write the existing root-owned release cache; use the existing cache owner without broad chown."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:/Python312/python.exe\",\"I:/orbi chat/.codex/flint-name-task/linux-checks.py\"]",
      "environment": "Cached Arch Docker; 18 tooling tests and one Windows-only skip; native build",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-system-name-evidence/linux-checks-v2.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\",\"-NoProfile\",\"-File\",\"I:/orbi chat/.codex/flint-name-task/stage-windows.ps1\"]",
      "environment": "Signed staged Windows runtime, actual PE product/name/version and headless UI/media probes",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-system-name-evidence/windows-package.json"
    },
    {
      "platform": "Other",
      "kind": "automated",
      "area": "integration",
      "command": "[\"C:/Python312/python.exe\",\"I:/orbi chat/.codex/flint-name-task/check-android-server.py\"]",
      "environment": "aapt inspects actual final APK label; stream inspect native endpoint; live HTTPS readiness",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-system-name-evidence/android-server.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:/Python312/python.exe\",\"I:/orbi chat/.codex/flint-name-task/package-linux.py\"]",
      "environment": "Unprivileged makepkg from current native build; actual package desktop entry/hash/version",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-system-name-evidence/linux-package.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:/Python312/python.exe\",\"screenshare/scripts/build-windows-installer.py\",\"--package\",\"screenshare/artifacts/release-0.2.3/OrbitChat-Rust-0.2.3-native-runtime-windows-x86_64.zip\",\"--public-trust\",\"screenshare/update-core/update-trust.json\",\"--authority-tool\",\"I:/orbi chat/screenshare/target/release/orbitchat-release.exe\",\"--output\",\"screenshare/artifacts/release-0.2.3/windows-installer\",\"--source-sha\",\"361b08d9c9e4f12e8aca6a4fdbc7f45a998a5550\"]",
      "environment": "Pinned Inno 6.2.2; canonical isolated Authenticode signer; no installer execution",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-system-name-evidence/installer-build.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "[\"C:/Python312/python.exe\",\"I:/orbi chat/.codex/flint-name-task/sign-manifest.py\"]",
      "environment": "Existing protected Ed25519 provider, streamed secret on stdin, actual authority verifies both native artifacts",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-system-name-evidence/native-signing.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\",\"-NoProfile\",\"-File\",\"I:/orbi chat/.codex/flint-name-task/rename-start-shortcut.ps1\"]",
      "environment": "Exact existing private-signed installed 0.2.2 shortcut; renamed to Flint.lnk, target unchanged, running app not stopped",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-system-name-evidence/windows-shortcut-v2.json"
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "client",
      "command": "Search Flint in the actual Windows Start search UI; execute graphical installer upgrade",
      "environment": "Windows desktop",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Host GUI forbidden; actual shortcut readback and headless installer/metadata checks are separate. Running installed 0.2.2 is preserved."
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "client",
      "command": "Actual graphical desktop search and physical pacman install/upgrade",
      "environment": "Arch x86_64 physical desktop",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "No physical Arch desktop supplied; package desktop-entry validation is headless."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "GitHub Actions/CI",
      "environment": "GitHub",
      "result": "SKIPPED",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Explicit owner instruction to ignore GitHub Actions/CI."
    }
  ],
  "limitations": [
    "New native desktop release 0.2.3; the existing signed Android APK 0.2.2 is unchanged and already labelled Flint.",
    "Android compiled default endpoint is https://ghostdrive.zapto.org/api/v1/ and current server is ready; previous real phone chat/call acceptance is in flint-mobile-ui-2026-10-11.md.",
    "Existing stable AppId, backend contracts, profiles, vault, trust and updater compatibility identities remain unchanged; no running app/process is stopped for the shortcut rename.",
    "Installer restoration uses the reviewed predecessor; its single helper bootstrap is static CRT. Signed build does not prove graphical installation on arbitrary PCs.",
    "Package aliases reuse hardlinks; no historical release/cache/worktree is removed. Linux Windows-only compiler test is explicitly skipped."
  ]
}
```
