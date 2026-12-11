## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "DISABLE_TELEMETRY=1 cargo test --offline --locked --manifest-path screenshare/Cargo.toml --test chat-hover",
      "environment": "Arch Linux x86_64 with an offline Cargo cache and a headless Slint software renderer",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "desktop-copy-line-breaks.json (local receipt, exit 0, two tests passed)"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "DISABLE_TELEMETRY=1 cargo test --offline --locked --manifest-path screenshare/Cargo.toml --test chat-hover",
      "environment": "Arch Linux x86_64 with the headless Slint software renderer",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "desktop-copy-line-breaks.json (same test invocation as the client check)"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --manifest-path screenshare/Cargo.toml --test chat-hover",
      "environment": "Windows desktop build environment",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "The local build and test environment was Arch Linux."
    }
  ],
  "limitations": [
    "The headless tests use a test clipboard and exercise cutoffs in both drag directions, the text highlight, and paste into the composer followed by Enter. No interactive desktop session was used."
  ]
}
```
