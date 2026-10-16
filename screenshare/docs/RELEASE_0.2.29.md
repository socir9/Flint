# Flint0.2.29 release

Integration base7bd9e65 includes merged PR216: Android drawer gestures, media/file picker, narrow layouts and bounded preview/scroll work. Correct the broken shared picker closure/registration from that merge. Native client/helper/authority0.2.29, Arch pkgrel21; Android0.2.29/code20229. Existing signing identities and rollback retained.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"chat::tests::\", \"--\", \"--nocapture\"]",
      "environment": "Local headless Windows; shared picker closure corrected",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.29\\windows-checks\\pr216-fixed-chat.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "Production build, native Qt drop and shared chat tests",
      "environment": "Pinned Qt6 builder",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none yet",
      "reason": "Production release follows this source preparation commit."
    }
  ],
  "limitations": [
    "Initial PR216 source had mismatched closing delimiters in chat attachment picker; parser FAIL receipt/log retained. The corrected shared handler passed20 chat tests.",
    "Native and Android builds/signing/publication pending at this preparation commit. No actual host GUI/capture or phone interaction."
  ]
}
```
