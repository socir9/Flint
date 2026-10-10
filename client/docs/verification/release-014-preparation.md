# Native 0.1.14 source preparation

Based on integration `65fe21e5bb7f33bd40e045d2e42fd445d41bd5dc`. Only app/helper/lock versions change from 0.1.13 to 0.1.14; backend and contracts are unchanged.

The deployment inspection verified identical 87 backend Python files and 14 migration files, database revision 20261009_0013, and ready database/Redis/storage/LiveKit components. No API restart or database update is needed.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "python client/native/scripts/test_package_version.py",
      "environment": "Local Windows; PowerShell; native worktree; no credentials",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Local tool output exit 0",
      "reason": "1 existing staged Arch package-version test passed."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo metadata --locked --offline --no-deps --format-version 1; assert orbitchat and orbitchat-update versions equal 0.1.14",
      "environment": "Local Windows; PowerShell; native worktree; no credentials",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Local tool output exit 0",
      "reason": "Both workspace package versions match the frozen lockfile."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo fmt --all -- --check",
      "environment": "Local Windows; PowerShell; native worktree; no credentials",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Local tool output exit 0",
      "reason": "Formatting unchanged."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo build --workspace --release --locked; headless runtime and Arch package checks",
      "environment": "Owned Arch Docker container",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none at preparation stage",
      "reason": "Full release verification follows the reviewed preparation commit."
    }
  ],
  "limitations": [
    "Source preparation is not full Windows/Linux build, signed package, production, physical GPU/media or hosted CI validation.",
    "An initial preparation script used the wrong cwd and failed before edits; it was corrected and all listed checks were rerun.",
    "An initial internal health probe used a disallowed Host header and returned HTTP 400; canonical public HTTPS readiness subsequently returned ready."
  ]
}
```
