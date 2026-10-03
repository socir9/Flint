# Rust/Slint requirements map

Product requirements survive removal of a React/Electron implementation. Current status is based on the supplied sources and must be updated with executable evidence, not inferred from Rust compilation.

| Requirement | Classification at discovery | Tasks | Acceptance boundary |
| --- | --- | --- | --- |
| U01 avatar proportions | Missing actual image avatar in Slint | P2-01/P4-01 | Portrait/landscape/square pixels |
| U02 composer focus | Unverified in supplied UI | P2-02 | No stolen focus, first-key/draft/IME tests |
| U03 voice notes | Missing Rust implementation | P5-02/03 | Final file and second-client decode |
| U04 About/updates spacing | Missing native About | P2-03/P10-01 | Accurate Rust/Slint text/legal data |
| U05 sound | Missing native notification engine | P9-01 | Actual synthetic output, mute/DND/dedup |
| U06 neutral dark | Confirmed navy tokens in supplied UI | P1-01/02 | Neutral full UI, contrast, persistence before show |
| U07 previews | Missing native authorized preview | P4-01 | Private fetch, cache/decode bounds |
| U08 video attachment | Missing native end-to-end flow | P8-01/02 | Upload/second-client playback/seek/errors |
| U09 profile X | Unverified generic modal; no Rust profile | P2-01 | Escape/focus/long name/small window |
| U10 native audio player | Missing Rust player | P5-04 | Real engine playback state |
| U11 pins | TS API wiring only, Rust missing | P4-02 | Two-client canonical state/reveal |
| U12 RAM | No comparable Rust measurements | P10-03 | Windows/Linux same scenario, OS metrics |
| U13 24h clock | Missing explicit native preference | P2-03 | Persistent formatting, API timestamps unchanged |
| Linux emoji and picker | Unverified/missing | P9-03 | Actual glyphs, Escape/outside-click |
| Auth/realtime/chat | TypeScript partial; Rust missing | P3-01–04 | Real contract/session/reconnect/nonce |
| Roles/friends/moderation | TypeScript partial; Rust missing | P4-04 | Backend permission contract unchanged |
| Native devices/calls/capture | Partial TS Linux media; Rust missing | P5–7 | Two clients/synthetic signal/frames, per-OS execution |
| Windows + Arch AMD/Intel | No Rust packages at discovery | P10-02 | Native binaries/packages; hardware results separate |
| Secure updater | Electron reference remains | P10-01 | Signed manifest, trusted keys, hash/size/rollback |
| Legacy removal | Unsafe before native parity | P11-01/02 | Manifest and transferred acceptance requirements |

The referenced `obritchatfix(1).md` and earlier dated full prompt were not found in this checkout or current attachment directory. The explicit U01–U13 list in the supplied brief is authoritative until those files become available. No historical issue is automatically considered closed/fixed.

## First milestone evidence

- U06: neutral theme and preference behavior verified on the actual supplied UI; screenshot and GPU pixel evidence is in the migration report.
- U04: current Rust/Slint About and actual attribution widget verified.
- U02/U09: generic composer/modal behavior is verified in the real headless UI; IME/PTT, complete profile and image-avatar flows remain pending.
- U13: persistent preference and 24h/12h formatter verified; native chat timestamps in every view are not migrated yet.
- Windows/Arch: native GPU builds and Arch installed-package tests executed; AMD Windows hardware verified, Intel and Linux physical hardware not verified.
- U01/U03/U05/U07/U08/U10/U11/U12 and remaining app/session/media/updater requirements remain explicit migration work, not closed by compilation.
