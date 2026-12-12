## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "DISABLE_TELEMETRY=1 gradle -p screenshare/android/kotlin --offline --no-daemon --max-workers=3 :app:testDebugUnitTest :app:assembleDebug",
      "environment": "Arch Linux x86_64, JDK 17, Gradle 8.11.1, SDK 35",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "android-tests.json (local process receipt)"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "DISABLE_TELEMETRY=1 cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --bin screenshare clipboard_",
      "environment": "Arch Linux x86_64, headless software renderer",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "photo-clipboard.json (local process receipt)"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "DISABLE_TELEMETRY=1 cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --test chat-history-scale --test chat-hover --test chat-history-scroll --no-fail-fast",
      "environment": "Arch Linux x86_64, headless software renderer",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "photo-final.json (local process receipt)"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --manifest-path screenshare/Cargo.toml --test chat-hover --test chat-history-scale --test chat-history-scroll",
      "environment": "Windows desktop",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Linux host only."
    }
  ],
  "limitations": [
    "The initial portrait regression exposed a 14px measurement mismatch. The corrected test checks the rendered preview at the bottom of the chat. The opt-in history benchmark was skipped.",
    "Synthetic clipboard and pointer events were used. Live desktop clipboard providers and physical Android gestures were not tested. Hosted CI pending at publication."
  ]
}
```
