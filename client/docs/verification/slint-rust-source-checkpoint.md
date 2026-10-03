# Supplied native source checkpoint — 2026-10-03

Original checkout `I:/orbi chat`, branch `fix/stabilization-99-103`,
HEAD `95a7abc2184f12f6413f8bedc932282295208bba`, is preserved. The source-only
checkpoint contains 49 allowlisted client files; `.codex`, `.vscode`, unrelated
`.tmp`, deleted evidence archives, credentials and account storage are excluded.
The actual native input is Slint + TypeScript, with no Cargo/Rust source.

The source-preservation commits retain the supplied native source versions in Git.
Subsequent Rust/theme changes happen in the isolated migration worktree. The
original `.slint` and README versions are staged directly from the checked source
checkpoint without temporarily replacing the active worktree files during a build.
This is source preservation evidence, not TypeScript/native functionality evidence.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "python client/native/scripts/check-checkpoint.py 'I:/orbi chat' 'I:/orbi chat/.tmp/slint-rust-checkpoint-20261003'",
      "environment": "Windows host, Python 3.10, source-only allowlist; no host GUI/media",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "I:/orbi chat/.tmp/slint-rust-checkpoint-20261003/source-manifest.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "Native TypeScript reference runtime tests: NOT RUN for the source-preservation commit",
      "environment": "No Linux execution required for this Windows filesystem preservation check",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none - reference functionality not retested",
      "reason": "This commit preserves input sources; it does not assert reference runtime parity or backend/media acceptance"
    }
  ],
  "limitations": [
    "This source checkpoint does not prove native functionality. The original dirty client/shared modifications remain in the original checkout and source-only checkpoint. Rust functionality and platform packages have separate evidence."
  ]
}
```
