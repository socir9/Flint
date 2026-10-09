# Native navigation and layout 0.1.11

The Friends row is informational; only its Open button opens a private conversation.
The button retains keyboard and accessibility activation and identifies its friend.
Settings use the full window width beside their navigation. Private conversations
have no Members button or panel; community channel membership and its saved toggle
remain available. Application/helper versions advance together from 0.1.10 to 0.1.11.
No backend or shared contract changes.

All three actual Slint regressions failed on the original UI for the expected
reasons, then passed on the final Windows and Arch source. Both final source
matrices passed format, full workspace tests, strict all-target Clippy and package
version checks. Source hashes and process exits are in the accompanying JSON.
The retained earlier failures below are distinct from these final results.
Independent read-only review found no Critical or Important issues.

Synthetic evidence: [Windows settings](native-navigation-layout-011/windows-settings-1920.png),
[Windows DM](native-navigation-layout-011/windows-dm-1280.png),
[Windows Friends](native-navigation-layout-011/windows-friends-1280.png),
[Linux settings](native-navigation-layout-011/linux-settings-1920.png),
[Linux DM](native-navigation-layout-011/linux-dm-1280.png).

Commands ran from client/native. Windows uses scripts/native-cargo.ps1 with
ORBITCHAT_GSTREAMER_SDK=I:\orbi chat\.tmp\native-deps\gstreamer and
CARGO_TARGET_DIR=I:\OrbitChat-BuildCache\windows-native. Arch uses the local
orbitchat-slint-arch image, /workspace/client/native, CARGO_HOME=/cargo and
CARGO_TARGET_DIR=/build. Final suites set RUST_TEST_THREADS=1. No visible host GUI,
camera, microphone, audio, notifications, display socket or real profile is used.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo fmt --all -- --check",
      "environment": "Windows-10-10.0.26300-SP0; native source; RUST_TEST_THREADS=1; DISABLE_TELEMETRY=1; offscreen software renderer",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-navigation-layout-011-results.json",
      "exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --workspace --locked",
      "environment": "Windows-10-10.0.26300-SP0; native source; RUST_TEST_THREADS=1; DISABLE_TELEMETRY=1; offscreen software renderer",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-navigation-layout-011-results.json",
      "exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo clippy --workspace --all-targets --all-features --locked -- -D warnings",
      "environment": "Windows-10-10.0.26300-SP0; native source; RUST_TEST_THREADS=1; DISABLE_TELEMETRY=1; offscreen software renderer",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-navigation-layout-011-results.json",
      "exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "C:\\Users\\scr\\AppData\\Local\\Programs\\Python\\Python310\\python.exe scripts/test_package_version.py",
      "environment": "Windows-10-10.0.26300-SP0; native source; RUST_TEST_THREADS=1; DISABLE_TELEMETRY=1; offscreen software renderer",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-navigation-layout-011-results.json",
      "exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "cargo test --workspace --locked (navigation_layout_ui_tests; actual offscreen pointer/keyboard/layout checks)",
      "environment": "Synthetic Slint fixtures; settings sizes 1920x1080,1280x800,800x600; no host GUI or devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-navigation-layout-011/windows-settings-1920.png; windows-dm-1280.png; windows-friends-1280.png",
      "exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo fmt --all -- --check",
      "environment": "Linux-6.18.33.2-microsoft-standard-WSL2-x86_64-with-glibc2.44; native source; RUST_TEST_THREADS=1; DISABLE_TELEMETRY=1; offscreen software renderer",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-navigation-layout-011-results.json",
      "exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --workspace --locked",
      "environment": "Linux-6.18.33.2-microsoft-standard-WSL2-x86_64-with-glibc2.44; native source; RUST_TEST_THREADS=1; DISABLE_TELEMETRY=1; offscreen software renderer",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-navigation-layout-011-results.json",
      "exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo clippy --workspace --all-targets --all-features --locked -- -D warnings",
      "environment": "Linux-6.18.33.2-microsoft-standard-WSL2-x86_64-with-glibc2.44; native source; RUST_TEST_THREADS=1; DISABLE_TELEMETRY=1; offscreen software renderer",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-navigation-layout-011-results.json",
      "exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "/usr/sbin/python scripts/test_package_version.py",
      "environment": "Linux-6.18.33.2-microsoft-standard-WSL2-x86_64-with-glibc2.44; native source; RUST_TEST_THREADS=1; DISABLE_TELEMETRY=1; offscreen software renderer",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-navigation-layout-011-results.json",
      "exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "cargo test --workspace --locked (navigation_layout_ui_tests; actual offscreen pointer/keyboard/layout checks)",
      "environment": "Synthetic Slint fixtures; settings sizes 1920x1080,1280x800,800x600; no host GUI or devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-navigation-layout-011/linux-settings-1920.png; linux-dm-1280.png; linux-friends-1280.png",
      "exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "cargo test --locked --bin orbitchat navigation_layout_ui_tests -- --test-threads=1",
      "environment": "Owned Arch container; pre-fix source 0.1.10 plus regression definitions",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "Local .tmp/friends-settings-011/red-linux.json",
      "reason": "Expected RED: all three regressions failed for the reported row-click, DM width and settings width defects; final tests pass."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "cargo test --locked --bin orbitchat navigation_layout_ui_tests -- --test-threads=1",
      "environment": "First corrected UI run with PNG evidence enabled",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "Local .tmp/friends-settings-011/green-linux.json and green-linux.log",
      "reason": "Test-only PNG writer declared RGB for RGBA pixels; corrected to RGBA before final Windows/Linux suites."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -File client/native/scripts/native-cargo.ps1 test --locked --bin orbitchat navigation_layout_ui_tests -- --test-threads=1",
      "environment": "Initial wrapper invocation",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "Local .tmp/friends-settings-011/windows-tests-baseline.json",
      "reason": "PowerShell parameter binding rejected bare -- before tests started; corrected by passing CommandArguments as an array."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --workspace --locked",
      "environment": "First full run; default parallel test execution",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "Local client/native/artifacts/layout-011/linux/source-results-first.json and source-01-first.log",
      "reason": "Existing preview_reports_loading_cancels_promptly_and_keeps_errors_visible timed out waiting for native inline playback. It passed standalone, then the entire unchanged source suite passed with RUST_TEST_THREADS=1. No media code or timeout changed."
    }
  ],
  "limitations": [
    "Hosted GitHub CI NOT USED, per user instruction; no dispatch, rerun, polling or reliance on automatic jobs.",
    "Physical displays, audio/GPU/devices and interactive desktop accessibility NOT RUN; all UI evidence is synthetic and offscreen.",
    "Existing opt-in RTC, platform integration and actual-file media tests remain ignored by the default cargo suite; no backend/service change is part of this task.",
    "This report qualifies source 0.1.11. Signed packages, actual update acceptance and server publication are recorded separately in the release delivery evidence."
  ]
}
```

Feature source tested above is commit `c4148a493a0d397835be4ee7fc4349e9528a17ef`,
merged as `4190026`. A later release check exposed a pre-existing keyboard-test
issue; its correction and additional verification are in the
[follow-up report](native-navigation-ux-011.md). Product UI is unchanged by that follow-up.
