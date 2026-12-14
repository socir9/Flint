#!/usr/bin/env bash
set -euo pipefail
transfer_network_args=()
if [[ -n "${FLINT_TEST_NETWORK:-}" ]]; then
  transfer_network_args=(--network "$FLINT_TEST_NETWORK")
fi
exec docker run --rm --init --user 1000:1000 --security-opt no-new-privileges:true --cap-drop ALL \
  "${transfer_network_args[@]}" -e FLINT_TEST_API \
  -v /workspace/OrbitChat:/workspace/OrbitChat \
  -v /workspace/work/large-transfers:/workspace/work/large-transfers \
  -v /workspace/.orbitchat-integration:/workspace/.orbitchat-integration \
  -e CARGO_HOME=/workspace/.orbitchat-integration/cargo-home \
  -e CARGO_TARGET_DIR=/workspace/.orbitchat-integration/cargo-target \
  -e CARGO_HTTP_CAINFO=/etc/ssl/certs/ca-certificates.crt \
  -e NO_PROXY=localhost,127.0.0.1,minio-test -e no_proxy=localhost,127.0.0.1,minio-test \
  -e DISABLE_TELEMETRY=1 orbitchat-integration-rust "$@"
