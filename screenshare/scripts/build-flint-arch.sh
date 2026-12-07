#!/usr/bin/env bash
# Build a real pacman package from this integrated production client.
set -euo pipefail
client_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
repo_dir="$(dirname -- "$client_dir")"
export DISABLE_TELEMETRY=1
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$client_dir/target}"
mkdir -p -- "$CARGO_TARGET_DIR"
CARGO_TARGET_DIR="$(cd -- "$CARGO_TARGET_DIR" && pwd)"
export CARGO_TARGET_DIR
output_dir="${1:-$client_dir/dist/local-flint-$(date +%Y%m%d-%H%M%S)}"
mkdir -p -- "$output_dir"
output_dir="$(cd -- "$output_dir" && pwd)"
evidence_dir="$output_dir/evidence"
cd -- "$repo_dir"
python "$client_dir/scripts/task-report.py" start "$evidence_dir"
# Package validation is desktop-only. API tests that bind localhost sockets and
# Android-only fixtures are separate from this Arch package build.
python "$client_dir/scripts/headless-checks.py" --target-dir "$CARGO_TARGET_DIR" --evidence-dir "$evidence_dir" desktop-unit -- cargo test --locked --manifest-path "$client_dir/Cargo.toml" -p screenshare --lib -- --skip network::api
python "$client_dir/scripts/headless-checks.py" --target-dir "$CARGO_TARGET_DIR" --evidence-dir "$evidence_dir" attachment-unit -- cargo test --locked --manifest-path "$client_dir/Cargo.toml" -p screenshare --bin screenshare chat::tests::
python "$client_dir/scripts/headless-checks.py" --target-dir "$CARGO_TARGET_DIR" --evidence-dir "$evidence_dir" desktop-ui -- cargo test --locked --manifest-path "$client_dir/Cargo.toml" -p screenshare --test remember_me --test gui_zip_ui --test ui_layout --test settings_scroll --test chat-history-scroll --test chat-hover --test emoji-rendering --test call-feedback --test live_volume
QT_QPA_PLATFORM=offscreen python "$client_dir/scripts/headless-checks.py" --target-dir "$CARGO_TARGET_DIR" --evidence-dir "$evidence_dir" native-file-drop -- cargo test --locked --manifest-path "$client_dir/Cargo.toml" -p screenshare --test native_file_drop -- --ignored
QT_QPA_PLATFORM=offscreen python "$client_dir/scripts/headless-checks.py" --target-dir "$CARGO_TARGET_DIR" --evidence-dir "$evidence_dir" packaged-fonts -- cargo test --locked --manifest-path "$client_dir/Cargo.toml" -p screenshare --test native-fonts -- --ignored
python "$client_dir/scripts/headless-checks.py" --target-dir "$CARGO_TARGET_DIR" --evidence-dir "$evidence_dir" updater -- cargo test --locked --manifest-path "$client_dir/Cargo.toml" -p orbitchat-update
python "$client_dir/scripts/headless-checks.py" --target-dir "$CARGO_TARGET_DIR" --evidence-dir "$evidence_dir" production-release -- cargo build --locked --release --manifest-path "$client_dir/Cargo.toml" -p screenshare -p orbitchat-update
python "$client_dir/scripts/headless-checks.py" --target-dir "$CARGO_TARGET_DIR" --evidence-dir "$evidence_dir" stage-runtime -- python "$client_dir/scripts/package-runtime.py" stage-arch --binary "$CARGO_TARGET_DIR/release/screenshare" --helper "$CARGO_TARGET_DIR/release/orbitchat-update" --output "$output_dir/runtime"
python "$client_dir/scripts/headless-checks.py" --target-dir "$CARGO_TARGET_DIR" --evidence-dir "$evidence_dir" pacman-package -- python "$client_dir/scripts/package-arch.py" --input "$output_dir/runtime" --output "$output_dir/package"
python "$client_dir/scripts/task-report.py" report "$evidence_dir" --output "$output_dir/TEST-EVIDENCE.md"
printf 'Install the package from: %s/package/\n' "$output_dir"
