## Summary

Arch makepkg produced an extra debug package when packaging the prebuilt Rust
release. Disable additional stripping/debug splitting so the packager receives
one canonical artifact and retains the exact compiler bytes. Client/backend code
and the signed Windows artifact are unchanged. Independent static review found
no blocker. Further tests skipped at the owner's explicit request.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "python screenshare/scripts/package-arch.py --input screenshare/artifacts/release-0.2.0/arch-runtime-v3 --output screenshare/artifacts/release-0.2.0/arch-package-v4",
      "environment": "Owned pinned Arch container; makepkg executed as UID10001; prebuilt release binaries; DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/screenshare-0.2.0/local-process/package-arch-linux-v4.json",
      "reason": "Actual process exit0; one canonical package produced, source SHA256 checks passed, no additional stripping/debug package."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "python screenshare/scripts/package-arch.py --input screenshare/artifacts/release-0.2.0/arch-runtime-v3 --output screenshare/artifacts/release-0.2.0/arch-package",
      "environment": "Previous default makepkg configuration",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/artifacts/verification/package-arch-linux-v3.json",
      "reason": "Default makepkg generated a second debug archive; packager rejected two candidates. Recipe now disables debug splitting/stripping."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "Further application/packaging tests",
      "environment": "Existing Windows release already built/signed",
      "result": "SKIPPED",
      "source": "self-reported",
      "artifact": "docs/verification/screenshare-integration-2026-10-10.md",
      "reason": "Owner requested skipping further tests. Change affects Arch recipe only; compiled application and Windows artifact unchanged."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "Further runtime/install/media tests",
      "environment": "Linux release0.2.0",
      "result": "SKIPPED",
      "source": "self-reported",
      "artifact": "docs/verification/screenshare-integration-2026-10-10.md",
      "reason": "Owner requested skipping further tests. Actual package creation completed; earlier Linux/Windows application suites remain recorded."
    }
  ],
  "limitations": [
    "Packaging fix received independent static review; no additional tests were run.",
    "Hosted Actions account budget blocks jobs before execution, as recorded in PR152.",
    "No actual installed GUI upgrade or physical media acceptance claimed."
  ]
}
```
