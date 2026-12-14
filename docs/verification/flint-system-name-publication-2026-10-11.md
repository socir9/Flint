# Flint system name publication — 2026-10-11

[PR161](https://github.com/socir9/OrbitChat/pull/161) merged into integration as
`95ea32228dc40056b86b7e565f104aac7c1506bb`. Installer source/provenance is clean
commit `361b08d9c9e4f12e8aca6a4fdbc7f45a998a5550`.

Published signed native desktop 0.2.3 and the newly restored signed Windows
installer with real Flint product metadata. CAS replaced only the 0.2.2 feed pointer,
retained rollback releases and restored feed/root ownership. The existing local
0.2.2 app's real Start shortcut and Installed Apps name now show Flint without
replacing its runtime. Existing metadata-sync evidence was backed up before the
signed metadata-only worker ran; exact name/version/path readback passed.

Android is the unchanged final signed `dev.flint` 0.2.2 APK: launcher label Flint,
normal `https://ghostdrive.zapto.org/api/v1/` server, public readiness passed.
Full streamed public installer/native/Android bytes match the signed local release.
No backend/service restart. Historical packages/evidence are retained.

- [Downloads](https://ghostdrive.zapto.org/native/downloads/0.2.3/)
- [Flint Windows installer](https://ghostdrive.zapto.org/native/installers/0.2.3/Flint-Setup-0.2.3-x86_64.exe)
- Local files: `I:\Flint-instalacja-0.2.3` (Flint Setup, Arch package and unchanged APK).

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "[\"C:/Python312/python.exe\",\".codex/flint-name-task/public-readback.py\"]",
      "environment": "Streamed public native Windows/Arch hashes, signed current and 0.2.2/0.2.1/0.2.0/0.1.14 rollback metadata; no duplicate downloaded files",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-system-name-evidence/public-process-v2.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "[\"C:/Python312/python.exe\",\".codex/flint-name-task/installer-readback.py\"]",
      "environment": "Streamed HTTPS installer + unchanged Android APK, same bytes as actual signed local artifacts",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-system-name-evidence/installer-public-process.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"pwsh\",\"-NoProfile\",\"-File\",\".codex/flint-name-task/rename-installed-metadata.ps1\"]",
      "environment": "Signed native 0.2.3 metadata-only worker, exact existing completed current 0.2.2 transaction, original sync record backed up; no runtime replacement",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-system-name-evidence/installed-name-process.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "[\"C:/Python312/python.exe\",\".codex/flint-name-task/local-files.py\"]",
      "environment": "I:/Flint-instalacja-0.2.3; existing package/APK/installer hardlinks verified with SHA-256",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-system-name-evidence/local-files-process.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "[\"C:/Python312/python.exe\",\".codex/flint-name-task/public-readback.py\"]",
      "environment": "Initial helper-path preparation attempt",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/flint-system-name-evidence/public-process.json",
      "reason": "Helper generation had a Windows quoting error, leaving the script absent; corrected before successful HTTPS verification."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "C:/Python312/python.exe .codex/flint-name-task/publish-client.py (SSH credential on stdin); existing activate-native-feed.py --expected-current-sha256 ba7da55ca7570629cffd3e8c9fd7ae3ce188eebfa77227da49b76e7ab8fac16b --activate",
      "environment": "Verified SSH host 192.168.1.16, existing signed CAS publisher, exact feed owners restored; no backend restart",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-system-name-evidence/SERVER_PUBLICATION.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "Initial C:/Python312/python.exe .codex/flint-name-task/publish-client.py validation, before activation",
      "environment": "Existing publisher inspected the retained 0.2.2 rollback package",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/flint-system-name-evidence/server-links-correction.json",
      "reason": "Earlier additive downloads/0.2.2 used hardlinks that the existing publisher forbids. Validation exited 1 before feed activation; replaced only those own download aliases with byte-identical ordinary files and verified original signed release hashes/link counts."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "C:/Python312/python.exe .codex/flint-name-task/publish-installer.py (SSH credential on stdin)",
      "environment": "New root-owned /native/installers/0.2.3 and downloads/0.2.3 only; ordinary file with link count 1; SHA-256 before/after activation",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-system-name-evidence/INSTALLER_PUBLICATION.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "docker run zricethezav/gitleaks:v8.24.2 git --log-opts=361b08d9c9e4f12e8aca6a4fdbc7f45a998a5550..d2b046ea7bbd8d2758b8c18f409f3257207299b8 --redact",
      "environment": "Read-only source/Git mounts, no network; source-receipt public hashes",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "none - described here",
      "reason": "One generic-api-key finding was a 64-hex public SHA-256 of windows-authenticode-sign.ps1. Recomputed the exact checksum and verified its source-receipt meaning before allowing only its exact commit/file/line fingerprint."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "C:/Python312/python.exe .codex/flint-name-task/verify-public-checksum-finding.py; docker run zricethezav/gitleaks:v8.24.2 git --log-opts=8449adfe29942be423585bd1894b41d0a07b9640..d2b046ea7bbd8d2758b8c18f409f3257207299b8 --redact --gitleaks-ignore-path /public-checksum.ignore",
      "environment": "Exact reproduced public source checksum fingerprint only, no broad rule suppression",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "none - verified root tool exit 0; no secrets retained"
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "client",
      "command": "Graphical Windows Start search and installer upgrade execution",
      "environment": "Windows desktop",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Host GUI prohibited; exact real shortcut/Installed Apps name readback is PASS independently."
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "client",
      "command": "Physical Arch pacman install and desktop search",
      "environment": "Physical Arch desktop",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "No physical Arch desktop supplied; actual package/menu-entry checks passed in the owned headless build."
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
      "reason": "Explicit owner instruction."
    }
  ],
  "limitations": [
    "Native desktop and Windows installer are 0.2.3; independent Android remains the same signed 0.2.2 APK already labelled Flint and connected to the normal production API.",
    "Actual installed local app retains version 0.2.2 and its runtime while Start and Installed Apps display Flint; no process-stop API or GUI was invoked for the rename.",
    "HTTPS validation is from the local LAN, not independent internet RTC acceptance. Previous physical phone chat/call evidence remains separate.",
    "Rollback metadata/artifacts are retained. Server downloads require ordinary files; local hardlinks alone avoid duplicated binary storage.",
    "No backend, DB, media service, contract or production configuration change/restart.",
    "Unrelated concurrent deletions of other coordination/superpowers documents in the root worktree were observed during integration sync and preserved; this task does not stage or restore them."
  ]
}
```
