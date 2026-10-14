set -eu
cd /source
export DISABLE_TELEMETRY=1 CC=clang CXX=clang++
python screenshare/scripts/headless-checks.py --target-dir /build --evidence-dir /source/evidence --jobs 8 linux-password-unit -- cargo test --offline --locked --manifest-path screenshare/Cargo.toml --lib registration_tests
python screenshare/scripts/headless-checks.py --target-dir /build --evidence-dir /source/evidence --jobs 8 --release linux-release -- cargo build --offline --locked --release --workspace --manifest-path screenshare/Cargo.toml --bin screenshare --bin orbitchat-update --bin orbitchat-release
python screenshare/scripts/headless-checks.py --target-dir /build --evidence-dir /source/evidence --jobs 8 linux-stage -- python screenshare/scripts/package-runtime.py stage-arch --binary /build/release/screenshare --helper /build/release/orbitchat-update --output screenshare/artifacts/release-0.2.22/arch-runtime
python screenshare/scripts/headless-checks.py --target-dir /build --evidence-dir /source/evidence --jobs 8 linux-package -- python screenshare/scripts/package-arch.py --input screenshare/artifacts/release-0.2.22/arch-runtime --output screenshare/artifacts/release-0.2.22/arch-package
python screenshare/scripts/headless-checks.py --target-dir /build --evidence-dir /source/evidence --jobs 8 linux-updater-package -- python screenshare/scripts/package-arch.py --input screenshare/artifacts/release-0.2.22/arch-runtime --output screenshare/artifacts/release-0.2.22/arch-updater-package --legacy-updater
python screenshare/scripts/headless-checks.py --target-dir /build --evidence-dir /source/evidence --jobs 8 linux-ui -- /build/release/screenshare --verify-ui
python screenshare/scripts/headless-checks.py --target-dir /build --evidence-dir /source/evidence --jobs 8 linux-media -- /build/release/screenshare --verify-media
tar -czf screenshare/artifacts/release-0.2.22/Flint-0.2.22-linux-x86_64.tar.gz -C screenshare/artifacts/release-0.2.22/arch-runtime .
