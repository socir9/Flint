# Flint Arch name - 2026-10-11

Flint Arch package name: flint-chat 0.2.4-2, command flint, menu Flint.
Official Arch flint is the numerical library: https://archlinux.org/packages/extra/x86_64/flint/

One actual owned pacman fixture migrated, rolled back and reinstalled the package.
Mathematical flint and profile data remained unchanged. Legacy binary aliases
retain updater interfaces; only the new/legacy native package names and bounded
owned paths are accepted. Links/hooks/other-package files remain forbidden.

Local: I:/orbi chat/screenshare/artifacts/Flint-0.2.4/flint-chat-0.2.4-2-x86_64.pkg.tar.zst
Install: sudo pacman -U ./flint-chat-0.2.4-2-x86_64.pkg.tar.zst
One manual naming transition; existing signed immutable 0.2.4 feed retained.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:/Python312/python.exe\",\"I:/orbi chat/.codex/flint-arch-name-task/package.py\"]",
      "environment": "Owned Arch Docker, normal pacman dependency/signature/download policy, no host GUI/devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-arch-name-evidence/flint-package.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:/Python312/python.exe\",\"I:/orbi chat/.codex/flint-arch-name-task/build-linux.py\"]",
      "environment": "Owned Arch Docker, normal pacman dependency/signature/download policy, no host GUI/devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-arch-name-evidence/linux-build-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:/Python312/python.exe\",\"I:/orbi chat/.codex/flint-arch-name-task/build-linux.py\"]",
      "environment": "Owned Arch Docker, normal pacman dependency/signature/download policy, no host GUI/devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-arch-name-evidence/linux-build.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:/Python312/python.exe\",\"I:/orbi chat/.codex/flint-arch-name-task/migrate.py\"]",
      "environment": "Owned Arch Docker, normal pacman dependency/signature/download policy, no host GUI/devices",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/flint-arch-name-evidence/pacman-migration-v2.json",
      "reason": "Fixture capabilities prevented normal download directory access; ordinary Docker capabilities passed without disabling pacman sandbox."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:/Python312/python.exe\",\"I:/orbi chat/.codex/flint-arch-name-task/migrate.py\"]",
      "environment": "Owned Arch Docker, normal pacman dependency/signature/download policy, no host GUI/devices",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/flint-arch-name-evidence/pacman-migration-v3.json",
      "reason": "Fixture expected querying a virtual provides name to fail; corrected provider-name assertion passed v4."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:/Python312/python.exe\",\"I:/orbi chat/.codex/flint-arch-name-task/migrate.py\"]",
      "environment": "Owned Arch Docker, normal pacman dependency/signature/download policy, no host GUI/devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-arch-name-evidence/pacman-migration-v4.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"C:/Python312/python.exe\",\"I:/orbi chat/.codex/flint-arch-name-task/migrate.py\"]",
      "environment": "Owned Arch Docker, normal pacman dependency/signature/download policy, no host GUI/devices",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/flint-arch-name-evidence/pacman-migration.json",
      "reason": "Fixture lacked CHOWN for download sandbox."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\",\"build\",\"--offline\",\"--locked\",\"--release\",\"--manifest-path\",\"screenshare/Cargo.toml\",\"-p\",\"orbitchat-release\"]",
      "environment": "Windows authority",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-arch-name-evidence/windows-authority-final.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\",\"build\",\"--offline\",\"--locked\",\"--release\",\"--manifest-path\",\"screenshare/Cargo.toml\",\"-p\",\"orbitchat-release\"]",
      "environment": "Windows authority",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-arch-name-evidence/windows-authority.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "Full UI/backend/media/hosted CI suites",
      "environment": "Package rename only",
      "result": "SKIPPED",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Bounded request; one archive case and one real package migration case run."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "Full UI/backend/media/hosted CI suites",
      "environment": "Package rename only",
      "result": "SKIPPED",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Bounded request; one archive case and one real package migration case run."
    }
  ],
  "limitations": [
    "Real isolated Arch install, migration, rollback and reinstall; no host package database/GUI touched.",
    "Official mathematical flint library and profile sentinel unchanged.",
    "Package flint-chat, command flint, menu Flint; legacy binary/profile identities retained.",
    "Windows/Android payloads unchanged.",
    "Current signed immutable native 0.2.4 feed stays for legacy clients; naming migration uses one manual pacman installation.",
    "No new PGP signer; normal local pacman policy plus HTTPS/SHA256 delivery."
  ]
}
```
