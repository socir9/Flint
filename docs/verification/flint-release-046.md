## Summary

Flint desktop 0.2.46

```text
fresh signed manifest -> version and distribution checks -> recheck cached bytes or download
Windows staging -> verify old and new packages -> explicit handoff -> independent apply checks
```

- Reuse an intact package across restarts only after checking the exact signed envelope, size and both digests. Retain updater trust checks and rollback protection.
- Avoid redundant ZIP passes, overlap independent Windows signature checks and move optional metadata reconciliation off the UI thread after startup acknowledgement.
- Archive dependency notices together on Windows, keeping their contents, inventory, UI and media notices. Start the Linux background check after two seconds.

## Evidence

With the signed 0.2.45 target, three Windows trials per path averaged 9.28 s versus 7.40 s for a fresh download and verification. Mean time from helper preparation to restart readiness fell from 32.16 s to 22.41 s. All six controlled restarts were cancelled before swapping files. Three repeat scans per platform transferred zero package bytes. Mean repeat checks took 5.68 s on Windows and 0.86 s on Arch.

## Merge Danger

Desktop updater and packaging changes. Keep the prior signed manifest and immutable packages for rollback. Existing clients use their installed helper to obtain this release. New updater behavior applies after upgrade.

## Contract/coordination updates

The bundled helper adds a controlled Windows handoff command. Existing helper commands remain supported. No backend, signing identity or Android changes.

## Acceptance criteria and remaining limitations

Local checks cover tamper detection, version floors, single-click workflow, rejection during active calls or transfers, and cancellation. The target for total time through restart remains unverified.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p orbitchat-update-core -p orbitchat-update",
      "environment": "Windows MSVC",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "tests045-windows.log"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --bin screenshare -- updates::tests",
      "environment": "Windows MSVC",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "windows-045-ui.log"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo run --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --example updates-preview",
      "environment": "Windows MSVC",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "windows-045-preview.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p orbitchat-update-core -p orbitchat-update",
      "environment": "Arch Linux container with bundled fonts",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "tests045-linux.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --bin screenshare -- updates::tests",
      "environment": "Arch Linux container with bundled fonts",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "linux-045-ui.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo run --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --example updates-preview",
      "environment": "Arch Linux container with bundled fonts",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "linux-045-preview.log"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "python -m unittest discover -s screenshare/scripts -p test_package_runtime.py -v",
      "environment": "Local Python packaging fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "package-tests.log"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p orbitchat-update-core --test authority -- real_private_self_signed_fixture_requires_exact_policy_and_digest --ignored",
      "environment": "MSVC with the signed 0.2.45 updater fixture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "signed-045.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "arch_native --ignored --exact actual_pacman_install_start_rollback_interruption_and_uninstall",
      "environment": "Isolated Arch container, private build with synthetic test packages",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "arch-isolated.log",
      "reason": "Fixture and verifier trust profiles differed. Reran with the dedicated fixture build."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "arch_native --ignored --exact actual_pacman_install_start_rollback_interruption_and_uninstall",
      "environment": "Isolated Arch container with fixture build, no network",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "arch-fixture.log"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "orbitchat-update download <isolated-store> 0.2.44 --progress (twice per store, three new stores)",
      "environment": "Local optimized helper with signed desktop 0.2.45 feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "cache045-windows.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "orbitchat-update download <isolated-store> 0.2.44 --progress (twice per store, three new stores)",
      "environment": "Local optimized helper with signed desktop 0.2.45 feed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "cache045-linux.log"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "Compare prepare-windows plus handoff-prepared-windows with handoff-staged-windows --controlled-handoff on owned 0.2.44 runtimes. Cancel at handoff-ready in all six trials.",
      "environment": "MSVC, local copies, signed 0.2.45 package, no install",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "handoff045.log"
    }
  ],
  "limitations": [
    "Checks on e53f2629 plus this patch before the version bump. Public package checks and clean release builds follow the merge.",
    "No live user installation or interactive startup measurement. Measurements exclude the final swap, restart and UI-side verifier. Concurrent compilation can affect timing.",
    "Skipped the certificate removal and legacy 0.2.4 migration fixtures. The isolated Arch package test covered rollback and recovery with synthetic executables.",
    "Earlier iterations included a failing repeat-download regression, a type mismatch, an exited test owner and an obsolete feed version expectation. The final checks used a live owned test process and the matching signed channel."
  ]
}
```
