# Recorded task timings

Final readback: [PR #183](https://github.com/socir9/OrbitChat/pull/183) remains OPEN.
Windows/Linux hosted jobs did not start because of the Actions budget, as recorded
in runs [38582139363](https://github.com/socir9/OrbitChat/actions/runs/38582139363),
[38582139278](https://github.com/socir9/OrbitChat/actions/runs/38582139278) and
[38582139204](https://github.com/socir9/OrbitChat/actions/runs/38582139204).
Local final branch whitespace and PR evidence-structure checks passed; their
additional process receipts are `final-branch-diff.json` and
`pr-evidence-structure.json` in the evidence directory. They do not promote local
results to CI authority. A single generated HTML whitespace line was normalized.

Window (explicit task boundaries): 2895.434s; measured command coverage: 996.881s; outside measurements: 1898.554s.

Unmeasured time includes analysis, editing, transfers and unrecorded operations; it is not idle time.

| Step | Seconds | Outcome |
| --- | ---: | --- |
| baseline-check | 207.141 | PASS |
| zip-controls-online | 203.516 | PASS |
| desktop-ui-existing-targets | 125.797 | PASS |
| android-check | 102.782 | FAIL |
| client-unit-final-locked | 93.859 | PASS |
| client-unit-fixed | 87.875 | PASS |
| android-headless | 74.141 | PASS |
| client-unit | 73.391 | FAIL |
| desktop-ui-final | 52.672 | PASS |
| review-unit | 52.343 | PASS |
| chat-check-fixed | 40.687 | PASS |
| android-check-fixed | 35.532 | PASS |
| appearance-check | 17.203 | PASS |
| chat-check | 16.906 | FAIL |
| final-check | 15.422 | PASS |
| android-check-review | 14.688 | PASS |
| avatar-check | 14.297 | PASS |
| android-check-final | 3.485 | FAIL |
| desktop-ui | 0.766 | FAIL |
| client-unit-final | 0.360 | FAIL |
| source-manifest | 0.250 | PASS |
| zip-controls | 0.172 | FAIL |
| new-rust-format | 0.094 | PASS |
| diff-check | 0.078 | PASS |

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"check\", \"--offline\", \"--locked\", \"--target\", \"aarch64-linux-android\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--lib\", \"--timings\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\gui-zip-integration-evidence\\android-check-final.json",
      "reason": "Process exited 101; retained, including failures preceding fixes."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"check\", \"--offline\", \"--locked\", \"--target\", \"aarch64-linux-android\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--lib\", \"--timings\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\gui-zip-integration-evidence\\android-check-fixed.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"check\", \"--offline\", \"--locked\", \"--target\", \"aarch64-linux-android\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--lib\", \"--timings\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\gui-zip-integration-evidence\\android-check-review.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"check\", \"--offline\", \"--locked\", \"--target\", \"aarch64-linux-android\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--lib\", \"--timings\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\gui-zip-integration-evidence\\android-check.json",
      "reason": "Process exited 101; retained, including failures preceding fixes."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"run\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/android/preview/Cargo.toml\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\gui-zip-integration-evidence\\android-headless.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"check\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--timings\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\gui-zip-integration-evidence\\appearance-check.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"check\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--timings\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\gui-zip-integration-evidence\\avatar-check.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"check\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--timings\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\gui-zip-integration-evidence\\baseline-check.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"check\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--timings\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\gui-zip-integration-evidence\\chat-check-fixed.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"check\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--timings\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\gui-zip-integration-evidence\\chat-check.json",
      "reason": "Process exited 101; retained, including failures preceding fixes."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--lib\", \"--bin\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"--timings\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\gui-zip-integration-evidence\\client-unit-final-locked.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--lib\", \"--bin\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"--timings\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\gui-zip-integration-evidence\\client-unit-final.json",
      "reason": "Process exited 101; retained, including failures preceding fixes."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--lib\", \"--bin\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"--timings\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\gui-zip-integration-evidence\\client-unit-fixed.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--lib\", \"--bin\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"--timings\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\gui-zip-integration-evidence\\client-unit.json",
      "reason": "Process exited 101; retained, including failures preceding fixes."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--test\", \"gui_zip_ui\", \"--test\", \"settings_scroll\", \"--test\", \"live_volume\", \"--test\", \"chat-history-scroll\", \"--test\", \"call-feedback\", \"--test\", \"emoji-rendering\", \"--features\", \"synthetic-media-tests\", \"--timings\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\gui-zip-integration-evidence\\desktop-ui-existing-targets.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--test\", \"gui_zip_ui\", \"--features\", \"synthetic-media-tests\", \"--timings\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\gui-zip-integration-evidence\\desktop-ui-final.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--test\", \"gui_zip_ui\", \"--test\", \"settings_scroll\", \"--test\", \"live_volume\", \"--test\", \"chat-history-scroll\", \"--test\", \"attachment-click\", \"--test\", \"attachment-ui\", \"--features\", \"synthetic-media-tests\", \"--timings\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\gui-zip-integration-evidence\\desktop-ui.json",
      "reason": "Process exited 101; retained, including failures preceding fixes."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"git\", \"diff\", \"--check\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\gui-zip-integration-evidence\\diff-check.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"check\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"--timings\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\gui-zip-integration-evidence\\final-check.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"rustfmt\", \"--check\", \"--edition\", \"2021\", \"--config\", \"skip_children=true,reorder_modules=false\", \"screenshare/src/appearance.rs\", \"screenshare/src/sidebar_image.rs\", \"screenshare/src/chat/conversation.rs\", \"screenshare/src/chat/avatar_cache.rs\", \"screenshare/tests/gui_zip_ui.rs\", \"screenshare/tests/flint-parity/build.rs\", \"screenshare/tests/flint-parity/src/main.rs\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\gui-zip-integration-evidence\\new-rust-format.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"--timings\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\gui-zip-integration-evidence\\review-unit.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\", \"screenshare/scripts/check-flint-reference.py\", \"G:\\\\pobrane\\\\flint-gui.zip\", \"--manifest-only\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\gui-zip-integration-evidence\\source-manifest.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"run\", \"--locked\", \"--manifest-path\", \"screenshare/tests/flint-parity/Cargo.toml\", \"--\", \"--zip-controls\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\gui-zip-integration-evidence\\zip-controls-online.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"run\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/tests/flint-parity/Cargo.toml\", \"--\", \"--zip-controls\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare\\docs\\gui-zip-integration-evidence\\zip-controls.json",
      "reason": "Process exited 101; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "Platform checks",
      "environment": "Available Docker image: Rust 1.85.1 / Clang 18; no Clang 21, pkg-config or FFmpeg",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "The measured local Linux toolchain is too old for the pinned native client; Linux runtime and build validation were not performed."
    }
  ],
  "limitations": [
    "Unmeasured time includes analysis, editing, transfers and unrecorded operations; it is not idle time.",
    "Windows headless software-renderer tests and ARM64 Android cargo check do not establish native Linux, installed APK or physical-device acceptance.",
    "The parity command used FLINT_REFERENCE_ROOT=I:/flint-reference-audit-1ff2f163bf1a4d1e92c52894b1ecf061/flint-gui and compared 36 new-control states, not the entire app or Qt renderer.",
    "Native Windows MSVC, Rust stable, Slint 1.18.1; isolated temporary preference files and synthetic media only. Android SDK35/NDK27.2.12479018 were used for ARM64 check.",
    "The real FastAPI/MinIO transfer unit remains ignored: no disposable real-backend fixture was configured. Mock/adapter regressions are not production API acceptance.",
    "No host GUI, microphone, camera, screen capture, signed APK installation, update installation, production deployment or release publication was performed.",
    "All initial FAIL receipts are retained. Existing pulse_source dead-code warning predates this change. Formatting was checked for new Rust modules; legacy whole-file formatting debt was not rewritten.",
    "Hosted CI status and any merge blockers are reported in the pull request; local receipts cannot satisfy GitHub machine-evidence gates."
  ]
}
```
