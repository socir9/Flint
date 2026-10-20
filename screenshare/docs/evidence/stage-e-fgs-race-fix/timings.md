# Recorded task timings

Window (explicit task boundaries): 47728.692s; measured command coverage: 2279.730s; outside measurements: 45448.961s.

Unmeasured time includes analysis, editing, transfers and unrecorded operations; it is not idle time.

| Step | Seconds | Outcome |
| --- | ---: | --- |
| rust-workspace | 804.694 | FAIL |
| rust-workspace-account-fixed | 437.418 | PASS |
| preview-pages | 431.922 | PASS |
| android-slint-preview | 344.375 | PASS |
| final-gradle-jvm-instrumentation-lint | 274.605 | PASS |
| clippy-linux | 178.251 | PASS |
| red-original-probe | 128.475 | PASS |
| green-jvm-focused-v2 | 89.626 | PASS |
| final-gradle-media-order | 81.370 | PASS |
| jni-arm64-link | 62.526 | FAIL |
| gradle-assemble-current-jni | 61.877 | PASS |
| jni-arm64-link-v2 | 61.676 | PASS |
| android-arm64-check | 50.212 | FAIL |
| android-arm64-check-v2 | 47.814 | PASS |
| final-gradle-strengthened-tests | 45.624 | FAIL |
| final-gradle-strengthened-tests-v2 | 45.183 | PASS |
| setup-tools | 44.171 | PASS |
| green-jvm-focused | 23.149 | FAIL |
| clippy-android-v2 | 18.219 | PASS |
| container-curl-setup | 15.972 | PASS |
| scoped-rustfmt | 6.800 | PASS |
| container-account-setup | 4.526 | PASS |
| install-arm64 | 3.076 | PASS |
| synthetic-pcm-explicit | 1.975 | PASS |
| current-apk-audit-final | 1.317 | PASS |
| compiled-jni-descriptors | 1.104 | PASS |
| clippy-android | 1.071 | FAIL |
| current-apk-audit | 0.916 | PASS |
| compiled-jni-final | 0.468 | PASS |
| source-diff-check | 0.127 | PASS |
| updater-account-probe-v2 | 0.120 | PASS |
| android-devices | 0.095 | PASS |
| source-diff-check-final | 0.032 | PASS |
| android-devices-final | 0.019 | PASS |
| updater-account-probe | 0.000 | FAIL |

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"check\", \"--locked\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--target\", \"aarch64-linux-android\", \"--timings\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "/workspace/work/stage-e-p2/evidence/android-arm64-check-v2.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"check\", \"--locked\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--target\", \"aarch64-linux-android\", \"--timings\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "/workspace/work/stage-e-p2/evidence/android-arm64-check.json",
      "reason": "Process exited 101; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/workspace/work/stage-e-p2/tools/android-sdk/platform-tools/adb\", \"devices\", \"-l\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "/workspace/work/stage-e-p2/evidence/android-devices-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/workspace/work/stage-e-p2/tools/android-sdk/platform-tools/adb\", \"devices\", \"-l\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "/workspace/work/stage-e-p2/evidence/android-devices.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/android/preview/Cargo.toml\", \"--tests\", \"--\", \"--test-threads=1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "/workspace/work/stage-e-p2/evidence/android-slint-preview.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"flock\", \"--exclusive\", \"/workspace/orbitchat-cloud/cache/target/.flint-headless.lock\", \"cargo\", \"clippy\", \"--locked\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--lib\", \"--target\", \"aarch64-linux-android\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "/workspace/work/stage-e-p2/evidence/clippy-android-v2.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"flock\", \"--exclusive\", \"/workspace/orbitchat-cloud/cache/target/.flint-headless.lock\", \"cargo\", \"clippy\", \"--locked\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--lib\", \"--target\", \"aarch64-linux-android\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "/workspace/work/stage-e-p2/evidence/clippy-android.json",
      "reason": "Process exited 101; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"flock\", \"--exclusive\", \"/workspace/orbitchat-cloud/cache/target/.flint-headless.lock\", \"cargo\", \"clippy\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--workspace\", \"--features\", \"synthetic-media-tests\", \"--lib\", \"--bins\", \"--tests\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "/workspace/work/stage-e-p2/evidence/clippy-linux.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-p2/check-jni-descriptors.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "/workspace/work/stage-e-p2/evidence/compiled-jni-descriptors.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/opt/codex/runtimes/codex-primary-runtime/dependencies/python/bin/python3\", \"/workspace/work/stage-e-p2/check-jni-descriptors.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "/workspace/work/stage-e-p2/evidence/compiled-jni-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"docker\", \"--host=unix:///var/run/docker.sock\", \"build\", \"--network=none\", \"--pull=false\", \"-t\", \"orbitchat-stage-e-p2:local\", \"/workspace/work/stage-e-p2/runtime\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "/workspace/work/stage-e-p2/evidence/container-account-setup.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"docker\", \"--host=unix:///var/run/docker.sock\", \"build\", \"--secret\", \"id=proxy_ca,src=/usr/local/share/ca-certificates/environment-proxy-ca.crt\", \"--pull=false\", \"-t\", \"orbitchat-stage-e-p2:local\", \"/workspace/work/stage-e-p2/runtime\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "/workspace/work/stage-e-p2/evidence/container-curl-setup.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-p2/check-apk.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "/workspace/work/stage-e-p2/evidence/current-apk-audit-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/opt/codex/runtimes/codex-primary-runtime/dependencies/python/bin/python3\", \"/workspace/work/stage-e-p2/check-apk.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "/workspace/work/stage-e-p2/evidence/current-apk-audit.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-p2/gradle-run.py\", \":app:testReleaseUnitTest\", \":app:assembleReleaseAndroidTest\", \":app:lintVitalRelease\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "/workspace/work/stage-e-p2/evidence/final-gradle-jvm-instrumentation-lint.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-p2/gradle-run.py\", \":app:testReleaseUnitTest\", \":app:assembleReleaseAndroidTest\", \":app:lintVitalRelease\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "/workspace/work/stage-e-p2/evidence/final-gradle-media-order.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-p2/gradle-run.py\", \":app:testReleaseUnitTest\", \":app:assembleReleaseAndroidTest\", \":app:lintVitalRelease\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "/workspace/work/stage-e-p2/evidence/final-gradle-strengthened-tests-v2.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-p2/gradle-run.py\", \":app:testReleaseUnitTest\", \":app:assembleReleaseAndroidTest\", \":app:lintVitalRelease\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "/workspace/work/stage-e-p2/evidence/final-gradle-strengthened-tests.json",
      "reason": "Process exited 1; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/opt/codex/runtimes/codex-primary-runtime/dependencies/python/bin/python3\", \"/workspace/work/stage-e-p2/gradle-run.py\", \":app:assembleRelease\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "/workspace/work/stage-e-p2/evidence/gradle-assemble-current-jni.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-p2/gradle-run.py\", \":app:testReleaseUnitTest\", \"--tests\", \"dev.flint.CallSessionTest\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "/workspace/work/stage-e-p2/evidence/green-jvm-focused-v2.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-p2/gradle-run.py\", \":app:testReleaseUnitTest\", \"--tests\", \"dev.flint.CallSessionTest\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "/workspace/work/stage-e-p2/evidence/green-jvm-focused.json",
      "reason": "Process exited 1; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"rustup\", \"target\", \"add\", \"aarch64-linux-android\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "/workspace/work/stage-e-p2/evidence/install-arm64.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"rustc\", \"--locked\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--lib\", \"--target\", \"aarch64-linux-android\", \"--timings\", \"--\", \"-C\", \"link-arg=-Wl,-z,max-page-size=16384\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "/workspace/work/stage-e-p2/evidence/jni-arm64-link-v2.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"rustc\", \"--locked\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--lib\", \"--target\", \"aarch64-linux-android\", \"--timings\", \"--\", \"-C\", \"link-arg=-Wl,-z,max-page-size=16384\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "/workspace/work/stage-e-p2/evidence/jni-arm64-link.json",
      "reason": "Process exited 101; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"flock\", \"--exclusive\", \"/workspace/orbitchat-cloud/cache/target/.flint-headless.lock\", \"cargo\", \"run\", \"--locked\", \"--manifest-path\", \"screenshare/android/preview/Cargo.toml\", \"--bin\", \"flint-mobile-layout-check\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "/workspace/work/stage-e-p2/evidence/preview-pages.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-p2/gradle-run.py\", \"-I\", \"/workspace/work/stage-e-p2/probes.gradle\", \":app:testReleaseUnitTest\", \"--tests\", \"dev.flint.CallSessionReviewProbe.acceptedOldAckCanBindServiceAfterCallReplacement\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "/workspace/work/stage-e-p2/evidence/red-original-probe.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--workspace\", \"--features\", \"synthetic-media-tests\", \"--lib\", \"--bins\", \"--tests\", \"--no-fail-fast\", \"--timings\", \"--\", \"--test-threads=1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "/workspace/work/stage-e-p2/evidence/rust-workspace-account-fixed.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--workspace\", \"--features\", \"synthetic-media-tests\", \"--lib\", \"--bins\", \"--tests\", \"--no-fail-fast\", \"--\", \"--test-threads=1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "/workspace/work/stage-e-p2/evidence/rust-workspace.json",
      "reason": "Process exited 101; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-p2/check-format.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "/workspace/work/stage-e-p2/evidence/scoped-rustfmt.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-p2/setup.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "/workspace/work/stage-e-p2/evidence/setup-tools.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"git\", \"diff\", \"--check\", \"30941683d3c74e82e240b1f23ed0c6c35d552f39...HEAD\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "/workspace/work/stage-e-p2/evidence/source-diff-check-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"git\", \"diff\", \"--check\", \"30941683d3c74e82e240b1f23ed0c6c35d552f39...HEAD\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "/workspace/work/stage-e-p2/evidence/source-diff-check.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"--lib\", \"microphone::tests\", \"--timings\", \"--\", \"--ignored\", \"--test-threads=1\", \"--nocapture\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "/workspace/work/stage-e-p2/evidence/synthetic-pcm-explicit.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/workspace/orbitchat-cloud/cache/target/debug/deps/orbitchat_update-40e24e23e8366c58\", \"--exact\", \"process::tests::authenticated_account_group_rejects_caller_supplied_privileges\", \"--test-threads=1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "/workspace/work/stage-e-p2/evidence/updater-account-probe-v2.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/workspace/orbitchat-cloud/cache/target/debug/deps/orbitchat_update-21cdf6961ac06a4d\", \"--exact\", \"process::tests::authenticated_account_group_rejects_caller_supplied_privileges\", \"--test-threads=1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "/workspace/work/stage-e-p2/evidence/updater-account-probe.json",
      "reason": "[Errno 2] No such file or directory: '/workspace/orbitchat-cloud/cache/target/debug/deps/orbitchat_update-21cdf6961ac06a4d'"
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
