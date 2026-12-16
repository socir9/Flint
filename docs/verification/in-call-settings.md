## Summary

Keep the call connected when checking the microphone, previewing the incoming call card, changing audio quality or preparing an update. On Android, allow live input route reset and voice notes from the local microphone. Downloading an update during a call never authorizes a restart.

## Test Evidence

Base c042ad94. Local receipts are under /tmp/flint-incall-1216. Telemetry was disabled. The LiveKit fixture ran the ignored live_audio_settings_keep_the_same_room_and_mute test with two disposable participants. No physical input, host screen or host playback endpoint was used. Hosted CI NOT RUN at commit time.

```json
{
  "version": 1,
  "tests": [
    {"platform":"Linux","kind":"automated","area":"client","command":"cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --lib --bin screenshare --test settings_scroll --test android_microphone_state --no-fail-fast -- microphone audio::tests:: rtc::tests:: settings_wheel call_output","environment":"Headless Linux, 20 library tests and 5 client/UI tests. Three opt-in audio cases skipped here.","result":"PASS","source":"self-reported","artifact":"desktop.json"},
    {"platform":"Linux","kind":"automated","area":"client","command":"/home/blender/Downloads/screenshare/integration-work/flint-package-target/debug/build/screenshare/e21e1d0312204755/out/screenshare-e21e1d0312204755 --ignored saved_gain_applies_to_the_first_captured_samples synthetic_capture_applies_live_gain_and_mute","environment":"FFmpeg synthetic gain and mute, two opt-in tests from the LiveKit build","result":"PASS","source":"self-reported","artifact":"pcm.json"},
    {"platform":"Linux","kind":"automated","area":"visual","command":"cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --bin screenshare --test settings_scroll --test android_microphone_state --test call-feedback --no-fail-fast","environment":"Slint software renderer and fake JNI, 137 binary tests, 13 Android adapter tests, 6 UI tests","result":"PASS","source":"self-reported","artifact":"client-ui.json"},
    {"platform":"Linux","kind":"automated","area":"client","command":"cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --features synthetic-media-tests --bin screenshare -- chat::audio::tests:: backend::tests:: chat::tests::","environment":"Final microphone and chat checks with FFmpeg generated PCM and dummy SDL output","result":"PASS","source":"self-reported","artifact":"monitor.json"},
    {"platform":"Linux","kind":"automated","area":"visual","command":"cargo run --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --example updates-preview","environment":"Fake signed update helper, no profile access or actual restart","result":"PASS","source":"self-reported","artifact":"preview.json"},
    {"platform":"Linux","kind":"automated","area":"client","command":"cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --features synthetic-media-tests --lib --no-run","environment":"Linux, synthetic RTC test binary","result":"PASS","source":"self-reported","artifact":"live-dual-build.json"},
    {"platform":"Linux","kind":"automated","area":"integration","command":"bash /tmp/flint-incall-1216/live-dual.sh","environment":"Bubblewrap isolated network, disposable LiveKit 1.13.3 and two clients, generated microphone and screen tones","result":"PASS","source":"self-reported","artifact":"live-dual.json"},
    {"platform":"Linux","kind":"automated","area":"client","command":"bash /tmp/flint-incall-1216/android.sh","environment":"Android media bridge, JDK 17, Gradle 8.11.1 offline, :app:testReleaseUnitTest, 136 tests","result":"PASS","source":"self-reported","artifact":"android-tests.json"},
    {"platform":"Linux","kind":"automated","area":"client","command":"bash /tmp/flint-incall-1216/android.sh --tests dev.flint.ReplacementMediaOrderTest.changingAudioSettingsKeepsTheRoomAndDoesNotStartRecording","environment":"First additional routing test","result":"FAIL","source":"self-reported","artifact":"android-route.json","reason":"Test named a package-private recorder type. Updated the test fixture to derive the field type from the module."},
    {"platform":"Linux","kind":"automated","area":"client","command":"bash /tmp/flint-incall-1216/android.sh --tests dev.flint.ReplacementMediaOrderTest.changingAudioSettingsKeepsTheRoomAndDoesNotStartRecording","environment":"Android route reset and bitrate, mocked Room and WebRTC module, 1 test","result":"PASS","source":"self-reported","artifact":"android-route2.json"},
    {"platform":"Linux","kind":"automated","area":"client","command":"bash /tmp/flint-incall-1216/compose.sh","environment":"Android Compose client, JDK 17, Gradle 8.11.1 offline, :app:testDebugUnitTest, 45 tests","result":"PASS","source":"self-reported","artifact":"compose-tests.json"},
    {"platform":"Linux","kind":"automated","area":"client","command":"cargo check --offline --locked --manifest-path screenshare/android/Cargo.toml --target aarch64-linux-android --release --lib","environment":"Android arm64 Rust and Slint, NDK 27.2.12479018","result":"PASS","source":"self-reported","artifact":"arm-final.json"},
    {"platform":"Linux","kind":"automated","area":"client","command":"cargo test --locked --manifest-path screenshare/Cargo.toml -p screenshare --lib -- --ignored default_microphone_follows_owned_pulse_sources","environment":"Private PulseAudio fixture","result":"NOT RUN","source":"self-reported","artifact":"none","reason":"No private PulseAudio server with two configured sources."},
    {"platform":"Windows","kind":"automated","area":"client","command":"cargo test --locked --manifest-path screenshare/Cargo.toml -p screenshare --bin screenshare --test settings_scroll","environment":"Windows MSVC","result":"NOT RUN","source":"self-reported","artifact":"none","reason":"Linux workspace only."}
  ],
  "limitations": ["No physical Android phone, Windows host, Bluetooth headset or real app restart was exercised. The Android route test uses a mock audio device module. Recheck access to the internal Android sender and recorder when upgrading LiveKit or WebRTC."]
}
```

## Contract/coordination updates

Client only. No server, protocol, updater trust or packaging changes.

## Acceptance criteria and remaining limitations

The receiving client decoded screen audio at 64, 192 and 128 kbps settings. It also decoded the microphone when unmuted. The session identity and remote mute state stayed correct. Both preview buttons dismissed the preview without affecting the active call. Restart still requires a separate click outside the call.
