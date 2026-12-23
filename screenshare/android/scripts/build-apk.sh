#!/usr/bin/env bash
set -euo pipefail
project_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
: "${ANDROID_HOME:?Set ANDROID_HOME}"
export DISABLE_TELEMETRY=1
gradle -p "$project_dir/kotlin" --no-daemon :app:assembleRelease
