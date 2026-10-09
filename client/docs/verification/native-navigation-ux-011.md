# Native keyboard verification follow-up

The legacy --verify-ux check pressed Enter on every focused control while looking
for conversation rows. It therefore activated the emoji popup and returned focus
to the composer before reaching navigation. The genuine published 0.1.10 Arch
binary and the first Windows/Arch 0.1.11 builds reproduced this failure.

The fixture now presses Tab until the actual conversation row has its keyboard
focus outline, then presses Enter and requires the real select_scope callback.
Composer/emoji controls stay enabled; separate popup isolation and emoji checks
remain. The complete offscreen verification is now also a normal cargo regression.
No application interaction, package version, network or update behavior changes.

All four navigation/layout regressions and strict Clippy passed on Windows and
Arch. The actual Linux --verify-ux command and formatting also passed. Independent
read-only review confirmed the fixed fixture geometry and callback assertion.
Original feature evidence: [source report](native-navigation-layout-011.md).
The initial failed release attempts remain under initial-build-4190026; publication
requires rebuilt binaries from the final merged follow-up source.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --bin orbitchat navigation_layout_ui_tests -- --test-threads=1",
      "environment": "Local native Windows/MSVC/GStreamer",
      "result": "PASS",
      "source": "self-reported",
      "artifact": ".tmp/friends-settings-011/ux-followup-windows.log",
      "exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo clippy --workspace --all-targets --all-features --locked -- -D warnings",
      "environment": "Local native Windows/MSVC/GStreamer",
      "result": "PASS",
      "source": "self-reported",
      "artifact": ".tmp/friends-settings-011/ux-followup-clippy-windows.log",
      "exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --bin orbitchat navigation_layout_ui_tests -- --test-threads=1",
      "environment": "Owned orbitchat-layout-011 Arch container; no host display/devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": ".tmp/friends-settings-011/ux-followup-linux.log",
      "exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo clippy --workspace --all-targets --all-features --locked -- -D warnings",
      "environment": "Owned orbitchat-layout-011 Arch container; no host display/devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": ".tmp/friends-settings-011/ux-followup-clippy-linux.log",
      "exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "cargo run --locked --bin orbitchat -- --verify-ux",
      "environment": "Owned Arch offscreen Slint",
      "result": "PASS",
      "source": "self-reported",
      "artifact": ".tmp/friends-settings-011/ux-fixed-linux.log",
      "exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo fmt --manifest-path client/native/Cargo.toml --all -- --check",
      "environment": "Local PowerShell",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Local process exit 0",
      "exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "/tmp/orbitchat-layout-baseline-010/orbitchat-rust --verify-ux",
      "environment": "Fresh extraction of genuine published 0.1.10 Arch package in owned container",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "Local process output; baseline_exit_code=1",
      "reason": "Baseline reproduces the same keyboard-traversal harness failure as initial 0.1.11."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "orbitchat --verify-ux",
      "environment": "Initial optimized private 0.1.11 build at source 4190026",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client/native/artifacts/release-0.1.11/initial-build-4190026/windows-build-03.log",
      "reason": "Old harness activated the composer emoji popup while searching for conversation rows. The corrected test traverses Tab focus and activates only a real focused row."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "orbitchat --verify-ux",
      "environment": "Initial optimized private 0.1.11 build at source 4190026",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client/native/artifacts/release-0.1.11/initial-build-4190026/arch-build-03.log",
      "reason": "Old harness activated the composer emoji popup while searching for conversation rows. The corrected test traverses Tab focus and activates only a real focused row."
    }
  ],
  "limitations": [
    "Hosted CI NOT USED, per user request.",
    "No physical display, keyboard, media device or user profile accessed.",
    "Full Windows/Arch workspace suites for the unchanged product UI are recorded in native-navigation-layout-011.md; this follow-up changes verification code only.",
    "Final optimized builds, signed packages and actual updater/publication acceptance are separate delivery evidence."
  ]
}
```
