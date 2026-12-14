## Summary

Show the reader's avatar or an accented check without a read timestamp on desktop and Android. Keep the message send time and an accessible description. Prepare updater version 0.2.48.

## Test Evidence

Base 26989d94. The desktop regression checks both alignments and hover. CI had not run when this report was prepared.

```json
{
  "version": 1,
  "tests": [
    {"platform":"Windows","kind":"automated","area":"visual","command":"cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --test chat-hover -- receipt_sits_beside_the_bubble --exact","environment":"Windows MSVC, headless Slint software renderer","result":"PASS","source":"self-reported","artifact":"E:/Temp/flint-read-048/checks/receipt-windows.json"},
    {"platform":"Linux","kind":"automated","area":"visual","command":"cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p screenshare --test chat-hover -- receipt_sits_beside_the_bubble --exact","environment":"Arch Linux","result":"NOT RUN","source":"self-reported","artifact":"none","reason":"The shared Slint regression ran on Windows. Linux release verification follows the merge."}
  ],
  "limitations": ["Android release compilation and signing follow the merge. No physical device or live conversation was exercised."]
}
```

## Contract/coordination updates

No protocol, backend or trust changes.

## Acceptance criteria and remaining limitations

Only the icon appears beside the message, including on hover. Retain the previous desktop and Android manifests for rollback.
