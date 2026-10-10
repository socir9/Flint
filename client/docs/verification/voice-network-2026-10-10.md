# Voice, microphone monitoring and realtime — local verification

Base: integration `8a072c097bae008de3ef88f00cd808fa52e9cae8`, with the preceding
local chat changes retained. No backend or shared contract changed.

Real decoder regression retained 100 ms of PCM after a 250 ms consumer stall.
The production receive adapter now keeps three 10 ms frames; the same actual
LiveKit test measured 30 ms. WebRTC NetEq still determines network jitter handling.
The latency probe now uses this production receive adapter.

The local microphone monitor delivered 20 ms batches and replayed PCM that was 192.4 ms old
after a 200 ms render stall. It now uses 10 ms frames, preserves capture timestamps,
requests the call path's 20 ms capture/30 ms output device buffers, and bounds/leaks
the processed source and playback/meter queues. The final actual GStreamer test
measured 12.2 ms age at the next submission after that stall. Gain, output format,
noise suppression, cancellation and privacy tests passed.

Realtime no longer renews fresh credentials on every transport reconnect. HTTP 401
or server close 4401 requests renewal; temporary refresh failures retry with bounded
backoff. Credential waits, event delivery and socket writes are cancellable.
Writes have a 5 s deadline; readiness has 15 s and subsequent silence has three
negotiated heartbeat periods. The first retry wait is 250 ms instead of 500 ms;
TCP_NODELAY avoids Nagle delay on small commands. Cursor/dedup/ACK, session isolation
and token single-flight behavior retain coverage.

The six reproduced failures were: fresh-token reconnect overhead, stalled-refresh
cancellation, full-event-queue cancellation, monitor frame batching, stale monitor
audio and decoder backlog. Each has a behavioral regression with a preserved RED
receipt and passing final verification.

Final workspace: 314 passed, 17 ignored, 0 failed. Ten ignored native SFU/controller
cases and the latency case then passed, for 325 unique Rust tests; six unrelated
fixtures remain not run. Two real Rust clients exercised the actual private API,
PostgreSQL/Redis/MinIO and LiveKit: registration/session, messaging, private media,
call start/accept/scoped grants, nonzero decoded PCM and call end. Latest receiver
observed 150720 nonzero PCM samples and 25 changing decoded video frames. Manual
mute, PTT, rejected unmute, failed-device recovery, rejoin and cleanup passed.
Strict Clippy and formatting passed on the final source.

Synthetic steady-state latency varies between runs; the measurements below do
not establish an ordinary-talk or physical-device speedup. The demonstrated
performance improvement is smaller application backlog after stalls. The public
server health request was rejected by the environment's HTTPS proxy, so public
voice operation and physical Windows/Linux microphone latency remain unverified.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec -e CC=clang-21 -e CXX=clang++-21 -e SSL_CERT_FILE=/run/ca-bundle.pem -e CARGO_INCREMENTAL=0 -e CARGO_PROFILE_DEV_DEBUG=0 -e CARGO_PROFILE_TEST_DEBUG=0 orbitchat-chat-review cargo test --locked --no-default-features --features desktop,media --workspace",
      "environment": "Owned Debian 13 Docker guest orbitchat-chat-review; Rust/Cargo 1.99.0, Clang 21.1.8, GStreamer 1.26.2; desktop,media; no physical devices or host desktop; DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/artifacts/voice-review/verified-workspace.json; verified-workspace.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec -e CC=clang-21 -e CXX=clang++-21 -e SSL_CERT_FILE=/run/ca-bundle.pem -e CARGO_INCREMENTAL=0 -e CARGO_PROFILE_DEV_DEBUG=0 -e CARGO_PROFILE_TEST_DEBUG=0 orbitchat-chat-review cargo clippy --locked --no-default-features --features desktop,media --workspace --all-targets -- -D warnings",
      "environment": "Owned Debian 13 Docker guest orbitchat-chat-review; Rust/Cargo 1.99.0, Clang 21.1.8, GStreamer 1.26.2; desktop,media; no physical devices or host desktop; DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/artifacts/voice-review/verified-clippy.json; verified-clippy.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec orbitchat-chat-review cargo fmt --all -- --check",
      "environment": "Owned Debian 13 Docker guest orbitchat-chat-review; Rust/Cargo 1.99.0, Clang 21.1.8, GStreamer 1.26.2; desktop,media; no physical devices or host desktop; DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/artifacts/voice-review/verified-fmt.json; verified-fmt.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "python client/artifacts/voice-review/run-owned.py api",
      "environment": "Owned Debian 13 Docker guest orbitchat-chat-review; Rust/Cargo 1.99.0, Clang 21.1.8, GStreamer 1.26.2; desktop,media; no physical devices or host desktop; DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/artifacts/voice-review/verified-api.json; verified-api.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "python client/artifacts/voice-review/run-owned.py media",
      "environment": "Owned Debian 13 Docker guest orbitchat-chat-review; Rust/Cargo 1.99.0, Clang 21.1.8, GStreamer 1.26.2; desktop,media; no physical devices or host desktop; DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/artifacts/voice-review/verified-media-final.json; verified-media-final.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "python client/artifacts/voice-review/run-owned.py microphone",
      "environment": "Owned Debian 13 Docker guest orbitchat-chat-review; Rust/Cargo 1.99.0, Clang 21.1.8, GStreamer 1.26.2; desktop,media; no physical devices or host desktop; DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/artifacts/voice-review/verified-microphone-final.json; verified-microphone-final.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "python client/artifacts/voice-review/run-owned.py latency",
      "environment": "Owned Debian 13 Docker guest orbitchat-chat-review; Rust/Cargo 1.99.0, Clang 21.1.8, GStreamer 1.26.2; desktop,media; no physical devices or host desktop; DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/artifacts/voice-review/voice-latency-quiet-before.json; voice-latency-quiet-before.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "python client/artifacts/voice-review/run-owned.py latency",
      "environment": "Owned Debian 13 Docker guest orbitchat-chat-review; Rust/Cargo 1.99.0, Clang 21.1.8, GStreamer 1.26.2; desktop,media; no physical devices or host desktop; DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/artifacts/voice-review/verified-latency-final.json; verified-latency-final.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "python client/artifacts/voice-review/run-owned.py latency",
      "environment": "Owned Debian 13 Docker guest orbitchat-chat-review; Rust/Cargo 1.99.0, Clang 21.1.8, GStreamer 1.26.2; desktop,media; no physical devices or host desktop; DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/artifacts/voice-review/verified-latency-repeat.json; verified-latency-repeat.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec -e CARGO_INCREMENTAL=0 orbitchat-chat-review cargo test --locked --no-default-features --features desktop --test api-rust realtime_ -- --nocapture",
      "environment": "Owned Debian 13 Docker guest orbitchat-chat-review; Rust/Cargo 1.99.0, Clang 21.1.8, GStreamer 1.26.2; desktop,media; no physical devices or host desktop; DISABLE_TELEMETRY=1",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client/artifacts/voice-review/realtime-red.json; realtime-red.log",
      "reason": "Original realtime failed three regressions: unnecessary refresh after transport loss, cancellation stalled on refresh, cancellation stalled on event backpressure."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec -e CC=clang-21 -e CXX=clang++-21 -e SSL_CERT_FILE=/run/ca-bundle.pem -e CARGO_INCREMENTAL=0 -e CARGO_PROFILE_DEV_DEBUG=0 -e CARGO_PROFILE_TEST_DEBUG=0 orbitchat-chat-review cargo test --locked --no-default-features --features desktop,media --lib microphone_monitor_ -- --nocapture",
      "environment": "Owned Debian 13 Docker guest orbitchat-chat-review; Rust/Cargo 1.99.0, Clang 21.1.8, GStreamer 1.26.2; desktop,media; no physical devices or host desktop; DISABLE_TELEMETRY=1",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client/artifacts/voice-review/microphone-red.json; microphone-red.log",
      "reason": "Original monitor delivered 20 ms batches and replayed PCM approximately 192.4 ms old after a 200 ms output stall."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "python client/artifacts/voice-review/run-owned.py receive-backlog",
      "environment": "Owned Debian 13 Docker guest orbitchat-chat-review; Rust/Cargo 1.99.0, Clang 21.1.8, GStreamer 1.26.2; desktop,media; no physical devices or host desktop; DISABLE_TELEMETRY=1",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client/artifacts/voice-review/receive-backlog-red.json; receive-backlog-red.log",
      "reason": "Original production decoder staging retained 100 ms of PCM after a 250 ms application consumer stall."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "docker exec -e CARGO_INCREMENTAL=0 orbitchat-chat-review cargo test --locked --no-default-features --features desktop,media --workspace --no-run",
      "environment": "Owned Debian 13 guest; Rust/Cargo 1.99.0, Clang 19, GStreamer 1.26.2; managed CA not yet configured for SDK dependency fetch.",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client/artifacts/voice-review/media-build.json; media-build.log",
      "reason": "Initial guest did not trust the managed network CA for the WebRTC dependency download. Correct CA installed; verification was never disabled."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "docker exec -e SSL_CERT_FILE=/run/ca-bundle.pem -e CARGO_INCREMENTAL=0 orbitchat-chat-review cargo test --locked --no-default-features --features desktop,media --workspace --no-run",
      "environment": "Same owned Debian 13 guest; managed CA trusted; Clang 19 before installation of required Clang 21.",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client/artifacts/voice-review/media-build-retry.json; media-build-retry.log",
      "reason": "Dependency requires Clang 21 or newer; initial guest had Clang 19. Installed Clang 21.1.8."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker exec -e CC=clang-21 -e CXX=clang++-21 -e SSL_CERT_FILE=/run/ca-bundle.pem -e CARGO_INCREMENTAL=0 -e CARGO_PROFILE_DEV_DEBUG=0 -e CARGO_PROFILE_TEST_DEBUG=0 orbitchat-chat-review cargo clippy --locked --no-default-features --features desktop,media --workspace --all-targets -- -D warnings",
      "environment": "Owned Debian 13 Docker guest orbitchat-chat-review; Rust/Cargo 1.99.0, Clang 21.1.8, GStreamer 1.26.2; desktop,media; no physical devices or host desktop; DISABLE_TELEMETRY=1",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client/artifacts/voice-review/clippy.json; clippy.log",
      "reason": "Clippy required as_chunks instead of chunks_exact. Corrected and reran verification on the final source."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "python client/artifacts/voice-review/run-owned.py latency",
      "environment": "Owned Debian 13 Docker guest orbitchat-chat-review; Rust/Cargo 1.99.0, Clang 21.1.8, GStreamer 1.26.2; desktop,media; no physical devices or host desktop; DISABLE_TELEMETRY=1",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client/artifacts/voice-review/voice-latency-baseline.json; voice-latency-baseline.log",
      "reason": "Initial owned fixture SDK signaling used the inherited HTTP proxy even for loopback. The fixture-only runner now removes proxy variables for private endpoints."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "python client/artifacts/voice-review/run-owned.py media",
      "environment": "Owned Debian 13 Docker guest orbitchat-chat-review; Rust/Cargo 1.99.0, Clang 21.1.8, GStreamer 1.26.2; desktop,media; no physical devices or host desktop; DISABLE_TELEMETRY=1",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client/artifacts/voice-review/verified-media.json; verified-media.log",
      "reason": "One repeated controller case refused to overwrite an earlier synthetic recording. The owned harness now gives each run a fresh artifact directory and preserves prior files."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "DISABLE_TELEMETRY=1 python client/native/scripts/start-test-backend.py --rtc-internal --output /workspace/OrbitChat/client/native/artifacts/voice-review-backend --wait",
      "environment": "Owned disposable Compose project orbitchat-rust-ebfd72ac24",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client/artifacts/voice-review/backend-setup.log; backend-build.log; minio-build.log; backend-start.log; backend-start-retry.log; backend-start-final.log",
      "reason": "Initial dependency fetch lacked the managed CA. Follow-up setup also exposed invalid build:null Compose override and proxying of the LiveKit loopback health check. Final fixture uses trusted CA BuildKit secret, prebuilt images and direct loopback healthcheck; API, SFU, Redis, PostgreSQL and MinIO became healthy."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "python urllib.request.urlopen('https://ghostdrive.zapto.org/health/ready', timeout=12); same for /health/live",
      "environment": "Managed workspace network through its configured HTTPS proxy",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client/artifacts/voice-review/production-health.json; production-health-blocker.json",
      "reason": "Proxy refused the HTTPS CONNECT tunnel with 403 before the target server could respond. This does not establish whether the public service is healthy."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --workspace --all-features; physical WASAPI microphone/call acceptance",
      "environment": "Current local task environment",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none — not run",
      "reason": "No Windows environment or physical audio devices available. No Windows result is inferred from Linux synthetic media."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "Owned Arch packaging/update fixture tests; isolated Secret Service/keyring restart tests; reported private MP4 tests",
      "environment": "Current local task environment",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none — not run",
      "reason": "Six remaining ignored cases require fresh updater/Arch/keyring fixtures or the reported private media file. They are outside this voice/network change and were not executed."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "Public-server authenticated voice call, disconnect and physical end-to-end microphone latency",
      "environment": "Current local task environment",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none — not run",
      "reason": "Public endpoint is inaccessible through this environment proxy. Controlled private backend/SFU was used for protocol acceptance; no production accounts, data or server configuration were modified."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "GitHub CI",
      "environment": "Current local task environment",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none — not run",
      "reason": "Explicit user instruction: GitHub CI must not be used. All commands ran locally; no push or Actions run was initiated."
    }
  ],
  "limitations": [
    "Uncommitted local integration worktree, base 8a072c097bae008de3ef88f00cd808fa52e9cae8. Source fingerprints are recorded in client/artifacts/voice-review/source-index.json. Earlier chat fixes remain present.",
    "Linux Debian 13, not an Arch or Windows packaging/hardware acceptance run. Default GPU rendering was verified in the preceding chat task; this task uses headless software UI plus actual native media.",
    "314 default workspace tests passed with 17 ignored; 10 owned-SFU cases and the latency case were subsequently executed, leaving six unrelated fixture cases not run. Repeated targeted tests are not added to the unique count of 325.",
    "Audio uses audiotestsrc/native PCM, dummy SDK device path and fakesink. No host microphone, speakers, camera, screen, desktop or notifications accessed.",
    "Confirmed application backlog reduction: receive PCM 100 to 30 ms after a 250 ms consumer stall; monitor next PCM age about 192.4 to 12.2 ms after a 200 ms output stall.",
    "Warm synthetic capture-to-playback-submission baseline median 50.1 ms/max90.0 ms; final median60.0 ms/max80.1 ms; repeat median79.6 ms/max128.5 ms. Run variance prevents a claim of improved steady-state or physical end-to-end latency. A separate run during compilation reached129.8 ms median and is retained but not used for comparison.",
    "Measured final synthetic join112.8–170.5 ms and close23.1–70.6 ms, three cycles. These omit API token authorization timing, public Internet conditions and physical device startup.",
    "Private fixture runner scripts, local Compose overrides, sanitized process manifests and generated media are ignored artifacts. Credentials are ephemeral process/owned-container data and are not written into reports or argv.",
    "Source changes remain local; no publication or deployment and no GitHub CI."
  ]
}
```
