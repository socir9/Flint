# Recorded task timings

Window (explicit task boundaries): 1593.415s; measured command coverage: 1096.170s; outside measurements: 497.245s.

Unmeasured time includes analysis, editing, transfers and unrecorded operations; it is not idle time.

| Step | Seconds | Outcome |
| --- | ---: | --- |
| rust-capture-red-online | 232.234 | FAIL |
| rust-shared-ui | 138.946 | FAIL |
| android-rust-check | 130.149 | FAIL |
| clippy-desktop | 116.414 | PASS |
| rust-verified | 90.839 | PASS |
| kotlin-races-and-gradle | 72.805 | PASS |
| kotlin-isolation-red-trust | 62.280 | FAIL |
| kotlin-isolation-red | 62.251 | FAIL |
| rust-boundary-and-ui | 54.019 | PASS |
| kotlin-pcm-lifecycle | 49.572 | FAIL |
| kotlin-pcm-lifecycle-fixed | 44.941 | PASS |
| clippy-android | 44.507 | PASS |
| kotlin-verified | 43.881 | PASS |
| android-rust-check-jdk | 38.127 | PASS |
| kotlin-bounded-controls | 36.385 | PASS |
| kotlin-controller-cancellation | 34.388 | FAIL |
| kotlin-complete | 33.710 | PASS |
| kotlin-final | 31.623 | PASS |
| clippy-android-final | 31.071 | PASS |
| kotlin-isolation-green | 28.598 | PASS |
| android-rust-check-curl | 22.179 | FAIL |
| clippy-desktop-final | 19.944 | PASS |
| kotlin-gain-red | 19.149 | FAIL |
| kotlin-isolation-red-run | 16.176 | FAIL |
| rust-capture-red-run | 11.292 | FAIL |
| kotlin-isolation-red-jdk17 | 11.291 | FAIL |
| rust-capture-green | 10.028 | PASS |
| rust-container-curl-root | 5.020 | FAIL |
| format-shared-rust | 3.809 | PASS |
| rust-boundary-final | 2.626 | PASS |
| kotlin-isolation-red-sdk35 | 2.586 | FAIL |
| android-rust-check-ndk | 1.093 | FAIL |
| rustfmt-shared-full | 0.415 | FAIL |
| rust-container-curl | 0.175 | FAIL |
| rustfmt-focused | 0.166 | PASS |
| rust-capture-red | 0.001 | FAIL |

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"docker\", \"exec\", \"-e\", \"PATH=/workspace/OrbitChat/work/stage-d/curl-runtime/bin:/usr/local/cargo/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin\", \"-e\", \"CURL_CA_BUNDLE=/run/proxy-ca.crt\", \"-e\", \"CARGO_TARGET_DIR=/workspace/OrbitChat/work/stage-d/android-target\", \"-e\", \"ANDROID_HOME=/workspace/OrbitChat/work/stage-d/sdk\", \"-e\", \"ANDROID_NDK=/workspace/OrbitChat/work/stage-d/sdk/ndk/27.2.12479018\", \"-e\", \"ANDROID_NDK_HOME=/workspace/OrbitChat/work/stage-d/sdk/ndk/27.2.12479018\", \"-e\", \"CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=/workspace/OrbitChat/work/stage-d/sdk/ndk/27.2.12479018/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android28-clang\", \"-e\", \"CC_aarch64_linux_android=/workspace/OrbitChat/work/stage-d/sdk/ndk/27.2.12479018/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android28-clang\", \"-e\", \"AR_aarch64_linux_android=/workspace/OrbitChat/work/stage-d/sdk/ndk/27.2.12479018/toolchains/llvm/prebuilt/linux-x86_64/bin/llvm-ar\", \"orbitchat-stage-d-rust\", \"cargo\", \"check\", \"--locked\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--target\", \"aarch64-linux-android\", \"--timings\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-d-evidence/android-rust-check-curl.json",
      "reason": "Process exited 101; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"docker\", \"exec\", \"-e\", \"JAVA_HOME=/workspace/OrbitChat/work/stage-d/jdk17\", \"-e\", \"PATH=/workspace/OrbitChat/work/stage-d/curl-runtime/bin:/usr/local/cargo/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin\", \"-e\", \"CURL_CA_BUNDLE=/run/proxy-ca.crt\", \"-e\", \"CARGO_TARGET_DIR=/workspace/OrbitChat/work/stage-d/android-target\", \"-e\", \"ANDROID_HOME=/workspace/OrbitChat/work/stage-d/sdk\", \"-e\", \"ANDROID_NDK=/workspace/OrbitChat/work/stage-d/sdk/ndk/27.2.12479018\", \"-e\", \"ANDROID_NDK_HOME=/workspace/OrbitChat/work/stage-d/sdk/ndk/27.2.12479018\", \"-e\", \"CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=/workspace/OrbitChat/work/stage-d/sdk/ndk/27.2.12479018/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android28-clang\", \"-e\", \"CC_aarch64_linux_android=/workspace/OrbitChat/work/stage-d/sdk/ndk/27.2.12479018/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android28-clang\", \"-e\", \"AR_aarch64_linux_android=/workspace/OrbitChat/work/stage-d/sdk/ndk/27.2.12479018/toolchains/llvm/prebuilt/linux-x86_64/bin/llvm-ar\", \"orbitchat-stage-d-rust\", \"cargo\", \"check\", \"--locked\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--target\", \"aarch64-linux-android\", \"--timings\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-d-evidence/android-rust-check-jdk.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"docker\", \"exec\", \"-e\", \"CARGO_TARGET_DIR=/workspace/OrbitChat/work/stage-d/android-target\", \"-e\", \"ANDROID_HOME=/workspace/OrbitChat/work/stage-d/sdk\", \"-e\", \"ANDROID_NDK=/workspace/OrbitChat/work/stage-d/sdk/ndk/27.2.12479018\", \"-e\", \"ANDROID_NDK_HOME=/workspace/OrbitChat/work/stage-d/sdk/ndk/27.2.12479018\", \"-e\", \"CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=/workspace/OrbitChat/work/stage-d/sdk/ndk/27.2.12479018/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android28-clang\", \"-e\", \"CC_aarch64_linux_android=/workspace/OrbitChat/work/stage-d/sdk/ndk/27.2.12479018/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android28-clang\", \"-e\", \"AR_aarch64_linux_android=/workspace/OrbitChat/work/stage-d/sdk/ndk/27.2.12479018/toolchains/llvm/prebuilt/linux-x86_64/bin/llvm-ar\", \"orbitchat-stage-d-rust\", \"cargo\", \"check\", \"--locked\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--target\", \"aarch64-linux-android\", \"--timings\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-d-evidence/android-rust-check-ndk.json",
      "reason": "Process exited 101; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"docker\", \"exec\", \"-e\", \"CARGO_TARGET_DIR=/workspace/OrbitChat/work/stage-d/android-target\", \"-e\", \"ANDROID_HOME=/workspace/OrbitChat/work/stage-d/sdk\", \"-e\", \"ANDROID_NDK_HOME=/workspace/OrbitChat/work/stage-d/sdk/ndk/27.2.12479018\", \"-e\", \"CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=/workspace/OrbitChat/work/stage-d/sdk/ndk/27.2.12479018/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android28-clang\", \"-e\", \"CC_aarch64_linux_android=/workspace/OrbitChat/work/stage-d/sdk/ndk/27.2.12479018/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android28-clang\", \"-e\", \"AR_aarch64_linux_android=/workspace/OrbitChat/work/stage-d/sdk/ndk/27.2.12479018/toolchains/llvm/prebuilt/linux-x86_64/bin/llvm-ar\", \"orbitchat-stage-d-rust\", \"cargo\", \"check\", \"--locked\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--target\", \"aarch64-linux-android\", \"--timings\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-d-evidence/android-rust-check.json",
      "reason": "Process exited 101; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"bash\", \"work/stage-d/android-cargo.sh\", \"cargo\", \"clippy\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--target\", \"aarch64-linux-android\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-d-evidence/clippy-android-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"bash\", \"work/stage-d/android-cargo.sh\", \"cargo\", \"clippy\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/android/Cargo.toml\", \"--target\", \"aarch64-linux-android\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-d-evidence/clippy-android.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"docker\", \"exec\", \"orbitchat-stage-d-rust\", \"cargo\", \"clippy\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--lib\", \"--bins\", \"--test\", \"android_microphone_state\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-d-evidence/clippy-desktop-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"docker\", \"exec\", \"orbitchat-stage-d-rust\", \"cargo\", \"clippy\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--lib\", \"--bins\", \"--test\", \"android_microphone_state\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-d-evidence/clippy-desktop.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python3\", \"work/stage-d/format_changed.py\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-d-evidence/format-shared-rust.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"work/stage-d/gradle-8.11.1/bin/gradle\", \"-I\", \"/workspace/OrbitChat/work/stage-d/buildtools.gradle\", \"-Djavax.net.ssl.trustStore=/etc/ssl/certs/java/cacerts\", \"-Dhttps.proxyHost=proxy\", \"-Dhttps.proxyPort=8080\", \"-Dhttp.proxyHost=proxy\", \"-Dhttp.proxyPort=8080\", \"-p\", \"screenshare/android/platform\", \"--no-daemon\", \"--max-workers=2\", \":app:testReleaseUnitTest\", \":app:compileReleaseAndroidTestJavaWithJavac\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-d-evidence/kotlin-bounded-controls.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"work/stage-d/gradle-8.11.1/bin/gradle\", \"-I\", \"/workspace/OrbitChat/work/stage-d/buildtools.gradle\", \"-Djavax.net.ssl.trustStore=/etc/ssl/certs/java/cacerts\", \"-Dhttps.proxyHost=proxy\", \"-Dhttps.proxyPort=8080\", \"-Dhttp.proxyHost=proxy\", \"-Dhttp.proxyPort=8080\", \"-p\", \"screenshare/android/platform\", \"--no-daemon\", \"--max-workers=2\", \":app:testReleaseUnitTest\", \":app:compileReleaseAndroidTestJavaWithJavac\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-d-evidence/kotlin-complete.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"work/stage-d/gradle-8.11.1/bin/gradle\", \"-I\", \"/workspace/OrbitChat/work/stage-d/buildtools.gradle\", \"-Djavax.net.ssl.trustStore=/etc/ssl/certs/java/cacerts\", \"-Dhttps.proxyHost=proxy\", \"-Dhttps.proxyPort=8080\", \"-Dhttp.proxyHost=proxy\", \"-Dhttp.proxyPort=8080\", \"-p\", \"screenshare/android/platform\", \"--no-daemon\", \"--max-workers=2\", \":app:testReleaseUnitTest\", \":app:compileReleaseAndroidTestJavaWithJavac\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-d-evidence/kotlin-controller-cancellation.json",
      "reason": "Process exited 1; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"work/stage-d/gradle-8.11.1/bin/gradle\", \"-I\", \"/workspace/OrbitChat/work/stage-d/buildtools.gradle\", \"-Djavax.net.ssl.trustStore=/etc/ssl/certs/java/cacerts\", \"-Dhttps.proxyHost=proxy\", \"-Dhttps.proxyPort=8080\", \"-Dhttp.proxyHost=proxy\", \"-Dhttp.proxyPort=8080\", \"-p\", \"screenshare/android/platform\", \"--no-daemon\", \"--max-workers=2\", \":app:testReleaseUnitTest\", \":app:compileReleaseAndroidTestJavaWithJavac\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-d-evidence/kotlin-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"work/stage-d/gradle-8.11.1/bin/gradle\", \"-I\", \"/workspace/OrbitChat/work/stage-d/buildtools.gradle\", \"-Djavax.net.ssl.trustStore=/etc/ssl/certs/java/cacerts\", \"-Dhttps.proxyHost=proxy\", \"-Dhttps.proxyPort=8080\", \"-Dhttp.proxyHost=proxy\", \"-Dhttp.proxyPort=8080\", \"-p\", \"screenshare/android/platform\", \"--no-daemon\", \"--max-workers=2\", \":app:testReleaseUnitTest\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-d-evidence/kotlin-gain-red.json",
      "reason": "Process exited 1; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"work/stage-d/gradle-8.11.1/bin/gradle\", \"-I\", \"/workspace/OrbitChat/work/stage-d/buildtools.gradle\", \"-Djavax.net.ssl.trustStore=/etc/ssl/certs/java/cacerts\", \"-Dhttps.proxyHost=proxy\", \"-Dhttps.proxyPort=8080\", \"-Dhttp.proxyHost=proxy\", \"-Dhttp.proxyPort=8080\", \"-p\", \"screenshare/android/platform\", \"--no-daemon\", \"--max-workers=2\", \":app:testReleaseUnitTest\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-d-evidence/kotlin-isolation-green.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"work/stage-d/gradle-8.11.1/bin/gradle\", \"-I\", \"/workspace/OrbitChat/work/stage-d/buildtools.gradle\", \"-Dhttps.proxyHost=proxy\", \"-Dhttps.proxyPort=8080\", \"-Dhttp.proxyHost=proxy\", \"-Dhttp.proxyPort=8080\", \"-p\", \"screenshare/android/platform\", \"--no-daemon\", \"--max-workers=2\", \":app:testReleaseUnitTest\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-d-evidence/kotlin-isolation-red-jdk17.json",
      "reason": "Process exited 1; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"work/stage-d/gradle-8.11.1/bin/gradle\", \"-I\", \"/workspace/OrbitChat/work/stage-d/buildtools.gradle\", \"-Dhttps.proxyHost=proxy\", \"-Dhttps.proxyPort=8080\", \"-Dhttp.proxyHost=proxy\", \"-Dhttp.proxyPort=8080\", \"-p\", \"screenshare/android/platform\", \"--no-daemon\", \"--max-workers=2\", \":app:testReleaseUnitTest\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-d-evidence/kotlin-isolation-red-run.json",
      "reason": "Process exited 1; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"work/stage-d/gradle-8.11.1/bin/gradle\", \"-I\", \"work/stage-d/buildtools.gradle\", \"-Dhttps.proxyHost=proxy\", \"-Dhttps.proxyPort=8080\", \"-Dhttp.proxyHost=proxy\", \"-Dhttp.proxyPort=8080\", \"-p\", \"screenshare/android/platform\", \"--no-daemon\", \"--max-workers=2\", \":app:testReleaseUnitTest\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-d-evidence/kotlin-isolation-red-sdk35.json",
      "reason": "Process exited 1; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"work/stage-d/gradle-8.11.1/bin/gradle\", \"-I\", \"/workspace/OrbitChat/work/stage-d/buildtools.gradle\", \"-Djavax.net.ssl.trustStore=/etc/ssl/certs/java/cacerts\", \"-Dhttps.proxyHost=proxy\", \"-Dhttps.proxyPort=8080\", \"-Dhttp.proxyHost=proxy\", \"-Dhttp.proxyPort=8080\", \"-p\", \"screenshare/android/platform\", \"--no-daemon\", \"--max-workers=2\", \":app:testReleaseUnitTest\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-d-evidence/kotlin-isolation-red-trust.json",
      "reason": "Process exited 1; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"work/stage-d/gradle-8.11.1/bin/gradle\", \"-Dhttps.proxyHost=proxy\", \"-Dhttps.proxyPort=8080\", \"-Dhttp.proxyHost=proxy\", \"-Dhttp.proxyPort=8080\", \"-p\", \"screenshare/android/platform\", \"--no-daemon\", \"--max-workers=2\", \":app:testReleaseUnitTest\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-d-evidence/kotlin-isolation-red.json",
      "reason": "Process exited 1; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"work/stage-d/gradle-8.11.1/bin/gradle\", \"-I\", \"/workspace/OrbitChat/work/stage-d/buildtools.gradle\", \"-Djavax.net.ssl.trustStore=/etc/ssl/certs/java/cacerts\", \"-Dhttps.proxyHost=proxy\", \"-Dhttps.proxyPort=8080\", \"-Dhttp.proxyHost=proxy\", \"-Dhttp.proxyPort=8080\", \"-p\", \"screenshare/android/platform\", \"--no-daemon\", \"--max-workers=2\", \":app:testReleaseUnitTest\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-d-evidence/kotlin-pcm-lifecycle-fixed.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"work/stage-d/gradle-8.11.1/bin/gradle\", \"-I\", \"/workspace/OrbitChat/work/stage-d/buildtools.gradle\", \"-Djavax.net.ssl.trustStore=/etc/ssl/certs/java/cacerts\", \"-Dhttps.proxyHost=proxy\", \"-Dhttps.proxyPort=8080\", \"-Dhttp.proxyHost=proxy\", \"-Dhttp.proxyPort=8080\", \"-p\", \"screenshare/android/platform\", \"--no-daemon\", \"--max-workers=2\", \":app:testReleaseUnitTest\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-d-evidence/kotlin-pcm-lifecycle.json",
      "reason": "Process exited 1; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"work/stage-d/gradle-8.11.1/bin/gradle\", \"-I\", \"/workspace/OrbitChat/work/stage-d/buildtools.gradle\", \"-Djavax.net.ssl.trustStore=/etc/ssl/certs/java/cacerts\", \"-Dhttps.proxyHost=proxy\", \"-Dhttps.proxyPort=8080\", \"-Dhttp.proxyHost=proxy\", \"-Dhttp.proxyPort=8080\", \"-p\", \"screenshare/android/platform\", \"--no-daemon\", \"--max-workers=2\", \":app:testReleaseUnitTest\", \":app:compileReleaseAndroidTestJavaWithJavac\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-d-evidence/kotlin-races-and-gradle.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"work/stage-d/gradle-8.11.1/bin/gradle\", \"-I\", \"/workspace/OrbitChat/work/stage-d/buildtools.gradle\", \"-Djavax.net.ssl.trustStore=/etc/ssl/certs/java/cacerts\", \"-Dhttps.proxyHost=proxy\", \"-Dhttps.proxyPort=8080\", \"-Dhttp.proxyHost=proxy\", \"-Dhttp.proxyPort=8080\", \"-p\", \"screenshare/android/platform\", \"--no-daemon\", \"--max-workers=2\", \":app:testReleaseUnitTest\", \":app:compileReleaseAndroidTestJavaWithJavac\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-d-evidence/kotlin-verified.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"docker\", \"exec\", \"orbitchat-stage-d-rust\", \"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--lib\", \"--bins\", \"--test\", \"android_microphone_state\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-d-evidence/rust-boundary-and-ui.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"docker\", \"exec\", \"orbitchat-stage-d-rust\", \"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--test\", \"android_microphone_state\", \"--timings\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-d-evidence/rust-boundary-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"bash\", \"/workspace/.orbitchat-integration/rust-run.sh\", \"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"/workspace/OrbitChat/screenshare/Cargo.toml\", \"--test\", \"android_microphone_state\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-d-evidence/rust-capture-green.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"bash\", \"/workspace/.orbitchat-integration/rust-run.sh\", \"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"/workspace/OrbitChat/screenshare/Cargo.toml\", \"--test\", \"android_microphone_state\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-d-evidence/rust-capture-red-online.json",
      "reason": "Process exited 101; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"bash\", \"/workspace/.orbitchat-integration/rust-run.sh\", \"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"/workspace/OrbitChat/screenshare/Cargo.toml\", \"--test\", \"android_microphone_state\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-d-evidence/rust-capture-red-run.json",
      "reason": "Process exited 101; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"/workspace/.orbitchat-integration/rust-run.sh\", \"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"--test\", \"android_microphone_state\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-d-evidence/rust-capture-red.json",
      "reason": "[Errno 13] Permission denied: '/workspace/.orbitchat-integration/rust-run.sh'"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"docker\", \"exec\", \"--user\", \"0\", \"orbitchat-stage-d-rust\", \"sh\", \"-c\", \"apt-get -o APT::Sandbox::User=root -o Acquire::https::CaInfo=/run/proxy-ca.crt update && apt-get -o APT::Sandbox::User=root -o Acquire::https::CaInfo=/run/proxy-ca.crt install -y --no-install-recommends curl\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-d-evidence/rust-container-curl-root.json",
      "reason": "Process exited 100; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"docker\", \"exec\", \"--user\", \"0\", \"orbitchat-stage-d-rust\", \"sh\", \"-c\", \"apt-get update && apt-get install -y --no-install-recommends curl\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-d-evidence/rust-container-curl.json",
      "reason": "Process exited 100; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"bash\", \"/workspace/.orbitchat-integration/rust-run.sh\", \"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"/workspace/OrbitChat/screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--lib\", \"--bins\", \"--test\", \"android_microphone_state\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-d-evidence/rust-shared-ui.json",
      "reason": "Process exited 101; retained, including failures preceding fixes."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"docker\", \"exec\", \"orbitchat-stage-d-rust\", \"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--lib\", \"--bins\", \"--test\", \"android_microphone_state\", \"--test\", \"call-feedback\", \"--timings\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-d-evidence/rust-verified.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"docker\", \"exec\", \"orbitchat-stage-d-rust\", \"rustfmt\", \"--check\", \"--edition\", \"2021\", \"--config\", \"skip_children=true\", \"screenshare/android/src/rtc.rs\", \"screenshare/android/src/mobile_audio.rs\", \"screenshare/tests/android_microphone_state.rs\", \"screenshare/tests/call-feedback.rs\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-d-evidence/rustfmt-focused.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"docker\", \"exec\", \"orbitchat-stage-d-rust\", \"rustfmt\", \"--check\", \"--edition\", \"2021\", \"--config\", \"skip_children=true\", \"screenshare/src/backend.rs\", \"screenshare/src/chat.rs\"]",
      "environment": "Local process receipt; CI authority is separate",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/stage-d-evidence/rustfmt-shared-full.json",
      "reason": "Process exited 1; retained, including failures preceding fixes."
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
