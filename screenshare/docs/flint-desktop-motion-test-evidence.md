## Summary

- Add current-chat search, Shared Items tabs, and on-demand media thumbnails.
- Stream and verify chat attachments with fewer requests, prioritize nearby preloads, and reclaim the empty composer space.
- Add short desktop transitions for controls, pages, dialogs, media, theme changes, and responsive layouts.

## Integration status

This branch preserves the locally tested Flint snapshot and targets `integration`. Existing conflicts with newer upstream client changes require reconciliation before a merge.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"--bin\", \"screenshare\", \"--test\", \"gui_zip_ui\", \"--test\", \"chat-history-scroll\", \"--\", \"--test-threads=1\", \"--skip\", \"backend::tests\"]",
      "environment": "Arch Linux x86_64, cached WebRTC SDK, headless Slint for GUI tests",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Shared Items thumbnails and chat regressions",
      "exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"--lib\", \"chat_cache_uses_one_request_and_verifies_modern_and_legacy_downloads\"]",
      "environment": "Arch Linux x86_64, cached WebRTC SDK, headless Slint for GUI tests",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Single-request attachment cache, fallback, and corruption checks",
      "exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"--test\", \"chat-history-scroll\", \"attachment_preload_tracks_the_viewport\", \"--\", \"--test-threads=1\"]",
      "environment": "Arch Linux x86_64, cached WebRTC SDK, headless Slint for GUI tests",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Attachment viewport preloading",
      "exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"--test\", \"chat-history-scroll\", \"--test\", \"chat-hover\", \"--test\", \"gui_zip_ui\", \"--\", \"--test-threads=1\"]",
      "environment": "Arch Linux x86_64, cached WebRTC SDK, headless Slint for GUI tests",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Compact composer and scroll anchoring",
      "exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"--test\", \"settings_scroll\", \"--\", \"--test-threads=1\"]",
      "environment": "Arch Linux x86_64, cached WebRTC SDK, headless Slint for GUI tests",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Simulated 144 Hz wheel scroll and interruptible palette",
      "exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"python\", \"/tmp/flint-motion/verify-arch.py\", \"/tmp/flint-motion/packages/flint-chat-0.2.25-37-x86_64.pkg.tar.zst\", \"/home/blender/Downloads/screenshare/integration-work/flint-package-target/release\", \"/home/blender/Downloads/screenshare/flint-chat-0.2.25-37-x86_64.pkg.tar.zst\"]",
      "environment": "Arch Linux x86_64, cached WebRTC SDK, headless Slint for GUI tests",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Arch package metadata and payload verification",
      "exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "NOT RUN \u2014 Cargo desktop client and layout tests",
      "environment": "Windows desktop runner",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "This session used an Arch Linux test environment."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--offline\", \"--locked\", \"--no-fail-fast\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--features\", \"synthetic-media-tests\", \"--test\", \"settings_scroll\", \"--test\", \"chat-history-scroll\", \"--test\", \"chat-hover\", \"--test\", \"ui_layout\", \"--test\", \"gui_zip_ui\", \"--\", \"--test-threads=1\"]",
      "environment": "Arch Linux x86_64, offscreen Slint",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "Earlier motion regression run",
      "reason": "The full-frame scroll assertion also measured other animations. The follow-up final-scroll run measures the actual scroll offset and passed. History, hover, GUI fixtures and layout passed in this run."
    }
  ],
  "limitations": [
    "Evidence covers the local snapshot. Hosted CI and a reconciled integration tree are separate verification steps.",
    "The 144 Hz check uses a simulated clock. Live screen sharing and Android were not profiled in this session."
  ]
}
```

## Contract/coordination updates

The attachment fast path uses the existing authenticated content endpoint and its SHA-256 ETag.
