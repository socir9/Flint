# Recorded task timings

Window (explicit task boundaries): 3967.576s; measured command coverage: 3874.651s; outside measurements: 92.925s.

Unmeasured time includes analysis, editing, transfers and unrecorded operations; it is not idle time.

| Step | Seconds | Outcome |
| --- | ---: | --- |
| rust-workspace | 1861.427 | FAIL |
| android-preview | 1121.542 | PASS |
| clippy-linux | 623.643 | PASS |
| arm64-check | 558.498 | FAIL |
| jni-link | 428.868 | PASS |
| arm64-check-ndk | 418.971 | FAIL |
| gradle-jvm-final | 382.844 | PASS |
| gradle-jvm-jdk17 | 334.234 | FAIL |
| gradle-apk-final | 320.531 | PASS |
| ack-full-app | 267.584 | PASS |
| arm64-check-complete-tools | 254.643 | PASS |
| gradle-jvm | 176.398 | FAIL |
| gradle-jvm-transport-final | 142.218 | PASS |
| clippy-android | 135.283 | PASS |
| ack-300 | 118.805 | PASS |
| global-rustfmt | 31.812 | FAIL |
| scoped-rustfmt-host | 28.593 | PASS |
| apk-audit | 6.290 | PASS |
| isolated-sidebar-ui | 5.751 | PASS |
| synthetic-pcm-explicit | 3.768 | PASS |
| compiled-jni-final | 3.197 | PASS |
| compiled-jni-descriptors | 3.081 | PASS |
| scope-review | 2.204 | PASS |
| isolated-video-clock | 1.812 | FAIL |
| video-clock-ffmpeg7 | 1.430 | FAIL |
| reduced-load-video-clock | 0.771 | PASS |
| scope-regression-origin | 0.767 | PASS |
| frozen-sources | 0.524 | PASS |
| final-source | 0.316 | PASS |
| scoped-rustfmt | 0.173 | FAIL |

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-promotion/repeat-ack.py\", \"/workspace/work/stage-e-promotion/ack-app-tests\", \"100\", \"/workspace/work/stage-e-promotion/evidence/ack-repetitions.json\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/ack-300.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--features\", \"synthetic-media-tests\", \"--bin\", \"screenshare\", \"--\", \"--test-threads=1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/ack-full-app.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/android/preview/Cargo.toml\", \"--tests\", \"--\", \"--test-threads=1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/android-preview.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-promotion/verify-apk.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/apk-audit.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"check\", \"--locked\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--lib\", \"--target\", \"aarch64-linux-android\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/arm64-check-complete-tools.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"check\", \"--locked\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--lib\", \"--target\", \"aarch64-linux-android\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/arm64-check-ndk.json",
      "reason": "Process exited 101; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"check\", \"--locked\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--lib\", \"--target\", \"aarch64-linux-android\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/arm64-check.json",
      "reason": "Process exited 101; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"clippy\", \"--locked\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--lib\", \"--target\", \"aarch64-linux-android\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/clippy-android.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"clippy\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--workspace\", \"--features\", \"synthetic-media-tests\", \"--lib\", \"--bins\", \"--tests\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/clippy-linux.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-promotion/verify-jni.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/compiled-jni-descriptors.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-promotion/verify-jni.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/compiled-jni-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-promotion/verify-source.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/final-source.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-promotion/verify-source.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/frozen-sources.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"fmt\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--all\", \"--\", \"--check\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/global-rustfmt.json",
      "reason": "Process exited 1; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"env\", \"JAVA_HOME=/workspace/work/stage-e-promotion/tools/jdk17\", \"ANDROID_HOME=/workspace/work/stage-e-promotion/tools/android-sdk\", \"ANDROID_SDK_ROOT=/workspace/work/stage-e-promotion/tools/android-sdk\", \"GRADLE_USER_HOME=/workspace/work/stage-e-promotion/gradle-home\", \"/workspace/work/stage-e-promotion/tools/gradle-8.11.1/bin/gradle\", \"-Djavax.net.ssl.trustStore=/etc/ssl/certs/java/cacerts\", \"-Dhttps.proxyHost=proxy\", \"-Dhttps.proxyPort=8080\", \"-Dhttp.proxyHost=proxy\", \"-Dhttp.proxyPort=8080\", \"-p\", \"screenshare/android/platform\", \"--no-daemon\", \"--console=plain\", \"--max-workers=2\", \":app:testReleaseUnitTest\", \":app:assembleRelease\", \":app:assembleReleaseAndroidTest\", \":app:lintVitalRelease\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/gradle-apk-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"env\", \"JAVA_HOME=/workspace/work/stage-e-promotion/tools/jdk17\", \"ANDROID_HOME=/workspace/work/stage-e-promotion/tools/android-sdk\", \"ANDROID_SDK_ROOT=/workspace/work/stage-e-promotion/tools/android-sdk\", \"GRADLE_USER_HOME=/workspace/work/stage-e-promotion/gradle-home\", \"/workspace/work/stage-e-promotion/tools/gradle-8.11.1/bin/gradle\", \"-Djavax.net.ssl.trustStore=/etc/ssl/certs/java/cacerts\", \"-Dhttps.proxyHost=proxy\", \"-Dhttps.proxyPort=8080\", \"-Dhttp.proxyHost=proxy\", \"-Dhttp.proxyPort=8080\", \"-p\", \"screenshare/android/platform\", \"--no-daemon\", \"--console=plain\", \"--max-workers=2\", \":app:testReleaseUnitTest\", \":app:compileReleaseJavaWithJavac\", \":app:compileReleaseKotlin\", \":app:assembleReleaseAndroidTest\", \":app:lintVitalRelease\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/gradle-jvm-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"env\", \"JAVA_HOME=/workspace/work/stage-e-promotion/tools/jdk17\", \"ANDROID_HOME=/workspace/work/stage-e-promotion/tools/android-sdk\", \"ANDROID_SDK_ROOT=/workspace/work/stage-e-promotion/tools/android-sdk\", \"GRADLE_USER_HOME=/workspace/work/stage-e-promotion/gradle-home\", \"/workspace/work/stage-e-promotion/tools/gradle-8.11.1/bin/gradle\", \"-Djavax.net.ssl.trustStore=/etc/ssl/certs/java/cacerts\", \"-Dhttps.proxyHost=proxy\", \"-Dhttps.proxyPort=8080\", \"-Dhttp.proxyHost=proxy\", \"-Dhttp.proxyPort=8080\", \"-p\", \"screenshare/android/platform\", \"--no-daemon\", \"--console=plain\", \"--max-workers=2\", \":app:testReleaseUnitTest\", \":app:compileReleaseJavaWithJavac\", \":app:compileReleaseKotlin\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/gradle-jvm-jdk17.json",
      "reason": "Process exited 1; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"env\", \"JAVA_HOME=/workspace/work/stage-e-promotion/tools/jdk17\", \"ANDROID_HOME=/workspace/work/stage-e-promotion/tools/android-sdk\", \"ANDROID_SDK_ROOT=/workspace/work/stage-e-promotion/tools/android-sdk\", \"GRADLE_USER_HOME=/workspace/work/stage-e-promotion/gradle-home\", \"/workspace/work/stage-e-promotion/tools/gradle-8.11.1/bin/gradle\", \"-Djavax.net.ssl.trustStore=/etc/ssl/certs/java/cacerts\", \"-Dhttps.proxyHost=proxy\", \"-Dhttps.proxyPort=8080\", \"-Dhttp.proxyHost=proxy\", \"-Dhttp.proxyPort=8080\", \"-p\", \"screenshare/android/platform\", \"--no-daemon\", \"--console=plain\", \"--max-workers=2\", \":app:testReleaseUnitTest\", \":app:compileReleaseJavaWithJavac\", \":app:compileReleaseKotlin\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/gradle-jvm-transport-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"env\", \"ANDROID_HOME=/workspace/work/stage-e-promotion/tools/android-sdk\", \"ANDROID_SDK_ROOT=/workspace/work/stage-e-promotion/tools/android-sdk\", \"GRADLE_USER_HOME=/workspace/work/stage-e-promotion/gradle-home\", \"/workspace/work/stage-e-promotion/tools/gradle-8.11.1/bin/gradle\", \"-Dhttps.proxyHost=proxy\", \"-Dhttps.proxyPort=8080\", \"-Dhttp.proxyHost=proxy\", \"-Dhttp.proxyPort=8080\", \"-p\", \"screenshare/android/platform\", \"--no-daemon\", \"--console=plain\", \"--max-workers=2\", \":app:testReleaseUnitTest\", \":app:compileReleaseJavaWithJavac\", \":app:compileReleaseKotlin\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/gradle-jvm.json",
      "reason": "Process exited 1; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/workspace/work/stage-e-promotion/cde-gui-tests\", \"sidebar_input_settings_and_message_shapes_use_the_actual_ui\", \"--exact\", \"--test-threads=1\", \"--nocapture\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/isolated-sidebar-ui.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/workspace/work/stage-e-promotion/cde-emoji-tests\", \"chat::media::tests::repair_volume_adjustment_keeps_video_process_and_clock_running\", \"--exact\", \"--test-threads=1\", \"--nocapture\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/isolated-video-clock.json",
      "reason": "Process exited 101; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"rustc\", \"--locked\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--lib\", \"--target\", \"aarch64-linux-android\", \"--\", \"-C\", \"link-arg=-Wl,-z,max-page-size=16384\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/jni-link.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/workspace/work/stage-e-promotion/cde-emoji-tests\", \"chat::media::tests::repair_volume_adjustment_keeps_video_process_and_clock_running\", \"--exact\", \"--test-threads=1\", \"--nocapture\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/reduced-load-video-clock.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--workspace\", \"--features\", \"synthetic-media-tests\", \"--lib\", \"--bins\", \"--tests\", \"--no-fail-fast\", \"--\", \"--test-threads=1\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/rust-workspace.json",
      "reason": "Process exited 101; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-promotion/verify-scope.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/scope-regression-origin.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-promotion/verify-scope.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/scope-review.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-promotion/format-debt.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/scoped-rustfmt-host.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"/workspace/work/stage-e-promotion/format-debt.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/scoped-rustfmt.json",
      "reason": "Process exited 1; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/workspace/.orbitchat-integration/cargo-target/debug/deps/screenshare-54e21548dad3726b\", \"microphone::tests\", \"--ignored\", \"--test-threads=1\", \"--nocapture\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/synthetic-pcm-explicit.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/workspace/work/stage-e-promotion/cde-emoji-tests\", \"chat::media::tests::repair_volume_adjustment_keeps_video_process_and_clock_running\", \"--exact\", \"--test-threads=1\", \"--nocapture\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/stage-e-promotion/video-clock-ffmpeg7.json",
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
