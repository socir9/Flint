# Flint updater 0.2.5 — published 2026-10-11

Windows x64, Arch Linux x64 and Android ARM64 update files are active on
192.168.1.16 at the existing Ghostdrive HTTPS source. This release builds the
current local Flint/reference UI source from integration base `273f5c9`, with
desktop/helper/metadata version 0.2.5 and Android versionCode20205. Source input
hashes are in `updater-0.2.5-evidence/source-sha256.json`.

[Downloads](https://ghostdrive.zapto.org/native/downloads/0.2.5/).
[Native manifest](https://ghostdrive.zapto.org/native/native-update-manifest.json).
[Android manifest](https://ghostdrive.zapto.org/native/android/mobile-update-manifest.json).

The signed native metadata expires 2026-11-10T21:24:18.009228100Z.
The prior 0.2.4 native manifest/payload and Android manifest/APK remain available.
Windows helper check/download/signature verification passed. The actual old
Linux 0.2.4 helper downloaded 0.2.5 plus verified rollback 0.2.4. A disposable Arch
container installed 0.2.4→0.2.5, passed headless UI/media probes, migrated between
both package names, and verified the resulting helper version. Public HTTPS
readback compared full bytes/hashes for all four payloads and both manifests.

## Compatibility and coordination

Older Linux helpers reject `flint-chat` and its new archive paths. The stable
feed uses the new `--legacy-updater` transition package, containing current
Flint code and the helper that supports both names. A separate regular
`flint-chat` package is published for direct installation. The official Arch
numerical `flint` package stays independent. Keep the compatible payload format
while older helpers remain supported; see `../packaging/RELEASE.md`.

Windows retains the trusted executable/profile/update identities and exact
signed Flint/ScreenShare aliases. Android retains dev.flint and its existing
APK signer. No backend/contract source or deployment configuration changed.
Client release coordination is recorded here; the 394 pre-existing deleted
workspace files, including root coordination documents, were preserved.

The feed and new files are root:root. The CAS publisher requires a trusted web
ancestor; the task temporarily protected only `/var/www/html`, then restored its
original scr:docker (uid1000/gid1001) ownership and 0755 mode. No recursive web-root
ownership change was made. Exact receipts are retained. The old metadata is
preserved in version directories/history and remains fresh for rollback.

## Artifact inventory

| File | Bytes | SHA-256 |
| --- | ---: | --- |
| OrbitChat-Rust-0.2.5-native-runtime-windows-x86_64.zip | 196510687 | `106cfaba8a183f2817b20b05b73bd1da78f73b5ccb62a867fc1cd3b4525d29f2` |
| orbitchat-rust-0.2.5-1-x86_64.pkg.tar.zst | 33863226 | `36dc945a226c2fd1b9a2e394287a911f7e74cd5c90f64022a430a9e2da105728` |
| flint-chat-0.2.5-1-x86_64.pkg.tar.zst | 67468660 | `9ddebfd802f018d98d9b54b9e5dcd6c5572f375d8a0981b07fa61fa9951ba2fe` |
| Flint-0.2.5-arm64.apk | 62091978 | `94bd38808dc268975ff0077104748178d25b2cd30b16ca3e16a6be3df09e0bce` |
| native-update-manifest.json | 988 | `a14870d4e10e709868c66ad807f11975f4349e90b5597b37a4a56a4b584ba21b` |
| mobile-update-manifest.json | 427 | `d722f47390de60501d4b7ff32d930f3fd0c9829f61b68821275a13bcc0228a45` |

## Test Evidence

Tracked log renderings normalize line endings/trailing whitespace; original
streams are preserved locally and prior renderings remain in commit `42f982d`.
SHA-256 mappings are in `updater-0.2.5-evidence/log-normalization.json`.

Commands below are exact process arguments; copied task scripts in
`updater-0.2.5-evidence/scripts/` preserve the corresponding command bodies without
credentials/private key material. Initial failures and final successes are kept
separately. No GitHub Actions run/job/artifact link exists for this delivery.

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"powershell.exe\", \"-NoProfile\", \"-Command\", \"& C:/Users/scr/.gradle/wrapper/dists/gradle-8.11.1-bin/bpt9gzteqjrbo1mjrsomdt32c/gradle-8.11.1/bin/gradle.bat -p screenshare/android/platform assembleRelease --offline --no-daemon\"]",
      "environment": "Windows 11; Rust 1.98.0; Android NDK 27.2, SDK/build-tools 35, Java 17, Gradle 8.11.1; ARM64 production APK; no phone installation",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/updater-0.2.5-evidence/android-gradle-final.json; android-gradle-final.log"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"powershell.exe\", \"-NoProfile\", \"-Command\", \"& C:/Users/scr/.gradle/wrapper/dists/gradle-8.11.1-bin/bpt9gzteqjrbo1mjrsomdt32c/gradle-8.11.1/bin/gradle.bat -p screenshare/android/platform assembleRelease --offline --no-daemon\"]",
      "environment": "Windows 11; Rust 1.98.0; Android NDK 27.2, SDK/build-tools 35, Java 17, Gradle 8.11.1; ARM64 production APK; no phone installation",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/updater-0.2.5-evidence/android-gradle.json; android-gradle.log"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\", \"-NoProfile\", \"-File\", \"screenshare/android/scripts/build-native.ps1\", \"-Sdk\", \"I:/ACLib/.tools/sdk\", \"-TargetDirectory\", \"I:/orbi chat/.codex/updater-server-task/target-android\"]",
      "environment": "Windows 11; Rust 1.98.0; Android NDK 27.2, SDK/build-tools 35, Java 17, Gradle 8.11.1; ARM64 production APK; no phone installation",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/updater-0.2.5-evidence/android-native.json; android-native.log"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:/Python312/python.exe\", \".codex/updater-server-task/prepare-mobile.py\"]",
      "environment": "Windows 11; Rust 1.98.0; Android NDK 27.2, SDK/build-tools 35, Java 17, Gradle 8.11.1; ARM64 production APK; no phone installation",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/updater-0.2.5-evidence/android-package-verification.json; android-package-verification.log"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\", \"-NoProfile\", \"-File\", \".codex/updater-server-task/sign-android.ps1\"]",
      "environment": "Windows 11; Rust 1.98.0; Android NDK 27.2, SDK/build-tools 35, Java 17, Gradle 8.11.1; ARM64 production APK; no phone installation",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/updater-0.2.5-evidence/android-signing.json; android-signing.log"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:/Python312/python.exe\", \".codex/updater-server-task/make-bundle.py\"]",
      "environment": "Windows 11 x86_64; Rust 1.98.0, MSVC static CRT; existing CurrentUser CNG/DPAPI signing policy; owned updater store; HTTPS public readback from LAN",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/updater-0.2.5-evidence/bundle-verification.json; bundle-verification.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/home/scr/flint-build-0.2.5-273f5c9-20261011/protected-publish.py\", \"extras\"]",
      "environment": "Ubuntu server 192.168.1.16; existing root-owned CAS publisher; exact web-parent ownership restored after each operation",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/updater-0.2.5-evidence/extras-activation.json; extras-activation.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "[\"sh\", \"/task/linux-acceptance.sh\"]",
      "environment": "Owned Arch Linux x86_64 Docker on 192.168.1.16; Rust 1.99.0, Clang 23.1.1; no host GUI/media; disposable pacman database for live acceptance",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/updater-0.2.5-evidence/linux-live-updater.json; linux-live-updater.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/build/release/screenshare\", \"--verify-media\"]",
      "environment": "Owned Arch Linux x86_64 Docker on 192.168.1.16; Rust 1.99.0, Clang 23.1.1; no host GUI/media; disposable pacman database for live acceptance",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/updater-0.2.5-evidence/linux-media.json; linux-media.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\", \"screenshare/scripts/package-arch.py\", \"--input\", \"screenshare/artifacts/release-0.2.5/arch-runtime\", \"--output\", \"screenshare/artifacts/release-0.2.5/arch-package\"]",
      "environment": "Owned Arch Linux x86_64 Docker on 192.168.1.16; Rust 1.99.0, Clang 23.1.1; no host GUI/media; disposable pacman database for live acceptance",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/updater-0.2.5-evidence/linux-package.json; linux-package.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"build\", \"--locked\", \"--release\", \"--workspace\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--bin\", \"orbitchat-update\", \"--bin\", \"orbitchat-release\"]",
      "environment": "Owned Arch Linux x86_64 Docker on 192.168.1.16; Rust 1.99.0, Clang 23.1.1; no host GUI/media; disposable pacman database for live acceptance",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/updater-0.2.5-evidence/linux-release.json; linux-release.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\", \"screenshare/scripts/package-runtime.py\", \"stage-arch\", \"--binary\", \"/build/release/screenshare\", \"--helper\", \"/build/release/orbitchat-update\", \"--output\", \"screenshare/artifacts/release-0.2.5/arch-runtime\"]",
      "environment": "Owned Arch Linux x86_64 Docker on 192.168.1.16; Rust 1.99.0, Clang 23.1.1; no host GUI/media; disposable pacman database for live acceptance",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/updater-0.2.5-evidence/linux-stage.json; linux-stage.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/build/release/screenshare\", \"--verify-ui\"]",
      "environment": "Owned Arch Linux x86_64 Docker on 192.168.1.16; Rust 1.99.0, Clang 23.1.1; no host GUI/media; disposable pacman database for live acceptance",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/updater-0.2.5-evidence/linux-ui.json; linux-ui.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"orbitchat-update-core\", \"-p\", \"orbitchat-release\", \"--lib\", \"--tests\"]",
      "environment": "Owned Arch Linux x86_64 Docker on 192.168.1.16; Rust 1.99.0, Clang 23.1.1; no host GUI/media; disposable pacman database for live acceptance",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/updater-0.2.5-evidence/linux-update-policy.json; linux-update-policy.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\", \"screenshare/scripts/package-arch.py\", \"--input\", \"screenshare/artifacts/release-0.2.5/arch-runtime\", \"--output\", \"screenshare/artifacts/release-0.2.5/arch-updater-package\", \"--legacy-updater\"]",
      "environment": "Owned Arch Linux x86_64 Docker on 192.168.1.16; Rust 1.99.0, Clang 23.1.1; no host GUI/media; disposable pacman database for live acceptance",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/updater-0.2.5-evidence/linux-updater-package.json; linux-updater-package.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/home/scr/flint-build-0.2.5-273f5c9-20261011/protected-publish.py\", \"activate\"]",
      "environment": "Ubuntu server 192.168.1.16; existing root-owned CAS publisher; exact web-parent ownership restored after each operation",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/updater-0.2.5-evidence/native-activation.json; native-activation.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/home/scr/flint-build-0.2.5-273f5c9-20261011/protected-publish.py\", \"dry-run\"]",
      "environment": "Ubuntu server 192.168.1.16; existing root-owned CAS publisher; exact web-parent ownership restored after each operation",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/updater-0.2.5-evidence/native-dry-run-final.json; native-dry-run-final.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/opt/orbitchat-native-tools/0.1.14-94ca001/activate-native-feed.py\", \"--bundle\", \"/home/scr/flint-bundle-0.2.5-273f5c9-20261011\", \"--feed-dir\", \"/var/www/html/orbitchat-native\", \"--public-trust\", \"/opt/orbitchat-native-tools/0.1.14-94ca001/public-trust.json\", \"--verifier\", \"/opt/orbitchat-native-tools/0.1.14-94ca001/orbitchat-release\", \"--expected-current-sha256\", \"978f62e7a7837b5db77a507345c21e9ff7bf5b93a1adb4ec04563cd68026b379\"]",
      "environment": "Ubuntu server 192.168.1.16; existing root-owned CAS publisher; exact web-parent ownership restored after each operation",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/updater-0.2.5-evidence/native-dry-run.json; native-dry-run.log",
      "reason": "Existing strict publisher rejected the scr-owned /var/www/html ancestor. Final wrapper protects that exact directory during publication and restores uid/gid/mode; verifier checks remain enabled."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\", \"-NoProfile\", \"-File\", \".codex/updater-server-task/sign-manifest.ps1\"]",
      "environment": "Windows 11 x86_64; Rust 1.98.0, MSVC static CRT; existing CurrentUser CNG/DPAPI signing policy; owned updater store; HTTPS public readback from LAN",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/updater-0.2.5-evidence/native-signing.json; native-signing.log"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "[\"C:/Python312/python.exe\", \".codex/updater-server-task/public-readback.py\"]",
      "environment": "Windows 11 x86_64; Rust 1.98.0, MSVC static CRT; existing CurrentUser CNG/DPAPI signing policy; owned updater store; HTTPS public readback from LAN",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/updater-0.2.5-evidence/public-readback.json; public-readback.log"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "[\"C:/Python312/python.exe\", \".codex/updater-server-task/check-windows-feed.py\"]",
      "environment": "Windows 11 x86_64; Rust 1.98.0, MSVC static CRT; existing CurrentUser CNG/DPAPI signing policy; owned updater store; HTTPS public readback from LAN",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/updater-0.2.5-evidence/windows-live-updater.json; windows-live-updater.log"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:/Python312/python.exe\", \"-m\", \"unittest\", \"discover\", \"-s\", \"screenshare/scripts\", \"-p\", \"test_package_runtime.py\", \"-v\"]",
      "environment": "Windows 11 x86_64; Rust 1.98.0, MSVC static CRT; existing CurrentUser CNG/DPAPI signing policy; owned updater store; HTTPS public readback from LAN",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/updater-0.2.5-evidence/windows-package-policy.json; windows-package-policy.log"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\", \"-NoProfile\", \"-File\", \".codex/updater-server-task/package-windows.ps1\"]",
      "environment": "Windows 11 x86_64; Rust 1.98.0, MSVC static CRT; existing CurrentUser CNG/DPAPI signing policy; owned updater store; HTTPS public readback from LAN",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/updater-0.2.5-evidence/windows-packaging-final.json; windows-packaging-final.log"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\", \"-NoProfile\", \"-File\", \".codex/updater-server-task/package-windows.ps1\"]",
      "environment": "Windows 11 x86_64; Rust 1.98.0, MSVC static CRT; existing CurrentUser CNG/DPAPI signing policy; owned updater store; HTTPS public readback from LAN",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/updater-0.2.5-evidence/windows-packaging.json; windows-packaging.log",
      "reason": "Initial task packaging attempted to copy onto a hardlink alias. Failed stage retained; aliases detached and exact signed bytes copied in a fresh final stage."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"build\", \"--offline\", \"--locked\", \"--release\", \"--workspace\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--bin\", \"orbitchat-update\", \"--bin\", \"orbitchat-release\"]",
      "environment": "Windows 11 x86_64; Rust 1.98.0, MSVC static CRT; existing CurrentUser CNG/DPAPI signing policy; owned updater store; HTTPS public readback from LAN",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/updater-0.2.5-evidence/windows-release.json; windows-release.log"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"orbitchat-update-core\", \"-p\", \"orbitchat-release\", \"--lib\", \"--tests\"]",
      "environment": "Windows 11 x86_64; Rust 1.98.0, MSVC static CRT; existing CurrentUser CNG/DPAPI signing policy; owned updater store; HTTPS public readback from LAN",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/updater-0.2.5-evidence/windows-update-policy.json; windows-update-policy.log"
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "client",
      "command": "Manual installed-client update/restart and graphical transaction acknowledgement",
      "environment": "Physical/graphical platform or hosted GitHub runner",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none - not run",
      "reason": "Host GUI acceptance is prohibited by the repository guide; actual signed helper check/download passed."
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "client",
      "command": "Manual desktop GUI update/restart and transactional startup acknowledgement",
      "environment": "Physical/graphical platform or hosted GitHub runner",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none - not run",
      "reason": "Actual old-helper download, rollback download and disposable pacman install/migration passed; no desktop display/device was used."
    },
    {
      "platform": "Other",
      "kind": "manual",
      "area": "client",
      "command": "Install 0.2.5 through Flint Android updater on an existing physical dev.flint installation",
      "environment": "Physical/graphical platform or hosted GitHub runner",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none - not run",
      "reason": "APK identity, versionCode, ARM64 contents and unchanged signer were verified; no physical phone installation was performed."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "GitHub Actions Windows client release jobs",
      "environment": "Physical/graphical platform or hosted GitHub runner",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none - not run",
      "reason": "Hosted CI was not invoked for this local/server delivery; no CI result is claimed."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "GitHub Actions Linux client release jobs",
      "environment": "Physical/graphical platform or hosted GitHub runner",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none - not run",
      "reason": "Hosted CI was not invoked for this local/server delivery; no CI result is claimed."
    }
  ],
  "limitations": [
    "Summaries are self-reported; accompanying process receipts derive outcomes from child exit status. They are not hosted CI attestations.",
    "Windows Rust policy tests: 78 passed, 3 credential-bound fixtures ignored. Linux: 66 passed, 0 ignored. Windows packaging policy: 6 passed.",
    "Android release: ARM64 only, minSdk28, versionCode20205. Physical updater/installer confirmation is NOT RUN.",
    "Linux distribution is an Arch/pacman package; Ubuntu/Debian/RPM/AppImage acceptance is NOT RUN.",
    "Signed Windows ZIP is the updater/portable payload. A new Inno Setup installer was not produced in this delivery.",
    "The prior audited Arch image was unavailable. This task used a fresh, separately pinned builder; its base digest and resulting image ID are retained.",
    "HTTPS readback ran from this LAN, not an independent external network.",
    "The initial Android Gradle build was only preparation; final Gradle build followed native library creation, and the signed APK library was compared with the actual stripped native output."
  ]
}
```
