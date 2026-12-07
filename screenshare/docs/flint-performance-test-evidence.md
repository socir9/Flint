## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"--lib\", \"--test\", \"chat-history-scroll\", \"--test\", \"chat-hover\", \"--test\", \"emoji-rendering\", \"--test\", \"settings_scroll\", \"--test\", \"call-feedback\", \"--\", \"--test-threads=1\", \"--skip\", \"network::api\", \"--skip\", \"backend::tests\"]",
      "environment": "Arch Linux, offscreen Slint, FFmpeg, cached WebRTC SDK",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Local process receipt",
      "exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"chat::media::tests::thumbnails_follow_in_place_attachment_changes\", \"--\", \"--exact\"]",
      "environment": "Arch Linux, offscreen Slint, FFmpeg, cached WebRTC SDK",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Local process receipt",
      "exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "Windows client checks",
      "environment": "Local verification",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Windows toolchain unavailable"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "Loopback API tests in the desktop suite",
      "environment": "Arch Linux, sandbox",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "Local process receipt",
      "reason": "The sandbox denied TCP listener creation"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --bin screenshare --test chat-history-scroll --test chat-hover --test settings_scroll --test live_volume -- --test-threads=1 --skip backend::tests",
      "environment": "Arch Linux, offscreen Slint, FFmpeg and cached WebRTC SDK",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "68 focused checks, including simulated 144 Hz scroll"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo build --offline --locked --release --manifest-path screenshare/Cargo.toml -p screenshare -p orbitchat-update",
      "environment": "Arch Linux, offscreen Slint, FFmpeg and cached WebRTC SDK",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Optimized Linux desktop and updater binaries"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "python verify-arch.py (local verification script) /tmp/flint-smooth-playback/packages/flint-chat-0.2.25-30-x86_64.pkg.tar.zst /home/blender/Downloads/screenshare/integration-work/flint-package-target/release /home/blender/Downloads/screenshare/flint-chat-0.2.25-30-x86_64.pkg.tar.zst",
      "environment": "Arch Linux, offscreen Slint, FFmpeg and cached WebRTC SDK",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "flint-chat-0.2.25-30-x86_64.pkg.tar.zst"
    }
  ],
  "limitations": [
    "Android Slint layout and host media type check passed. Native APK and device tests were not run.",
    "Full-app RAM and FPS were not measured.",
    "The 144 Hz animation clock was simulated. Physical display cadence, speaker playback, and whole-app memory remain unmeasured."
  ]
}
```
