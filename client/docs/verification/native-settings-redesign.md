# Native settings and UI redesign evidence

Base: integration `a4266df61a7601d5c3f23a05257911157b789d61`.
Final local validation: 2026-10-07. The tested implementation was committed after
local execution; older manifest `head` fields identify the base, not a new head.
[Process records and package hashes](native-settings-results.json) retain their
local provenance. This is not hosted CI evidence.

[Behavior and actual UI previews](../NATIVE_SETTINGS.md).

## Local environment and reproducible commands

Commands below run from `client/native`. Windows used:

```powershell
$env:DISABLE_TELEMETRY='1'
$env:PYTHONIOENCODING='utf-8'
$env:CARGO_TARGET_DIR='I:/orbi chat/.worktrees/slint-rust-client/client/native/target'
$env:ORBITCHAT_GSTREAMER_SDK='I:/orbi chat/.worktrees/slint-rust-client/.tmp/native-deps/gstreamer'
$env:CARGO_BUILD_JOBS='12'
$env:CARGO_INCREMENTAL='0'
$env:CARGO_PROFILE_DEV_DEBUG='0'
$env:CARGO_PROFILE_TEST_DEBUG='0'
Remove-Item Env:ORBITCHAT_UPDATE_TRUST_FILE -ErrorAction SilentlyContinue
```

The Arch command used image `orbitchat-slint-arch`
(`sha256:9a0233a40cbf218ffa03463824fdba58c33559aafedebb00dc495d6dd6c942bb`),
repo bind to `/workspace`, target volume
`orbitchat-rust-ci-target-pr121-20261004:/build`, Cargo volume
`orbitchat-rust-ci-cargo-pr121-20261004:/cargo`, and private node volume
`orbitchat-rust-ci-settings-node:/workspace/client/node_modules`.
Workdir `/workspace/client/native`; `CARGO_TARGET_DIR=/build`, `CARGO_HOME=/cargo`,
`CARGO_BUILD_JOBS=6`, `CARGO_INCREMENTAL=0`, `CARGO_PROFILE_DEV_DEBUG=0`,
`CARGO_PROFILE_TEST_DEBUG=0`, `CC=clang`, `CXX=clang++`, `DISABLE_TELEMETRY=1`,
`ORBITCHAT_SOURCE_SHA=a4266df61a7601d5c3f23a05257911157b789d61`.
The Linux integration launcher used the same target/Cargo volume names through
`ORBITCHAT_NATIVE_TARGET_VOLUME` / `ORBITCHAT_NATIVE_CARGO_VOLUME`.
No host device/display sockets or privileged Docker mode were used.

## Failures diagnosed and corrected during final validation

The retained local logs under `artifacts/settings-redesign` include these initial
FAIL/interrupted runs; none is substituted with a fabricated PASS:

- Arch launch initially lacked `ORBITCHAT_SOURCE_SHA`; the image has no Git.
  Supplying the known base fixed environment setup (`arch-verification.log`).
- Pinned libwebrtc exports require `native::apm` and `native::yuv_helper`.
  Both platform compile errors were fixed; strict Clippy also caught a needless
  borrow and test-module placement (`windows-verification.log`, Arch v2 log).
- Optional software-only compilation hit Slint's zero-size CheckBox font sentinel;
  explicit positive font sizes fixed the glyph overflow. Unused updater startup
  inputs in that configuration now reject unsupported desktop startup flags.
  The unsuccessful build-script font override was removed.
- PTT/updater headless fixtures assumed the old action modal and temporary PTT
  state. They now use saved PTT and assert the full About settings route, including
  the pending microphone-test restart guard. An obsolete Windows verifier process
  was stopped while compiling after source fixes; its incomplete log is retained.
- The owned camera lifecycle test assumed fixed 640px frames. It now proves
  explicit 640x360 to 1280x720 replacement and 1280x720 after rejoin, keeping cleanup
  and stale-frame assertions. Both actual owned media suites passed afterward.
- The first clean Windows ZIP failed `--verify-media`: `videorate` was missing.
  The selected non-GPL plugin is now bundled with its actual DLL dependencies;
  rebuilt ZIP acceptance passes with the SDK removed. Portable verification now
  captures UTF-8 diagnostics from the GUI-subsystem binary instead of losing them.

Source review additionally fixed hidden-message acknowledgments, profile re-entry
and late responses, dropped slider/device saves, and pending microphone cancellation.
No backend, production or public binary/feed change was performed. Historical
release packages, unrelated worktrees and user profiles were retained. Both registered Windows apps were uninstalled as requested and their
absence was checked again after local validation. No automatic reinstall.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "scripts/native-cargo.ps1 -CommandArguments @(\"python\",\"scripts/verify.py\",\"--output\",\"artifacts/settings-redesign/windows-final.json\")",
      "environment": "Windows 11 Pro 10.0.26300; Rust 1.98.0; GStreamer 1.28.7; local development trust",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-settings-results.json: windows_quality (29 commands, all exit 0)"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo clippy --workspace --all-targets --no-default-features --locked -- -D warnings; cargo clippy --workspace --all-targets --no-default-features --features desktop --locked -- -D warnings",
      "environment": "Same local Windows toolchain",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-settings-results.json: windows-software-fixed and windows-desktop"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "ORBITCHAT_NATIVE_PROFILE=debug; scripts/verify-windows-api.ps1",
      "environment": "Owned native Windows Postgres/Redis/MinIO/LiveKit/backend; headless Slint; synthetic clients/devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/settings-redesign/windows-integration-final.log; artifacts/owned-media/51ecaeabe8a2/process.json",
      "reason": "Parent command exit 0; actual API/UI and both owned lifecycle tests ran. Decoded PCM 212640 samples, 47 RGBA frames with 47 distinct hashes."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "python scripts/package.py windows; python scripts/verify-windows-package.py",
      "environment": "Complete ZIP extracted into owned temporary directory; SDK removed from PATH",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-settings-results.json: windows-package-final, windows-portable-final, portable and packages"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker run [mounts and environment below] orbitchat-slint-arch bash scripts/verify-arch.sh",
      "environment": "Local Arch Docker; Rust 1.99.0; no host display/devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-settings-results.json: arch_quality (24 commands) and all arch process_manifests",
      "reason": "Parent command exit 0. Includes real pacman updater transaction, package/install/start/uninstall, private D-Bus/Xvfb controls, native dependencies and CPU Vulkan llvmpipe rendering."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "python scripts/verify-ci-backend.py",
      "environment": "Fresh owned Compose fixture and local Arch acceptance container; release binary; synthetic media",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/settings-redesign/arch-integration.log; artifacts/owned-media/cf02280fb6b2/process.json",
      "reason": "Parent command exit 0; actual API/UI and both owned lifecycle tests ran. Decoded PCM 152640 samples, 37 RGBA frames with 37 distinct hashes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "python scripts/audit-dependencies.py",
      "environment": "Local Arch Docker; unfiltered RustSec and retained npm tool locks",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "native-settings-results.json: dependency_audit"
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "visual",
      "command": "orbitchat.exe --snapshot OUTPUT WIDTH HEIGHT SCENE 1; inspect PNGs at 800/1280/1440 widths",
      "environment": "Actual Slint software renderer; synthetic fixture data",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/docs/images/native-settings; artifacts/settings-redesign/previews-validated; previews-final; previews-polished"
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "client",
      "command": "Run registered native unins000.exe /VERYSILENT /SUPPRESSMSGBOXES /NORESTART /LOG=...; run registered Uninstall OrbitChat.exe /currentuser /S; verify Installed Apps entries, executables and owned leftover shortcut absent",
      "environment": "Local user installations only; both uninstallers exit 0",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/settings-redesign/uninstall; native-settings-results.json: uninstalled",
      "reason": "Preserved profiles and historical releases; no automatic reinstall."
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "client",
      "command": "Read-only review of route guards, preference coalescing, microphone cancellation and final regression/packaging changes",
      "environment": "Independent source review",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Review recorded in task; no Critical/Important blocker"
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "client",
      "command": "Physical microphone/camera/playout/capture and acoustic echo acceptance",
      "environment": "Host devices",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Headless-only policy; synthetic checks cannot establish physical device interoperability or acoustic quality."
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "client",
      "command": "Real Wayland/PipeWire desktop, physical audio/camera and AMD/Intel hardware rendering",
      "environment": "Physical Linux desktop",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "No physical desktop/device session used; tested rendering is llvmpipe CPU, not a hardware GPU result."
    }
  ],
  "limitations": [
    "HOSTED_CI NOT USED FOR VALIDATION. No workflow dispatch or retry. Any automatic CI after push is not a validation source.",
    "Local packages are development-profile verification artifacts, version 0.1.1; no new signed Setup, live release/feed or production server change.",
    "Private production signing/real OS-device acceptance are not claimed; platform-specific ignored tests are recorded in raw logs.",
    "Only code tests from the final validation phase are included; earlier work used headless UI renders."
  ]
}
```
