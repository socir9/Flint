# Flint 0.2.9 — Windows/Linux synthetic audio

Base: integration 41c3951. Two separate native OS processes use the production
Rtc connection/event/mute implementation, real authenticated backend grants,
LiveKit 1.9.11 and generated 48 kHz mono PCM. Windows runs locally; Linux runs in
an Arch container on a different Linux host. Synthetic mode is feature-gated,
requires explicit disposable loopback endpoints, and replaces device I/O only.
It is excluded from release builds. No microphone, speaker or raw recording was used.

The baseline received all four expected tones, then the Windows UI-thread mute
panicked because LiveKit's asynchronous signaling callback had no Tokio context.
Rtc now retains its owning runtime and enters it for synchronous SDK controls
called from UI threads. A second attempt found that diagnostic mute state must
come from RemoteTrackPublication, not the stale RemoteAudioTrack snapshot.
Both failures and the original baseline patch/archives' hashes are retained.

The final run exited 0: two full call generations; bidirectional microphone and
screen-audio decode; UI-thread mute/unmute on each OS; independent receive gates;
no samples progressing after close; real SFU room_finished ending the backend call;
and successful restart in the same conversation. Each steady measurement received
120–121 nonzero frames (57,600–58,080 samples) with the remote expected frequency.
During either sender's microphone mute, 48,000 decoded microphone samples were zero
while screen audio continued with 100 nonzero frames. The suite checks waveforms,
not only connection state. The final trace has no rust_panic event.

| Receiver | Microphone received | Screen audio received |
| --- | --- | --- |
| Windows | Linux tone 660 Hz | Linux tone 1320 Hz |
| Linux | Windows tone 440 Hz | Windows tone 880 Hz |

## Diagnostics

Private, rotating JSONL records startup, call/grant lifecycle, connection failure
categories, subscribed audio source, decoded frame counts/RMS, mute requests and
application, receive gates, reconnect/disconnect and source-only panic locations.
Remote PCM is inspected in memory; samples, messages, endpoints, credentials,
participant identities and SDK error text are never written into these files.
At most two 256 KiB files are retained. Receiver counters are decoded PCM counters,
not a claim that physical speakers produced sound. Positive fractional per-track
attenuation and desktop system-audio capture remain outside this test.

Default paths (XDG_CONFIG_HOME overrides the desktop configuration root):
- Windows: %APPDATA%/screenshare/diagnostics/events.jsonl
- Linux: ~/.config/screenshare/diagnostics/events.jsonl
- Android: private app files/screenshare/diagnostics/events.jsonl (connection events).

Use the event order and local numeric connection field. Clocks on separate hosts
need not match; the test measures sample counts and uses explicit control barriers.
The existing logger's payload-rejection and bounded-rotation tests passed.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo build --offline --locked --manifest-path screenshare/Cargo.toml --features synthetic-media-tests --example cross-platform-audio",
      "environment": "Windows; owned build/test environment; DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "cross-platform-audio-0.2.9-evidence/windows-probe-build.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo build --offline --locked --manifest-path screenshare/Cargo.toml --features synthetic-media-tests --example cross-platform-audio",
      "environment": "Windows; owned build/test environment; DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "cross-platform-audio-0.2.9-evidence/windows-probe-fixed.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo build --offline --locked --manifest-path screenshare/Cargo.toml --features synthetic-media-tests --example cross-platform-audio",
      "environment": "Windows; owned build/test environment; DISABLE_TELEMETRY=1",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "cross-platform-audio-0.2.9-evidence/windows-probe-publication-state.json",
      "reason": "Initial diagnostic method signature did not yet include the new publication argument; corrected before the successful build."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo build --offline --locked --manifest-path screenshare/Cargo.toml --features synthetic-media-tests --example cross-platform-audio",
      "environment": "Windows; owned build/test environment; DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "cross-platform-audio-0.2.9-evidence/windows-probe-publication-fixed.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker run --rm --name flint-audio-029-linux-build --label orbitchat.task=cross-platform-audio-029 --cpus 4 --memory 6g -e DISABLE_TELEMETRY=1 -e CARGO_HOME=/cargo -e CARGO_TARGET_DIR=/build -e CARGO_BUILD_JOBS=4 -e CARGO_INCREMENTAL=0 -v /home/scr/flint-audio-0.2.9-20261012/source:/source -v /home/scr/flint-build-0.2.5-273f5c9-20261011/target:/build -v /home/scr/flint-build-0.2.5-273f5c9-20261011/cargo:/cargo flint-release:0.2.5 cargo build --offline --locked --release --manifest-path screenshare/Cargo.toml --features synthetic-media-tests --example cross-platform-audio",
      "environment": "Linux; owned build/test environment; DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "cross-platform-audio-0.2.9-evidence/linux-probe-build.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker run --rm --name flint-audio-029-linux-build --label orbitchat.task=cross-platform-audio-029 --cpus 4 --memory 6g -e DISABLE_TELEMETRY=1 -e CARGO_HOME=/cargo -e CARGO_TARGET_DIR=/build -e CARGO_BUILD_JOBS=4 -e CARGO_INCREMENTAL=0 -v /home/scr/flint-audio-0.2.9-20261012/source:/source -v /home/scr/flint-build-0.2.5-273f5c9-20261011/target:/build -v /home/scr/flint-build-0.2.5-273f5c9-20261011/cargo:/cargo flint-release:0.2.5 cargo build --offline --locked --release --manifest-path screenshare/Cargo.toml --features synthetic-media-tests --example cross-platform-audio",
      "environment": "Linux; owned build/test environment; DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "cross-platform-audio-0.2.9-evidence/linux-probe-fixed.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker run --rm --name flint-audio-029-linux-build --label orbitchat.task=cross-platform-audio-029 --cpus 4 --memory 6g -e DISABLE_TELEMETRY=1 -e CARGO_HOME=/cargo -e CARGO_TARGET_DIR=/build -e CARGO_BUILD_JOBS=4 -e CARGO_INCREMENTAL=0 -v /home/scr/flint-audio-0.2.9-20261012/source:/source -v /home/scr/flint-build-0.2.5-273f5c9-20261011/target:/build -v /home/scr/flint-build-0.2.5-273f5c9-20261011/cargo:/cargo flint-release:0.2.5 cargo build --offline --locked --release --manifest-path screenshare/Cargo.toml --features synthetic-media-tests --example cross-platform-audio",
      "environment": "Linux; owned build/test environment; DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "cross-platform-audio-0.2.9-evidence/linux-probe-publication-fixed.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "C:/Python312/python.exe screenshare/scripts/cross-platform-audio.py --linux-host 192.168.1.16 --ssh-user scr --vendor \"I:/orbi chat/.codex/updater-server-task/vendor\" --linux-source /home/scr/flint-audio-0.2.9-20261012/source --linux-target /home/scr/flint-build-0.2.5-273f5c9-20261011/target --linux-image flint-release:0.2.5 --windows-peer \"I:/orbi chat/.codex/updater-server-task/target-tests/debug/examples/cross-platform-audio.exe\" --output \"I:/orbi chat/.codex/cross-platform-audio-0.2.9/evidence/interop-after\"",
      "environment": "Windows x64 coordinator + native Arch Linux x64 peer on a separate Linux host; owned backend/SFU; no host capture or audio output",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "cross-platform-audio-0.2.9-evidence/interop-after-process.json",
      "reason": "Diagnostic publication mute state initially read from the stale track snapshot; changed to the live publication without relaxing the PCM silence assertion."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "C:/Python312/python.exe screenshare/scripts/cross-platform-audio.py --linux-host 192.168.1.16 --ssh-user scr --vendor \"I:/orbi chat/.codex/updater-server-task/vendor\" --linux-source /home/scr/flint-audio-0.2.9-20261012/source --linux-target /home/scr/flint-build-0.2.5-273f5c9-20261011/target --linux-image flint-release:0.2.5 --windows-peer \"I:/orbi chat/.codex/updater-server-task/target-tests/debug/examples/cross-platform-audio.exe\" --output \"I:/orbi chat/.codex/cross-platform-audio-0.2.9/evidence/interop-final\"",
      "environment": "Windows x64 coordinator + native Arch Linux x64 peer on a separate Linux host; owned backend/SFU; no host capture or audio output",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "cross-platform-audio-0.2.9-evidence/interop-final-process.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --offline --locked --manifest-path screenshare/Cargo.toml --lib diagnostics:: -- --nocapture --test-threads=1",
      "environment": "Windows; owned build/test environment; DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "cross-platform-audio-0.2.9-evidence/diagnostic-privacy.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker build --tag flint-audio-backend:0.2.9 --file server/Dockerfile.test server",
      "environment": "Linux; owned build/test environment; DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "cross-platform-audio-0.2.9-evidence/fixture-api-image.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "python3 /home/scr/flint-audio-0.2.9-20261012/setup-fixture.py",
      "environment": "Linux; owned build/test environment; DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "cross-platform-audio-0.2.9-evidence/fixture-start.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "python screenshare/scripts/cross-platform-audio.py --linux-host 192.168.1.16 --ssh-user scr --vendor \"I:/orbi chat/.codex/updater-server-task/vendor\" --linux-source /home/scr/flint-audio-0.2.9-20261012/source --linux-target /home/scr/flint-build-0.2.5-273f5c9-20261011/target --linux-image flint-release:0.2.5 --windows-peer \"I:/orbi chat/.codex/updater-server-task/target-tests/debug/examples/cross-platform-audio.exe\" --output \"I:/orbi chat/.codex/cross-platform-audio-0.2.9/evidence/interop-before\"",
      "environment": "Baseline, both native operating systems; this first direct invocation was not wrapped by record.py",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "cross-platform-audio-0.2.9-evidence/interop-before/result.json",
      "reason": "Observed process exit 1; UI-thread Windows microphone mute panicked outside Tokio. Bidirectional PCM had already passed."
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "client",
      "command": "Physical microphone, speakers and native notification acceptance",
      "environment": "NOT RUN",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none \u2014 not run",
      "reason": "Synthetic PCM only; no host devices or visible GUIs."
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "client",
      "command": "Physical microphone, speakers and GUI acceptance",
      "environment": "NOT RUN",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none \u2014 not run",
      "reason": "Native client media code ran in a device-free Arch container; physical I/O excluded."
    },
    {
      "platform": "Other",
      "kind": "manual",
      "area": "client",
      "command": "Hosted CI and full unrelated suites",
      "environment": "NOT RUN",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none \u2014 not run",
      "reason": "Scoped cross-platform media, diagnostics and release checks only."
    }
  ],
  "limitations": [
    "Synthetic PCM traversed actual native WebRTC/Opus and a real SFU, but physical microphones/speakers and GUI calls were not exercised.",
    "The backend/SFU used isolated test services; production backend/container configuration was not changed.",
    "The test binary uses synthetic-media-tests and is not included in updater payloads.",
    "Release builds, signing and publication are recorded in the follow-up release evidence."
  ]
}
```
