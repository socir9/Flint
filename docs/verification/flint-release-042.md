## Summary

Flint desktop 0.2.42

```text
Wayland frames -> select by timestamp -> downscale single output -> encode
Windows audio sessions -> asynchronous discovery -> buffered stereo mix
Incoming chat -> accept and deduplicate -> sender and text preview
```

## Evidence

- The 144 Hz fixture with a half-second pause emitted 90 frames before the change and 60 after it. The final regression also checks 60 Hz with timestamp jitter.
- Late stereo delivery previously inserted silence. The mixer now preserves all expected pairs across 800 ticks.
- The focused suite passed 16 tests on Windows and 22 on Arch Linux, including a single notification for a repeated incoming event.

## Merge Danger

Reversible desktop change. Notifications can expose up to 240 message characters on shared displays. The mixer adds 10 ms of startup buffering. Retain the previous signed feed and packages for rollback.

## Contract/coordination updates

No server contract, database, Android release or signing identity changes.

## Acceptance criteria and remaining limitations

Local checks cover synthetic media and headless notification delivery. Confirm cursor smoothness and audio quality with physical devices separately.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --lib --bin screenshare -- wayland_direct:: screen_audio:: notifications_only_play",
      "environment": "Arch Linux container",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "linux-baseline.log",
      "reason": "Offline WebRTC cache missing. Reused the matching pinned archive from the existing release image."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --lib --bin screenshare -- wayland_direct:: screen_audio:: notifications_only_play",
      "environment": "Arch Linux container",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "linux-cache.log",
      "reason": "Both regression fixtures reproduced the gaps before the fix."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo run --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --example chat-preview",
      "environment": "Arch Linux container",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "linux-chat-preview.log",
      "reason": "The broader chat demo stopped at the edit menu before notifications. A focused headless event test covers delivery independently."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --lib --bin screenshare -- screen_audio:: audio_playback::tests::gain audio_playback::tests::stereo rtc::audio_metrics::tests notification_ notifications_only_play capture_sources:: wayland_direct:: rtc::capture_start_tests tail_append_keeps",
      "environment": "Arch Linux container",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "linux-final.log",
      "reason": "Two UI tests reported Fontconfig NoMatch. The same suite passed with the bundled font directory configured."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --lib --bin screenshare -- screen_audio:: audio_playback::tests::gain audio_playback::tests::stereo rtc::audio_metrics::tests notification_ notifications_only_play capture_sources:: wayland_direct:: rtc::capture_start_tests",
      "environment": "Arch Linux container",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "linux-fixed.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --lib --bin screenshare -- screen_audio:: audio_playback::tests::gain audio_playback::tests::stereo rtc::audio_metrics::tests notification_ notifications_only_play capture_sources:: wayland_direct:: rtc::capture_start_tests tail_append_keeps",
      "environment": "Arch Linux container with FONTCONFIG_FILE pointing to bundled UI fonts",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "linux-fonts.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --lib --bin screenshare -- loopback_delivery high_refresh_capture",
      "environment": "Arch Linux container",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "linux-repro.log",
      "reason": "Reproduced missing stereo samples and 90 frames instead of 60 with a 500 ms timestamp gap."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --lib --bin screenshare -- screen_audio:: audio_playback::tests::gain audio_playback::tests::stereo rtc::audio_metrics::tests notification_ notifications_only_play capture_sources:: wayland_direct:: rtc::capture_start_tests tail_append_keeps",
      "environment": "Windows MSVC",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "windows-final.log"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --lib --bin screenshare -- screen_audio:: audio_playback::tests::gain audio_playback::tests::stereo rtc::audio_metrics::tests notification_ notifications_only_play capture_sources:: wayland_direct:: rtc::capture_start_tests",
      "environment": "Windows MSVC",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "windows-fixed.log"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --lib --bin screenshare -- notification_ notifications_only_play",
      "environment": "Windows MSVC",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "windows-preview.log"
    }
  ],
  "limitations": [
    "Local synthetic fixtures on b19c8724 with this patch before the desktop metadata bump. No real Niri session, WASAPI device or cross-device listening test.",
    "The separate chat-preview demo failed at the edit menu. The notification delivery regression passed on both platforms.",
    "Hosted CI and signed package publication are separate from these local results."
  ]
}
```
