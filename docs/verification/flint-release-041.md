## Flint desktop 0.2.41

- Read named Wayland outputs on compatible compositors when IPC discovery returns no monitors. Include wf-recorder in Arch updater dependencies.
- Avoid duplicate frames after recorder timestamp gaps, unnecessary GPU encoder restarts and redundant copies. Pace RGBA conversion against the desktop consumer.
- Stabilize screen audio pacing on Linux and Windows and buffer partial stereo blocks.
- Expire transient desktop notices after five seconds, preserving newer messages and active sharing indicators.
- Desktop metadata advances from 0.2.39 on integration and 0.2.40 in the public channel. Android remains at 0.2.39. No API or infrastructure change.

## Test Evidence

Local checks before version bump on e794bb5a plus the fixes. The focused suites passed 24 distinct Windows and 25 distinct Linux test names across the successful runs. Two additional AV1 1080p60 loopback trials measured 59.9 and 60.0 FPS at the receiver over the last 10 seconds. Startup dropped frames. Synthetic audio scheduling test and two-output Wayland fixture passed.

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --offline --manifest-path screenshare/Cargo.toml -p screenshare --lib --bin screenshare --test settings_scroll -- capture_sources:: screen_audio:: gpu_encoder::tests rtc::color_frame_tests rtc::capture_start_tests rtc::portrait_frame_tests rtc::review_error_tests rtc::issue167_audio_tests rtc::video_delivery devices::tests:: stream_errors_expire settings_wheel_speed call_output_test_button",
      "environment": "MSVC, synthetic sources only",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "stream-check.log",
      "reason": "Preview buffer mutability compile failure, corrected."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --offline --manifest-path screenshare/Cargo.toml -p screenshare --lib --bin screenshare --test settings_scroll -- capture_sources:: screen_audio:: gpu_encoder::tests rtc::color_frame_tests rtc::capture_start_tests rtc::portrait_frame_tests rtc::review_error_tests rtc::issue167_audio_tests rtc::video_delivery devices::tests:: stream_errors_expire settings_wheel_speed call_output_test_button",
      "environment": "MSVC, synthetic sources only",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "stream-check2.log",
      "reason": "Expiry timer did not restart on a different message, fixed."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --offline --manifest-path screenshare/Cargo.toml -p screenshare --lib --bin screenshare --test settings_scroll -- capture_sources:: screen_audio:: gpu_encoder::tests rtc::color_frame_tests rtc::capture_start_tests rtc::portrait_frame_tests rtc::review_error_tests rtc::issue167_audio_tests rtc::video_delivery devices::tests:: stream_errors_expire settings_wheel_speed call_output_test_button",
      "environment": "MSVC, synthetic sources only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "stream-check3.log"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --offline --manifest-path screenshare/Cargo.toml -p screenshare --lib -- capture_sources:: screen_audio:: gpu_encoder::tests rtc::color_frame_tests rtc::capture_start_tests rtc::portrait_frame_tests rtc::review_error_tests rtc::issue167_audio_tests rtc::video_delivery",
      "environment": "MSVC, synthetic sources only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "stream-final.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --lib -- capture_sources:: wayland_outputs:: wayland_direct:: screen_audio:: gpu_encoder::tests rtc::color_frame_tests rtc::capture_start_tests rtc::portrait_frame_tests rtc::review_error_tests rtc::issue167_audio_tests rtc::video_delivery",
      "environment": "Arch Linux container, headless",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "linux-media.log",
      "reason": "Isolated build required cached WebRTC."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --lib --test settings_scroll -- stream_errors_expire call_output_test_button settings_wheel_speed capture_sources:: wayland_outputs:: wayland_direct:: screen_audio:: gpu_encoder::tests rtc::color_frame_tests rtc::capture_start_tests rtc::portrait_frame_tests rtc::review_error_tests rtc::issue167_audio_tests rtc::video_delivery",
      "environment": "Arch Linux container, headless",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "linux-media2.log",
      "reason": "Fontconfig had no fonts. Rerun with the bundled Flint fonts."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --lib --test settings_scroll -- stream_errors_expire call_output_test_button settings_wheel_speed capture_sources:: wayland_outputs:: wayland_direct:: screen_audio:: gpu_encoder::tests rtc::color_frame_tests rtc::capture_start_tests rtc::portrait_frame_tests rtc::review_error_tests rtc::issue167_audio_tests rtc::video_delivery",
      "environment": "Arch Linux container, headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "linux-media3.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --lib -- capture_sources:: wayland_outputs:: wayland_direct:: screen_audio:: gpu_encoder::tests rtc::color_frame_tests rtc::capture_start_tests rtc::portrait_frame_tests rtc::review_error_tests rtc::issue167_audio_tests rtc::video_delivery",
      "environment": "Arch Linux container, headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "linux-final.log"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --features synthetic-media-tests --lib unsubscribing_previous_track_keeps_replacement_video -- --ignored",
      "environment": "MSVC, synthetic sources only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "live-video.log"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --features synthetic-media-tests --lib gpu_encoder::tests::hardware_frames_reach_a_real_receiver -- --ignored --nocapture",
      "environment": "MSVC, synthetic sources only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "gpu-after.log"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --features synthetic-media-tests --lib gpu_encoder::tests::hardware_frames_reach_a_real_receiver -- --ignored --nocapture",
      "environment": "MSVC, synthetic sources only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "gpu-repeat.log"
    }
  ],
  "limitations": [
    "No physical Niri session, host microphone or real desktop capture. Full client CPU reduction and field performance remain unverified.",
    "Earlier AV1 trials showed intermittent decoder errors. Final synthetic samples do not guarantee loss-free playback.",
    "Hosted checks pending at PR authoring. Release packaging and HTTPS readback after merge."
  ]
}
```
