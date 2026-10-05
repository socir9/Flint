# Deferred legacy behavior contracts

The operator explicitly excluded these three behaviors from PR #121 release blockers on 2026-10-05:

- Manual microphone sensitivity/VAD: **POST-MERGE FEATURE**.
- Detailed RTC statistics: **POST-MERGE DIAGNOSTICS**.
- Notification content preview: **POST-MERGE OPTIONAL UX/PRIVACY FEATURE**.

`deferred-behaviors.json` preserves compact input/output vectors, the original test case names and source hashes from `51d4316ce283eb8902271f178ff0d11b48325e86`. It is a reference specification, not an executed Rust replacement or a native PASS. No React/Electron runtime or its dependency graph is retained for these behaviors. Follow-up issue links are recorded in `client/docs/verification/rust-deferred-parity.md`.

Native PTT, native device selection, actual PCM/video transport and content-free default notifications remain required and tested separately. Future implementation must use the existing Rust media architecture and deterministic owned fixtures; physical acceptance must be reported separately.
