# Flint 0.2.28 release

Integration base `186d9c8` includes PR214: Windows native file drops now reach chat attachment drafts. Desktop client/helper/authority versions 0.2.28, Arch pkgrel20. Existing signing identities and Linux transition package are retained. Android remains 0.2.27.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "[\"cargo\", \"test\", \"--locked\", \"--manifest-path\", \"screenshare/Cargo.toml\", \"-p\", \"screenshare\", \"--bin\", \"screenshare\", \"drop\", \"--\", \"--nocapture\"]",
      "environment": "Local headless Windows x86_64; version 0.2.28",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:\\OrbitChat-cache\\reports\\flint-0.2.28\\windows-checks\\windows-drop-tests.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "Production build, native Qt drop test and packaging",
      "environment": "Pinned Qt6 builder",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none yet",
      "reason": "Release preparation; production build and publication follow this source commit."
    }
  ],
  "limitations": [
    "Three Windows drop regressions passed; actual Explorer/OLE drag is not tested.",
    "Production signing, packaging and publication pending at this preparation commit. Android remains 0.2.27."
  ]
}
```
