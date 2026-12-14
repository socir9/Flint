# Flint 0.2.25-17 verification

The installed 0.2.25-16 binary matched the previous package. Its Winit backend
could not forward native file drops. The Linux client now selects Qt, with the
required runtime dependencies and an offscreen native drop regression.

Passed: native Qt event delivery/rejection while logged out; 38 desktop unit
tests; login UI restart without the preference marker, logout and unchecked
Remember me; Settings/chat layout checks; secure cookie reconstruction from the
production encrypted store; two synthetic Wayland streams with mismatched
monitor-mode dimensions; release build; Arch packaging and binary hash checks.

The actual saved login was present and unexpired. The reported live login failure
was not independently reproduced: startup now discovers saved server sessions
without the UI marker and retries temporary connection errors. Server validation
is still mandatory. No claim of a verified live production login or call is made.

Package SHA-256: `097b5f41d23fac6b08e6852d512b50f513a9bad972217171b5cf4baf7dfe85a2`.
Packaged app/helper bytes match the release build. Qt6 libraries resolve.
The release binary also passed `--verify-ui` using the headless software probe.

Prior revision receipts remain in `screenshare/docs/local-session-drop-evidence/`.
The current verification script is retained alongside the new receipts.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "QT_QPA_PLATFORM=offscreen cargo test --locked --offline --manifest-path screenshare/Cargo.toml -p screenshare --test native_file_drop -- --ignored --nocapture",
      "environment": "Arch Linux; isolated workspace; DISABLE_TELEMETRY=1; cached native WebRTC SDK",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/native-runtime-evidence/native-drop.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --offline --manifest-path screenshare/Cargo.toml -p screenshare --lib -- --skip network::api",
      "environment": "Arch Linux; isolated workspace; DISABLE_TELEMETRY=1; cached native WebRTC SDK",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/native-runtime-evidence/desktop-unit.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --offline --manifest-path screenshare/Cargo.toml -p screenshare --test remember_me --test settings_scroll --test ui_layout",
      "environment": "Arch Linux; isolated workspace; DISABLE_TELEMETRY=1; cached native WebRTC SDK",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/native-runtime-evidence/ui-session.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --offline --manifest-path screenshare/Cargo.toml -p screenshare --lib saved_secure_cookie_is_reloaded_without_login_preferences",
      "environment": "Arch Linux; isolated workspace; DISABLE_TELEMETRY=1; cached native WebRTC SDK",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/native-runtime-evidence/cookie-restore.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --offline --manifest-path screenshare/Cargo.toml -p screenshare --lib wayland_direct::tests::",
      "environment": "Arch Linux; isolated workspace; DISABLE_TELEMETRY=1; cached native WebRTC SDK",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/native-runtime-evidence/capture-pipeline.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo build --locked --offline --release --manifest-path screenshare/Cargo.toml -p screenshare -p orbitchat-update",
      "environment": "Arch Linux; isolated workspace; DISABLE_TELEMETRY=1; cached native WebRTC SDK",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/native-runtime-evidence/release.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "python3 screenshare/scripts/package-runtime.py stage-arch --binary /home/blender/Downloads/screenshare/integration-work/OrbitChat-integration/screenshare/target/release/screenshare --helper /home/blender/Downloads/screenshare/integration-work/OrbitChat-integration/screenshare/target/release/orbitchat-update --output /home/blender/Downloads/screenshare/integration-work/fix-native-runtime/runtime",
      "environment": "Arch Linux; isolated workspace; DISABLE_TELEMETRY=1; cached native WebRTC SDK",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/native-runtime-evidence/stage.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "python3 screenshare/scripts/package-arch.py --input /home/blender/Downloads/screenshare/integration-work/fix-native-runtime/runtime --output /home/blender/Downloads/screenshare/integration-work/fix-native-runtime/package",
      "environment": "Arch Linux; isolated workspace; DISABLE_TELEMETRY=1; cached native WebRTC SDK",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/native-runtime-evidence/package.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "python3 /tmp/flint17-verify-package.py",
      "environment": "Arch Linux; isolated workspace; DISABLE_TELEMETRY=1; cached native WebRTC SDK",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/native-runtime-evidence/verify-package.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "NOT RUN \u2014 cargo test --workspace --locked --manifest-path screenshare/Cargo.toml --all-targets",
      "environment": "No Windows runner in this task",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none \u2014 not run",
      "reason": "User requested the main Arch package only."
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "integration",
      "command": "NOT RUN \u2014 restart the installed app against production, then make a two-person screen share",
      "environment": "Deployed server and physical desktop",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none \u2014 not run",
      "reason": "Workspace cannot access the service or host capture; even local fixture socket binds are denied."
    }
  ],
  "limitations": [
    "Native drop was tested using offscreen Qt events; no host file-manager interaction was performed.",
    "Encrypted session loading, cookie reconstruction, UI restoration and logout were checked; live server refresh acceptance is unverified.",
    "Screen capture tests use synthetic FFmpeg frames, including dimensions different from monitor metadata; no physical monitor or peer call was accessed.",
    "Windows and Android builds were not run. Existing server and Android-specific source files were not modified.",
    "No signed updater release or server deployment was performed."
  ]
}
```
