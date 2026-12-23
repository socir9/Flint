#!/bin/bash
# Forced command. Only stdin crosses into the unprivileged offline container.
set -euo pipefail
exec 9>/var/lib/flint-publisher/flint-arch-333.lock
flock -n 9
exec timeout 100m docker run --pull=never --rm -i --network none --user 10001:10001 \
  --cap-drop ALL --security-opt no-new-privileges --cpus=8 --memory=16g --memory-swap=16g \
  --pids-limit=2048 --entrypoint /usr/bin/bash \
  sha256:3ee8dc13c47b9050d13f5699292a741a2849429866f7bddc8bceb17206c912a8 -ec '
set -o pipefail
work=$(mktemp -d)
cd "$work"
mkdir src
tar -xf - -C src --no-same-owner --no-same-permissions
cat >/dev/null
cd src
export LK_CUSTOM_WEBRTC=/tmp/linux-x64-release DISABLE_TELEMETRY=1 CARGO_HOME=/cargo CARGO_TARGET_DIR=/build CARGO_BUILD_JOBS=6 CARGO_NET_OFFLINE=true
cargo build --frozen --release --workspace --manifest-path screenshare/Cargo.toml >&2
python screenshare/scripts/package-runtime.py stage-arch --binary /build/release/screenshare --helper /build/release/orbitchat-update --output "$work/runtime" >&2
python screenshare/scripts/package-arch.py --input "$work/runtime" --output "$work/out" >&2
cd "$work/out"
cp /build/release/orbitchat-release .
tar -cf - orbitchat-release flint-chat-*.pkg.tar.zst
'
