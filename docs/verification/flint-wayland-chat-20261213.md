## Summary

Cap the combined Wayland stream after FFmpeg stacks outputs with different refresh rates. Look up message IDs directly in the desktop chat adapter to avoid cloning a conversation when checking for duplicates or an active edit.

Update the Arch packaging fixture to check the release from PKGBUILD. Verify the seek request independently of the position later reported by the player.

## Acceptance criteria and remaining limitations

Based on integration `3c92918`. The combined 144 Hz and 60 Hz fixture produced 108 frames before the fix and 60 afterwards. The regression covers a timestamp gap as well as both single outputs. The chat lookup regression checks conversation scope and deletion.

The Linux Rust workspace passed 463 tests with 22 opt-in tests ignored in the default invocation. Packaging scripts passed 31 tests and skipped one Windows-only check. Both commands exited 0.

Additional isolated video checks passed for H.264 and AV1. Forced HEVC failed because the runtime lacks a sender. The application successfully fell back to H.264, stopped FFmpeg and restarted in AV1 with virtual audio devices.

## Contract/coordination updates

No API, storage, release version or deployment changes.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --offline --locked --manifest-path screenshare/Cargo.toml --workspace --lib --bins --tests --no-fail-fast -- --test-threads=3",
      "environment": "Arch Linux x86_64, Rust 1.100.1, headless test profile",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-wayland-chat-20261213.md"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "python -m unittest discover -s screenshare/scripts -v",
      "environment": "Arch Linux x86_64, Python 3.14, synthetic packaging fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-wayland-chat-20261213.md"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "ORBITCHAT_TEST_CODEC=h264 ORBITCHAT_TEST_FPS=60 unshare -Urn python /tmp/orbit-1213/video.py",
      "environment": "Arch Linux, isolated LiveKit, local test harness, synthetic 1080p video",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-wayland-chat-20261213.md"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "ORBITCHAT_TEST_CODEC=av1 ORBITCHAT_TEST_FPS=60 unshare -Urn python /tmp/orbit-1213/video.py",
      "environment": "Arch Linux, isolated LiveKit, local test harness, synthetic 1080p video",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-wayland-chat-20261213.md"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "ORBITCHAT_TEST_CODEC=hevc ORBITCHAT_TEST_FPS=60 unshare -Urn python /tmp/orbit-1213/video.py",
      "environment": "Arch Linux, isolated LiveKit, local test harness",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/flint-wayland-chat-20261213.md",
      "reason": "WebRTC did not advertise an HEVC sender. The forced-codec test stopped before publication."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "ORBITCHAT_TEST_FPS=60 python /tmp/orbit-1213/fallback_audio.py",
      "environment": "Arch Linux, isolated LiveKit, private PulseAudio, synthetic-media-tests, 320x180",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/flint-wayland-chat-20261213.md"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --manifest-path screenshare/Cargo.toml --workspace --lib --bins --tests",
      "environment": "Windows desktop",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Only a Linux host was available."
    }
  ],
  "limitations": [
    "Local evidence only. Hosted CI was not run locally. The temporary LiveKit harnesses are local wrappers around tests/native-video.rs.",
    "The first sandboxed run blocked loopback sockets. A launcher fixture also reported Text file busy once. The full rerun passed.",
    "No physical displays, host audio devices, GPU encoder, Windows installer or containerized backend integration suite were exercised."
  ]
}
```
