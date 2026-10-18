# Recorded task timings

Window (explicit task boundaries): 1794.767s; measured command coverage: 1513.045s; outside measurements: 281.722s.

Unmeasured time includes analysis, editing, transfers and unrecorded operations; it is not idle time.

| Step | Seconds | Outcome |
| --- | ---: | --- |
| d-rust-workspace | 604.632 | PASS |
| d-android-preview | 317.677 | PASS |
| d-clippy-linux | 199.839 | PASS |
| d-ack-main | 118.128 | PASS |
| d-combined-generation | 106.441 | PASS |
| d-gradle-junit | 58.356 | PASS |
| d-jni-link | 44.267 | PASS |
| d-gradle-apk | 40.690 | PASS |
| d-ack-300 | 32.081 | PASS |
| d-clippy-android | 22.683 | PASS |
| d-arm64-check | 20.739 | PASS |
| d-format-global | 2.626 | FAIL |
| d-format-global-final | 2.334 | FAIL |
| d-format-debt-corrected | 1.069 | PASS |
| d-format-debt | 0.973 | FAIL |
| d-apk-verification-corrected | 0.920 | PASS |
| d-scope | 0.442 | FAIL |
| d-jni-all-descriptors | 0.366 | PASS |
| d-jni-descriptors | 0.270 | PASS |
| d-apk-verification | 0.164 | FAIL |
| d-scope-corrected | 0.115 | PASS |
| d-source-final | 0.114 | PASS |

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/OrbitChat/work/promote-d/repeat-ack.py\", \"/workspace/orbitchat-cloud/cache/target/debug/deps/screenshare-8f3e90a1742fefab\", \"100\", \"/workspace/OrbitChat/work/promote-d/evidence/ack-repetitions.json\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "/workspace/OrbitChat/work/promote-d/evidence/d-ack-300.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"--bin\", \"screenshare\", \"--\", \"--test-threads=1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "/workspace/OrbitChat/work/promote-d/evidence/d-ack-main.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/android/preview/Cargo.toml\", \"--tests\", \"--\", \"--test-threads=1\", \"--nocapture\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "/workspace/OrbitChat/work/promote-d/evidence/d-android-preview.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/OrbitChat/work/promote-d/verify-apk.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "/workspace/OrbitChat/work/promote-d/evidence/d-apk-verification-corrected.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/OrbitChat/work/promote-d/verify-apk.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "/workspace/OrbitChat/work/promote-d/evidence/d-apk-verification.json",
      "reason": "Process exited 1; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"check\", \"--locked\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--lib\", \"--target\", \"aarch64-linux-android\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "/workspace/OrbitChat/work/promote-d/evidence/d-arm64-check.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"flock\", \"/workspace/orbitchat-cloud/cache/target/.flint-headless.lock\", \"cargo\", \"clippy\", \"--locked\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--lib\", \"--target\", \"aarch64-linux-android\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "/workspace/OrbitChat/work/promote-d/evidence/d-clippy-android.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"flock\", \"/workspace/orbitchat-cloud/cache/target/.flint-headless.lock\", \"cargo\", \"clippy\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--workspace\", \"--features\", \"synthetic-media-tests\", \"--lib\", \"--bins\", \"--tests\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "/workspace/OrbitChat/work/promote-d/evidence/d-clippy-linux.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"--test\", \"android_microphone_state\", \"--\", \"--test-threads=1\", \"--nocapture\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "/workspace/OrbitChat/work/promote-d/evidence/d-combined-generation.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/OrbitChat/work/promote-d/format-debt.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "/workspace/OrbitChat/work/promote-d/evidence/d-format-debt-corrected.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/OrbitChat/work/promote-d/format-debt.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "/workspace/OrbitChat/work/promote-d/evidence/d-format-debt.json",
      "reason": "Process exited 1; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"fmt\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--all\", \"--\", \"--check\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "/workspace/OrbitChat/work/promote-d/evidence/d-format-global-final.json",
      "reason": "Process exited 1; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"fmt\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--all\", \"--\", \"--check\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "/workspace/OrbitChat/work/promote-d/evidence/d-format-global.json",
      "reason": "Process exited 1; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/workspace/OrbitChat/work/stage-f/toolchains/gradle-8.11.1/bin/gradle\", \"-p\", \"screenshare/android/platform\", \":app:assembleRelease\", \":app:assembleReleaseAndroidTest\", \"--no-daemon\", \"--max-workers=2\", \"--console=plain\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "/workspace/OrbitChat/work/promote-d/evidence/d-gradle-apk.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/workspace/OrbitChat/work/stage-f/toolchains/gradle-8.11.1/bin/gradle\", \"-p\", \"screenshare/android/platform\", \":app:testReleaseUnitTest\", \":app:compileReleaseJavaWithJavac\", \"--no-daemon\", \"--max-workers=2\", \"--console=plain\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "/workspace/OrbitChat/work/promote-d/evidence/d-gradle-junit.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/OrbitChat/work/promote-d/verify-jni.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "/workspace/OrbitChat/work/promote-d/evidence/d-jni-all-descriptors.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/OrbitChat/work/promote-d/verify-jni.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "/workspace/OrbitChat/work/promote-d/evidence/d-jni-descriptors.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"rustc\", \"--locked\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--lib\", \"--target\", \"aarch64-linux-android\", \"--\", \"-C\", \"link-arg=-Wl,-z,max-page-size=16384\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "/workspace/OrbitChat/work/promote-d/evidence/d-jni-link.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--workspace\", \"--features\", \"synthetic-media-tests\", \"--lib\", \"--bins\", \"--tests\", \"--no-fail-fast\", \"--\", \"--test-threads=1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "/workspace/OrbitChat/work/promote-d/evidence/d-rust-workspace.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/OrbitChat/work/promote-d/verify-scope.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "/workspace/OrbitChat/work/promote-d/evidence/d-scope-corrected.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/OrbitChat/work/promote-d/verify-scope.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "/workspace/OrbitChat/work/promote-d/evidence/d-scope.json",
      "reason": "Process exited 1; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/OrbitChat/work/promote-d/verify-source.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "/workspace/OrbitChat/work/promote-d/evidence/d-source-final.json"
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
