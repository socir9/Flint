# Recorded task timings

Window (explicit task boundaries): 3207.878s; measured command coverage: 1917.822s; outside measurements: 1290.056s.

Unmeasured time includes analysis, editing, transfers and unrecorded operations; it is not idle time.

| Step | Seconds | Outcome |
| --- | ---: | --- |
| workspace-corrected | 702.178 | FAIL |
| rust-final | 229.964 | FAIL |
| rust-all-tests | 166.324 | PASS |
| android-preview-green | 148.322 | PASS |
| gradle-compilation | 113.913 | FAIL |
| upload-red | 106.652 | PASS |
| android-arm64 | 90.117 | FAIL |
| back-red | 88.151 | FAIL |
| upload-regression-red | 52.291 | FAIL |
| picker-owner-red-actual | 47.203 | FAIL |
| android-arm64-tools | 46.968 | FAIL |
| workspace | 40.426 | FAIL |
| gradle-lifetime-final | 37.062 | PASS |
| android-arm64-sdk | 36.335 | PASS |
| android-preview-final | 31.877 | PASS |
| gradle-green | 26.470 | PASS |
| clippy-linux | 25.767 | PASS |
| upload-green | 25.683 | PASS |
| android-bootstrap | 24.558 | PASS |
| clippy-android | 23.848 | PASS |
| gradle-final | 21.107 | PASS |
| android-arm64-final | 17.868 | PASS |
| upload-red-controlled | 17.802 | FAIL |
| android-arm64-head | 16.935 | PASS |
| android-rust-target | 3.401 | PASS |
| java-final-corrected | 2.529 | PASS |
| java-ownership-final | 2.210 | PASS |
| fmt-global | 2.176 | FAIL |
| java-memory-final | 1.919 | PASS |
| java-green | 1.326 | PASS |
| import-baseline-red | 0.988 | FAIL |
| picker-owner-red | 0.615 | PASS |
| import-lease-head | 0.568 | PASS |
| fmt-baseline | 0.566 | FAIL |
| android-arm64-configured | 0.566 | FAIL |
| snapshot-ack-exact | 0.316 | PASS |
| java-final | 0.218 | FAIL |
| fmt-final-new | 0.036 | PASS |
| fmt-new | 0.032 | PASS |
| snapshot-ack-control | 0.004 | PASS |

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"check\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--lib\", \"--target\", \"aarch64-linux-android\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/raw-evidence.zip::receipts/android-arm64-configured.json",
      "reason": "Process exited 101; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"check\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--lib\", \"--target\", \"aarch64-linux-android\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/raw-evidence.zip::receipts/android-arm64-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"check\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--lib\", \"--target\", \"aarch64-linux-android\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/android-arm64-head.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"check\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--lib\", \"--target\", \"aarch64-linux-android\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/raw-evidence.zip::receipts/android-arm64-sdk.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"check\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--lib\", \"--target\", \"aarch64-linux-android\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/raw-evidence.zip::receipts/android-arm64-tools.json",
      "reason": "Process exited 101; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"check\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--lib\", \"--target\", \"aarch64-linux-android\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/raw-evidence.zip::receipts/android-arm64.json",
      "reason": "Process exited 101; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"work/stage-f/bootstrap-android.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/raw-evidence.zip::receipts/android-bootstrap.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--manifest-path\", \"screenshare/android/preview/Cargo.toml\", \"--test\", \"back_navigation\", \"--test\", \"import_leases\", \"--test\", \"native_boundary\", \"--\", \"--test-threads=1\", \"--nocapture\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/android-preview-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--manifest-path\", \"screenshare/android/preview/Cargo.toml\", \"--tests\", \"--\", \"--test-threads=1\", \"--nocapture\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/raw-evidence.zip::receipts/android-preview-green.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"rustup\", \"target\", \"add\", \"aarch64-linux-android\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/raw-evidence.zip::receipts/android-rust-target.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--manifest-path\", \"screenshare/android/preview/Cargo.toml\", \"--test\", \"back_navigation\", \"--\", \"--nocapture\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/back-red.json",
      "reason": "Process exited 101; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"flock\", \"/workspace/orbitchat-cloud/cache/target/.flint-headless.lock\", \"cargo\", \"clippy\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--lib\", \"--target\", \"aarch64-linux-android\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/clippy-android.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"flock\", \"/workspace/orbitchat-cloud/cache/target/.flint-headless.lock\", \"cargo\", \"clippy\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--workspace\", \"--lib\", \"--bins\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/clippy-linux.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"work/stage-f/check-baseline-format.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/fmt-baseline.json",
      "reason": "Process exited 1; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"rustfmt\", \"--edition\", \"2021\", \"--config\", \"skip_children=true\", \"--check\", \"screenshare/android/src/import_lease.rs\", \"screenshare/android/src/mobile_back.rs\", \"screenshare/src/network/upload_completion_tests.rs\", \"screenshare/android/preview/tests/back_navigation.rs\", \"screenshare/android/preview/tests/import_leases.rs\", \"screenshare/android/preview/tests/native_boundary.rs\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/fmt-final-new.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"fmt\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--all\", \"--\", \"--check\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/fmt-global.json",
      "reason": "Process exited 1; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"rustfmt\", \"--edition\", \"2021\", \"--config\", \"skip_children=true\", \"--check\", \"screenshare/android/src/import_lease.rs\", \"screenshare/android/src/mobile_back.rs\", \"screenshare/src/network/upload_completion_tests.rs\", \"screenshare/android/preview/tests/back_navigation.rs\", \"screenshare/android/preview/tests/import_leases.rs\", \"screenshare/android/preview/tests/native_boundary.rs\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/raw-evidence.zip::receipts/fmt-new.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"work/stage-f/toolchains/gradle-8.11.1/bin/gradle\", \"-p\", \"screenshare/android/platform\", \"--no-daemon\", \"--console=plain\", \"--max-workers=2\", \":app:testReleaseUnitTest\", \":app:compileReleaseJavaWithJavac\", \":app:compileReleaseKotlin\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/raw-evidence.zip::receipts/gradle-compilation.json",
      "reason": "Process exited 1; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"work/stage-f/toolchains/gradle-8.11.1/bin/gradle\", \"-p\", \"screenshare/android/platform\", \"--no-daemon\", \"--console=plain\", \"--max-workers=2\", \":app:testReleaseUnitTest\", \":app:compileReleaseJavaWithJavac\", \":app:compileReleaseKotlin\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/raw-evidence.zip::receipts/gradle-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"work/stage-f/toolchains/gradle-8.11.1/bin/gradle\", \"-p\", \"screenshare/android/platform\", \"--no-daemon\", \"--console=plain\", \"--max-workers=2\", \":app:testReleaseUnitTest\", \":app:compileReleaseJavaWithJavac\", \":app:compileReleaseKotlin\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/raw-evidence.zip::receipts/gradle-green.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"work/stage-f/toolchains/gradle-8.11.1/bin/gradle\", \"-p\", \"screenshare/android/platform\", \"--no-daemon\", \"--console=plain\", \"--max-workers=2\", \":app:testReleaseUnitTest\", \":app:compileReleaseJavaWithJavac\", \":app:compileReleaseKotlin\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/gradle-lifetime-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"work/stage-f/legacy-import-red.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/import-baseline-red.json",
      "reason": "Process exited 1; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--manifest-path\", \"screenshare/android/preview/Cargo.toml\", \"--test\", \"import_leases\", \"--\", \"--test-threads=1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/import-lease-head.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"bash\", \"work/stage-f/test-java.sh\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/raw-evidence.zip::receipts/java-final-corrected.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"bash\", \"work/stage-f/test-java.sh\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/raw-evidence.zip::receipts/java-final.json",
      "reason": "Process exited 2; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"bash\", \"work/stage-f/test-java.sh\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/raw-evidence.zip::receipts/java-green.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"bash\", \"screenshare/android/scripts/test-import-ownership.sh\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/java-memory-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"bash\", \"screenshare/android/scripts/test-import-ownership.sh\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/raw-evidence.zip::receipts/java-ownership-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"chat::tests::session_reset_drops_undelivered_picker_sources\", \"--\", \"--exact\", \"--test-threads=1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/picker-owner-red-actual.json",
      "reason": "Process exited 101; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"chat::tests::session_reset_drops_undelivered_picker_sources\", \"--\", \"--exact\", \"--test-threads=1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/raw-evidence.zip::receipts/picker-owner-red.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--workspace\", \"--lib\", \"--bins\", \"--tests\", \"--no-fail-fast\", \"--\", \"--test-threads=1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/raw-evidence.zip::receipts/rust-all-tests.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--workspace\", \"--lib\", \"--bins\", \"--tests\", \"--no-fail-fast\", \"--\", \"--test-threads=1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/rust-final.json",
      "reason": "Process exited 101; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/workspace/orbitchat-cloud/cache/target/debug/deps/orbitchat_release-46e2c06bb221dcb2\", \"backend::stage_b_tests::stage_b_snapshot_ack_waits_for_newer_dirty_unread\", \"--exact\", \"--test-threads=1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/raw-evidence.zip::receipts/snapshot-ack-control.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/workspace/orbitchat-cloud/cache/target/debug/deps/screenshare-b576a9ddb276bd90\", \"backend::stage_b_tests::stage_b_snapshot_ack_waits_for_newer_dirty_unread\", \"--exact\", \"--test-threads=1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/snapshot-ack-exact.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--lib\", \"network::api\", \"--\", \"--test-threads=1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/raw-evidence.zip::receipts/upload-green.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--lib\", \"network::api::upload_completion_tests\", \"--\", \"--test-threads=1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/upload-red-controlled.json",
      "reason": "Process exited 101; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--bin\", \"screenshare\", \"network::api::upload_completion_tests\", \"--\", \"--test-threads=1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/raw-evidence.zip::receipts/upload-red.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--lib\", \"network::api::upload_completion_tests\", \"--\", \"--test-threads=1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/raw-evidence.zip::receipts/upload-regression-red.json",
      "reason": "Process exited 101; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--workspace\", \"--\", \"--test-threads=1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/raw-evidence.zip::receipts/workspace-corrected.json",
      "reason": "Process exited -2; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--workspace\", \"--\", \"--test-threads=1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-f/raw-evidence.zip::receipts/workspace.json",
      "reason": "Process exited 101; retained, including failures preceding fixes."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "Platform checks",
      "environment": "No supplied process receipt",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "No execution receipt for this platform in the selected evidence directory."
    }
  ],
  "limitations": [
    "Unmeasured time includes analysis, editing, transfers and unrecorded operations; it is not idle time.",
    "This report does not infer GUI/device acceptance or hosted CI success. Add task-specific limitations before publication."
  ]
}
```
