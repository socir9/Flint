# Audio handoff — 2026-10-09

Implemented only the assigned audio files. Backend work is unchanged. No commit,
staging, production action, host GUI, physical audio or other host media access.

- `rust/ringtone.rs`: one independent worker and a bounded/coalescing state slot;
  binds `ringtone-state-changed`, watches API epoch every 25 ms, owns shutdown.
  UI callbacks only replace state/signal; no playback wait in call/message actors.
  UI snapshots retain the epoch embedded in Workspace's `UUID:epoch` session key;
  they require that epoch to match the API before enabling sound. An unrelated
  callback after API invalidation cannot re-stamp stale UI as a fresh session.
- `rust/media/sounds.rs`: embedded assets and lifecycle engine; one active output,
  actual EOS looping with the same Playback, deduplication, output-volume updates
  without restart, drop-before-reopen on call/session/device changes, prompt
  suppression for clear/dismiss/auth/DND/sound-off/mute/epoch changes. Candidates
  created during a slow device-open are rechecked before they start.
- `rust/media_presentation.rs`: owns/shuts down the worker and routes notification
  requests directly to it. Synthetic output, selected device/volume and notification
  preferences are respected. Existing callback bindings are retained.
- `rust/media/pipeline.rs`: exposes snapshot EOS, replaces the harsh oscillator
  with the new finite WAV, and provides explicit synthetic/device/volume output.
- `rust/media/playback_tests.rs`: actual PCM, full user audio and real EOS replay
  tests use appsink/fakesink only. `media/mod.rs` exports the sounds module.

The original generated message chime is 480 ms, mono PCM16/48 kHz, with 20 ms cosine
attack, 70 ms cosine release and damped 523.251/1046.502/1569.753 Hz partials. Actual
peak is 0.0999755859375 and RMS is 0.02706260462079101. The adjacent
`assets/sounds/generate_notification.py` reproduces it without external samples.
SHA-256: `47a7f16af11b2c86b4e29ceb0569513b7d91db860154f54a25b9303076afb818`.

The supplied incoming audio is unchanged: SHA-256
`643ab585d26a798035359cea30c713c240da943d76ae3dea10c913e8a5ae9321`, equal to
`G:\pobrane\m2-res_106p.wav`. All 589824 samples (12.288 seconds) decode and are
nonzero. No crop, re-encode, host playback or modification of the source was made.

## Test Evidence

All cargo commands below were run inside `orbitchat-polish-012` using
`docker exec -w /workspace/client/native -e DISABLE_TELEMETRY=1 orbitchat-polish-012`.
Image: `orbitchat-slint-arch:latest`, Windows host orchestrating headless Linux.
Final source readback hashes are in `final-source-sha256.json` (the earlier snapshot
is preserved in `source-sha256.json`). They are candidate snapshots,
not clean-commit provenance; root's UI/interface work can continue concurrently.
Logs are local artifacts, not CI evidence. Root owns the full
combined Windows/Linux final matrix and any clean-commit validation.

```json
{
  "version": 1,
  "tests": [
    {"platform":"Linux","kind":"automated","area":"client","command":"cargo test --locked --no-default-features --features media --lib media::pipeline::playback_tests::notification_produces_finite_nonzero_pcm_without_physical_output -- --exact","environment":"Arch Docker; original oscillator","result":"FAIL","source":"self-reported","artifact":".tmp/audio-012/notification-red.log","reason":"Expected RED, exit101: original4320 frames vs expected23040"},
    {"platform":"Linux","kind":"automated","area":"client","command":"cargo test --locked --no-default-features --features media --lib media::sounds::tests","environment":"Arch Docker; inert lifecycle core before implementation","result":"FAIL","source":"self-reported","artifact":".tmp/audio-012/lifecycle-red.log","reason":"Expected RED, exit101: four behavioral cases failed"},
    {"platform":"Linux","kind":"automated","area":"client","command":"cargo test --locked --no-default-features --features media --lib media::sounds::tests","environment":"Arch Docker; intermediate shared Slint change","result":"FAIL","source":"self-reported","artifact":".tmp/audio-012/lifecycle-green.log","reason":"Exit101 before Rust tests: ListView could not contain root's search Timer; root moved Timer beside the ListView"},
    {"platform":"Linux","kind":"automated","area":"client","command":"cargo test --locked --no-default-features --features media --lib media::sounds::tests","environment":"Arch Docker; final audio implementation","result":"PASS","source":"self-reported","artifact":".tmp/audio-012/lifecycle-green-v2.log","reason":"Exit0;5 passed,0 failed/ignored; lifecycle, dedup, cancellation, coalescing and actual synthetic epoch/logout checks"},
    {"platform":"Linux","kind":"automated","area":"client","command":"cargo test --locked --no-default-features --features media --lib media::pipeline::playback_tests::notification","environment":"Arch Docker; appsink/fakesink only","result":"PASS","source":"self-reported","artifact":".tmp/audio-012/notification-green.log","reason":"Exit0;2 passed; finite23040-frame PCM, bounded peak, attack/release/no click and synthetic routing"},
    {"platform":"Linux","kind":"automated","area":"client","command":"cargo test --locked --no-default-features --features media --lib incoming_call","environment":"Arch Docker; appsink/fakesink only","result":"PASS","source":"self-reported","artifact":".tmp/audio-012/incoming-call-green.log","reason":"Exit0;2 passed; entire supplied WAV and actual EOS replay without physical devices"},
    {"platform":"Linux","kind":"automated","area":"client","command":"cargo test --locked --no-default-features --features media --bin orbitchat ringtone::tests","environment":"Arch Docker; incorrect binary feature selection","result":"FAIL","source":"self-reported","artifact":".tmp/audio-012/ringtone-ui-green.log","reason":"Exit101: binary test_window/ringtone and SVG loader require desktop feature; repeated with desktop,media"},
    {"platform":"Linux","kind":"automated","area":"client","command":"cargo test --locked --no-default-features --features desktop,media --bin orbitchat ringtone::tests","environment":"Arch Docker; isolated offscreen Slint child and synthetic output","result":"PASS","source":"self-reported","artifact":".tmp/audio-012/ringtone-ui-green-v2.log","reason":"Exit0;1 test and isolated child passed; actual callback, dedup, immediate dismissal/DND/logout state and shutdown within1second"},
    {"platform":"Linux","kind":"automated","area":"client","command":"cargo test --locked --no-default-features --features desktop,media --bin orbitchat ringtone::tests","environment":"Arch Docker; added stale-session callback regression before correction","result":"FAIL","source":"self-reported","artifact":".tmp/audio-012/ringtone-epoch-red.log","reason":"Expected RED, exit101: API invalidation plus a volume callback incorrectly changed the stale UI snapshot from epoch0 to1"},
    {"platform":"Linux","kind":"automated","area":"client","command":"cargo test --locked --no-default-features --features desktop,media --bin orbitchat ringtone::tests","environment":"Arch Docker; final epoch-preserving controller, offscreen Slint and synthetic output","result":"PASS","source":"self-reported","artifact":".tmp/audio-012/ringtone-epoch-green.log","reason":"Exit0;1 test and isolated child passed, including preserving the stale UI epoch and refusing reauthentication after an unrelated callback"},
    {"platform":"Windows","kind":"automated","area":"client","command":"cargo test --locked --features desktop,media ringtone","environment":"Native Windows; parent final matrix pending","result":"NOT RUN","source":"self-reported","artifact":"none","reason":"This subtask used the assigned Linux container; parent owns combined platform validation"}
  ],
  "limitations": [
    "No physical speakers/headphones, subjective listening or OS device acceptance was performed.",
    "No hosted CI or production delivery was performed.",
    "Full-suite/Clippy and exact clean-commit Windows/Linux matrix remain with root; this is focused candidate evidence."
  ]
}
```

The shared cargo target is idle/released. No further source changes are pending in
this subtask; review corrections can be handled under the same assigned ownership.
