## Flint desktop 0.2.43

Move delivery and read indicators to the right of the bubble. Keep the read timestamp inline when space permits and reveal it on hover otherwise. Remove the extra receipt row and preserve history geometry when delivery changes. Highlight the row over selectable text and bubble padding without intercepting text selection.

## Test Evidence

Base 3c92918b plus the chat changes before version bump. The final Windows run passed 10 history tests and 12 hover and interaction tests. The earlier focused run is a subset. Covers both alignments, read time, stable media row height, text selection and copy.

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --test chat-hover --test chat-history-scale --no-fail-fast -- message_and_file_content_activate_the_whole_row desktop_selection_copies_message_text_in_conversation_order receipt_sits_beside_the_bubble last_photo_stays_reachable_after_preview_and_model_refresh",
      "environment": "Rust MSVC, Slint headless software renderer, fixture messages",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "red.log",
      "reason": "New regressions on unmodified chat UI. Hover and stable height assertions failed. The avatar fixture also needed more settling frames."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --test chat-hover --test chat-history-scale --no-fail-fast -- message_and_file_content_activate_the_whole_row desktop_selection_copies_message_text_in_conversation_order receipt_sits_beside_the_bubble last_photo_stays_reachable_after_preview_and_model_refresh",
      "environment": "Rust MSVC, Slint headless software renderer, fixture messages",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "green.log"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --test chat-hover --test chat-history-scale --no-fail-fast -- --test-threads=1",
      "environment": "Rust MSVC, Slint headless software renderer, fixture messages",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "chat-final.log"
    },
    {
      "platform": "Linux",
      "area": "client",
      "kind": "automated",
      "command": "cargo test --locked --manifest-path screenshare/Cargo.toml -p screenshare --test chat-hover --test chat-history-scale",
      "environment": "Arch Linux",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Focused suites ran on Windows. The separate Linux release gate follows merge."
    }
  ],
  "limitations": [
    "The opt-in history benchmark was skipped. No user desktop capture. Hosted Actions pending at submission."
  ]
}
```

## Contract and coordination

Desktop UI and version metadata only. No changes to the API, receipts protocol or Android client.
