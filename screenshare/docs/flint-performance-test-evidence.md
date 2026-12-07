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
    }
  ],
  "limitations": [
    "Android Slint layout and host media type check passed. Native APK and device tests were not run.",
    "Full-app RAM and FPS were not measured."
  ]
}
```
