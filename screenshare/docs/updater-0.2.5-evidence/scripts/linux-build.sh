#!/bin/sh
set -eu
TASK=/home/scr/flint-build-0.2.5-273f5c9-20261011
cd "$TASK"
mkdir -p source target cargo
tar -xzf source-0.2.5.tar.gz -C source
docker image inspect archlinux:base --format '{{index .RepoDigests 0}}' > base-digest.txt
sed "s|^FROM archlinux:base$|FROM $(cat base-digest.txt)|" Dockerfile.linux > Dockerfile.pinned
docker build -f Dockerfile.pinned -t flint-release:0.2.5 .
docker run --rm --user root -v "$TASK/source:/source" -v "$TASK/target:/build" -v "$TASK/cargo:/cargo" flint-release:0.2.5 chown -R 10001:10001 /source /build /cargo
docker run --rm --name flint-release-025 -v "$TASK/source:/source" -v "$TASK/target:/build" -v "$TASK/cargo:/cargo" flint-release:0.2.5 sh -eu -c '
rustc -V
clang --version | head -1
python .codex/updater-server-task/record.py linux-release cargo build --locked --release --workspace --manifest-path screenshare/Cargo.toml --bin screenshare --bin orbitchat-update --bin orbitchat-release
python .codex/updater-server-task/record.py linux-ui /build/release/screenshare --verify-ui
python .codex/updater-server-task/record.py linux-media /build/release/screenshare --verify-media
python .codex/updater-server-task/record.py linux-stage python screenshare/scripts/package-runtime.py stage-arch --binary /build/release/screenshare --helper /build/release/orbitchat-update --output screenshare/artifacts/release-0.2.5/arch-runtime
python .codex/updater-server-task/record.py linux-package python screenshare/scripts/package-arch.py --input screenshare/artifacts/release-0.2.5/arch-runtime --output screenshare/artifacts/release-0.2.5/arch-package
'
