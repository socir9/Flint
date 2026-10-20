#!/bin/bash
set -euo pipefail
exec docker exec \
 -e JAVA_HOME=/workspace/OrbitChat/work/stage-d/jdk17 \
 -e PATH=/workspace/OrbitChat/work/stage-d/curl-runtime/bin:/usr/local/cargo/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin \
 -e CURL_CA_BUNDLE=/run/proxy-ca.crt \
 -e CARGO_TARGET_DIR=/workspace/OrbitChat/work/stage-d/android-target \
 -e ANDROID_HOME=/workspace/OrbitChat/work/stage-d/sdk \
 -e ANDROID_NDK=/workspace/OrbitChat/work/stage-d/sdk/ndk/27.2.12479018 \
 -e ANDROID_NDK_HOME=/workspace/OrbitChat/work/stage-d/sdk/ndk/27.2.12479018 \
 -e CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=/workspace/OrbitChat/work/stage-d/sdk/ndk/27.2.12479018/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android28-clang \
 -e CC_aarch64_linux_android=/workspace/OrbitChat/work/stage-d/sdk/ndk/27.2.12479018/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android28-clang \
 -e AR_aarch64_linux_android=/workspace/OrbitChat/work/stage-d/sdk/ndk/27.2.12479018/toolchains/llvm/prebuilt/linux-x86_64/bin/llvm-ar \
 orbitchat-stage-d-rust "$@"
