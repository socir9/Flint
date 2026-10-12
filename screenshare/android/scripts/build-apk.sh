#!/usr/bin/env bash
set -euo pipefail
project_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
: "${ANDROID_HOME:?Set ANDROID_HOME}"
: "${ANDROID_NDK_HOME:?Set ANDROID_NDK_HOME}"
: "${CARGO_TARGET_DIR:?Reuse an explicit Cargo target directory}"
export DISABLE_TELEMETRY=1 CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=4
# Slint's Android backend also builds Skia, whose build script reads ANDROID_NDK.
export ANDROID_NDK="$ANDROID_NDK_HOME"
export ANDROID_JAR="$ANDROID_HOME/platforms/android-35/android.jar"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android28-clang"
export CC_aarch64_linux_android="$CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER"
export AR_aarch64_linux_android="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin/llvm-ar"
cargo rustc --offline --locked --manifest-path "$project_dir/Cargo.toml" --target aarch64-linux-android --release --lib -- -C link-arg=-Wl,-z,max-page-size=16384
mkdir -p "$project_dir/platform/app/src/main/jniLibs/arm64-v8a"
cp "$CARGO_TARGET_DIR/aarch64-linux-android/release/libflint_android.so" "$project_dir/platform/app/src/main/jniLibs/arm64-v8a/"
gradle -p "$project_dir/platform" --no-daemon :app:assembleRelease
