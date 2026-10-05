# PR #121 final migration readiness

LOCAL_VALIDATION: required native development proof PASS on Windows and Arch;
final repeated clean-SHA package matrix **NOT RUN yet**.
HOSTED_CI: **NOT USED FOR VALIDATION**. PR #121 remains draft; no merge/production.

Continuation base: `51d4316ce283eb8902271f178ff0d11b48325e86`. The new saved code
and cleanup must be committed and tested twice per Windows/Arch/Integration;
prior SHA results are historical.

## Required coverage and retirement

Persistent drafts are per-account/conversation, bounded to 8 accounts × 100 scopes × 4000
Unicode characters, atomically saved with safe unique corruption quarantine.
Text/backups are plaintext at rest; they are never sent in typing/logs/telemetry.
Profile locking is OS-held; preferences have immutable account destinations.
Scoped commands/epochs reject stale results; account changes clear private UI/media.

Existing admin APIs cover roles/hierarchy/capabilities, named member-role pickers,
channel/category/order/slowmode, timeout/kick/ban/unban/moderator deletion and
protected reasons. Canonical live/resync panel reload preserves unsaved fields and
filters. Hidden history/load/resync leaves unread intact until the view is visible.
Native focused PTT uses physical keys and exact modifiers, rejects repeat/synthetic
activation and releases on emoji/editor/modal/focus/logout/call transitions.
Native device switching uses existing SDK live-switch methods; synthetic call/
camera failures/generations/gate cleanup are tested, physical switching is NOT RUN.

[Exact417-entry retirement map](rust-legacy-inventory-final.csv) and
[job replacements](rust-ci-legacy-map.md):259 obsolete physical files removed;
18 CI sections replaced;60 historical golden PNGs and3 shared generated types relocated
with byte verification. Preserve backend/server/contracts/Compose/deployments,
MinIO/LiveKit, relevant fixture/security/proof tooling and historical artifacts.
The minimal npm manifest is developer tooling; the canonical runtime is Rust/Slint.
Final package namespace/dependency/start audits still run on the final SHA.

Only [VAD#122](https://github.com/socir9/OrbitChat/issues/122),
[RTCdiagnostics#123](https://github.com/socir9/OrbitChat/issues/123) and
[contentpreview#124](https://github.com/socir9/OrbitChat/issues/124) are expressly
deferred. Compact original names/hashes/vectors remain under
`native/tests/reference`; they do not represent native PASS.

## Final source matrix and visuals

The local driver `native/scripts/run-local-matrix.py` requires a clean commit,
preserves each run and previous packages, and records exact source SHA/process
exits. Planned final series: `native/artifacts/final-readiness-20261005/`.
Every platform and Integration will run twice. Final visual capture/opening covers
11 views at 800×600, 1280×800 and 1920×1080. Ten development minimum-size PNGs were opened;
no blocking layout issue observed. This is not final visual acceptance.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo fmt --all -- --check; cargo check --workspace --locked; cargo test --workspace --locked; cargo clippy --workspace --all-targets --all-features --locked -- -D warnings",
      "environment": "Local Windows Rust/MSVC/private GStreamer or owned Arch/Docker; continuation based on51d4316; development tree, no physical sources",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/readiness-review-green-20261005.json",
      "reason": "90 distinct workspace tests and strict Clippy exited0. Separate ignored lifecycle cases are required by the owned media runner."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "scripts/native-cargo.ps1 -CommandArguments target/debug/orbitchat.exe --verify-ptt",
      "environment": "Local Windows Rust/MSVC/private GStreamer or owned Arch/Docker; continuation based on51d4316; development tree, no physical sources",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/readiness-ptt-synthetic-green-20261005.log",
      "reason": "Actual headless physical-key adapter: Space/F1–F12/modified digits, repeats/synthetic focus vetoes and unsafe-transition release; exit0."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "ORBITCHAT_NATIVE_PROFILE=debug ORBITCHAT_NATIVE_VERIFY=ui scripts/verify-windows-api.ps1",
      "environment": "Local Windows Rust/MSVC/private GStreamer or owned Arch/Docker; continuation based on51d4316; development tree, no physical sources",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/readiness-ui-audit-target-fixed-20261005.log",
      "reason": "Owned Slint/profile-DM/draft/unread/roles/bans/audit and second native WebSocket refresh/revocation exited0."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "ORBITCHAT_NATIVE_PROFILE=debug ORBITCHAT_NATIVE_VERIFY=all scripts/verify-windows-api.ps1",
      "environment": "Local Windows Rust/MSVC/private GStreamer or owned Arch/Docker; continuation based on51d4316; development tree, no physical sources",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/native-admin-media-complete-windows-20261005.log",
      "reason": "Executed actual API/media and both owned SFU lifecycle cases. Later review regressions and fixture corrections passed separately; final combined clean-SHA repetition remains required."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "Controlled Arch cargo fmt/check/test/clippy/build debug; --verify-ui; --verify-ux; --verify-ptt; --verify-fonts",
      "environment": "Local Windows Rust/MSVC/private GStreamer or owned Arch/Docker; continuation based on51d4316; development tree, no physical sources",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/readiness-linux-debug-20261005-1943.log",
      "reason": "All 9 commands exited0;90 distinct workspace cases, latest reviewed source. Process JSON is adjacent."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "ORBITCHAT_NATIVE_TARGET_VOLUME=orbitchat-rust-ci-target-pr121-20261004 ORBITCHAT_NATIVE_CARGO_VOLUME=orbitchat-rust-ci-cargo-pr121-20261004 python client/native/scripts/verify-ci-backend.py --profile debug",
      "environment": "Local Windows Rust/MSVC/private GStreamer or owned Arch/Docker; continuation based on51d4316; development tree, no physical sources",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/readiness-linux-owned-backend-debug-20261005-1943.log",
      "reason": "Actual API/Slint/WS/private playback/SFU2 exited0;153600 nonzero PCM samples/61 distinct frames;93.89s."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "Native workflow/signing/fixture/proof Node tests; native repack/runtime/network/sanitizer Python tests",
      "environment": "Local Windows Rust/MSVC/private GStreamer or owned Arch/Docker; continuation based on51d4316; development tree, no physical sources",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/retirement-tooling-windows-20261005-1943.log",
      "reason": "51 Node cases and13 Python tests exited0; actual signing certificate not used."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "Native tooling Node/Python tests and shared generator in private tool volume",
      "environment": "Local Windows Rust/MSVC/private GStreamer or owned Arch/Docker; continuation based on51d4316; development tree, no physical sources",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/retirement-tooling-linux-20261005-1943.log",
      "reason": "46 Node PASS / 5 explicit Windows-only SKIP;13 Python PASS; shared generated contracts current."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "Independent review regressions and diagnostic owned Slint reruns",
      "environment": "Local Windows Rust/MSVC/private GStreamer or owned Arch/Docker; continuation based on51d4316; development tree, no physical sources",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client/native/artifacts/readiness-review-actor-behavior-red-20261005.log; readiness-ptt-synthetic-red-20261005.log; readiness-ui-diagnostic-20261005.log",
      "reason": "Preserved expectedRED and runtime failures: scope/read-state/moderation/PTT defects then repaired; two UI waits targeted wrong event/member in fixtures, corrected without weakening backend rules or timeout."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "Final clean-SHA matrix twice per platform and Integration twice",
      "environment": "Local Windows Rust/MSVC/private GStreamer or owned Arch/Docker; continuation based on51d4316; development tree, no physical sources",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none — final source commit and six run-local-matrix.py invocations pending",
      "reason": "Development PASS is not final source-SHA acceptance."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "Final clean-SHA matrix twice per platform and Integration twice",
      "environment": "Local Windows Rust/MSVC/private GStreamer or owned Arch/Docker; continuation based on51d4316; development tree, no physical sources",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none — final source commit and six run-local-matrix.py invocations pending",
      "reason": "Development PASS is not final source-SHA acceptance."
    }
  ],
  "limitations": [
    "Final clean-source six-run evidence, packages and33opened final PNGs are pending.",
    "Physical microphone/output/camera, real screen readers/IME, Intel/LinuxGPU and hostWaylandportal acceptance NOTRUN.",
    "Signed release/PFX identity and external branch protection/environment settings NOTVERIFIED. HostedCI not used.",
    "Manual sensitivity/VAD#122, detailedRTCdiagnostics#123 andcontentpreview#124 explicitlydeferred, not blockers."
  ]
}
```
