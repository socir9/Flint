# PR #121 legacy CI and source coverage transfer

Current inventory source: `3c6a28b` plus the following bounded updater restart fix.
Full static job/command/file inventory is retained locally as
`client/native/artifacts/p9-20261004/d1-legacy-inventory.json` (26 jobs across the
client, integration and protected signing workflows; 111 legacy runtime files,
131 legacy test/baseline files, 11 TypeScript prototype files).

Local process evidence is authoritative. An old test PASS never proves a native
replacement. The latest P9 application checks and P10 updater checks are in
[rust-p9-p11.md](rust-p9-p11.md) and [rust-updater.md](rust-updater.md). Current
workspace coverage is 62 Rust tests per OS plus actual Slint/control/API/media and
owned Arch pacman fixtures. The final cleaned-source matrix passes twice per target at df91dd8; see [final local evidence](rust-final-local.md).

## Job inventory

Each row maps OLD JOB -> RUST/SLINT REPLACEMENT -> required coverage equivalence.
Only YES rows can be removed. Package-only jobs already removed in the preceding
phase remain recorded; this continuation does not pretend it removed them again.

| Legacy item                                                                                  | Requirement provided                                                   | Rust/Slint replacement / local test                                                                                                           | Status                                                                  | SAFE TO DELETE        |
| -------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------- | --------------------- |
| `windows-package` (already removed)                                                          | Windows deliverable + dependency closure                               | Rust ZIP, PE imports, notices; `package.py windows`, `verify-portable-runtime.py`                                                             | PASS (prior phase; current Windows Release also passed)                 | YES — already removed |
| `linux-package` (already removed)                                                            | Linux deliverable                                                      | Canonical Arch pacman; `verify-arch.sh`                                                                                                       | PASS in prior local native matrix; current Release refresh pending      | YES — already removed |
| `windows-installer` (already removed)                                                        | Extract/install/start/remove                                           | Rust fresh ZIP extraction, UI/media/helper start and owned-directory cleanup                                                                  | PASS (portable distribution; no NSIS claim)                             | YES — already removed |
| `linux-package-smoke` (already removed)                                                      | Installed Linux start/dependencies/uninstall                           | Native pacman install/start/ldd/uninstall                                                                                                     | PASS in prior native matrix; refreshed native fixture transactions pass | YES — already removed |
| `arch-package`                                                                               | pacman + native Wayland portal selection/cancel/failure                | Native pacman exists; installed portal equivalence is not established                                                                         | PARTIAL                                                                 | NO                    |
| `renderer-e2e`                                                                               | broad navigation/accessibility flows                                   | Slint UI/UX/fonts/DPI and live UI cover targeted P9; full original navigation/semantics suite is not transferred                              | PARTIAL                                                                 | NO                    |
| `electron-e2e`                                                                               | secure startup, profile exclusivity, lifecycle, notifications          | Rust endpoint/session/updater/tray/notification tests; process-wide profile exclusivity and all OS lifecycle cases lack native equivalence    | PARTIAL                                                                 | NO                    |
| `visual-two-account-linux`                                                                   | broad two-client GUI, authorization and media state                    | Native two-account API/RTC/live Slint UI; full moderation/order/negative GUI suite is not transferred                                         | PARTIAL                                                                 | NO                    |
| `visual-two-account-windows`                                                                 | same on Windows                                                        | Owned Windows native services and Slint UI; same uncovered cases                                                                              | PARTIAL                                                                 | NO                    |
| `linux-quality`                                                                              | contracts, security, UI/business logic, coverage                       | Cargo fmt/check/clippy/test, signed updater cases, native UI/UX; remaining role/PTT/device/draft-lifetime requirements still exist            | PARTIAL                                                                 | NO                    |
| `windows-quality`                                                                            | same on Windows                                                        | Native Windows checks; same uncovered cases                                                                                                   | PARTIAL                                                                 | NO                    |
| `windows-electron`                                                                           | single profile, IPC/navigation/security lifecycle                      | IPC/browser sandbox is implementation-specific; native profile exclusivity and complete lifecycle equivalence are absent                      | PARTIAL                                                                 | NO                    |
| `windows-media`                                                                              | synthetic device A/B switching, PTT and media UX                       | Real native fake-input playback/RTC PCM/video; device switching/PTT acceptance not equivalent                                                 | PARTIAL                                                                 | NO                    |
| `linux-media`                                                                                | synthetic PulseAudio device switching/PTT/media                        | Native synthetic pipelines/RTC; full switching/PTT reference cases remain                                                                     | PARTIAL                                                                 | NO                    |
| `linux-gpu`                                                                                  | optional real GPU/media evidence                                       | Native software Vulkan/offscreen tests; physical Linux GPU NOT RUN                                                                            | NOT RUN for equivalent hardware                                         | NO                    |
| `windows-machine-evidence`, `linux-machine-evidence`                                         | process/job/SHA/artifact provenance for retained jobs                  | Native evidence policy exists alongside retained references                                                                                   | Relevant security/evidence checks                                       | NO                    |
| `windows-required`, `linux-required`, `release-ready`                                        | aggregate required coverage                                            | Must keep native and any remaining required gap coverage                                                                                      | Relevant aggregate gates                                                | NO                    |
| `native-machine-evidence`                                                                    | native process and artifact proof                                      | Current native proof policy; upload quota stays separate from process result                                                                  | Canonical, not legacy                                                   | NO                    |
| Integration `compose-validation`                                                             | service configuration                                                  | Existing Compose validation                                                                                                                   | Required, unchanged                                                     | NO                    |
| Integration `real-stack-e2e`, `integration-evidence`                                         | nine real service/UI/security scenarios and publication separation     | Native API/RTC covers transport; kick/ban/timeout, slowmode/audit reasons, unread restoration and category order remain in reference coverage | PARTIAL                                                                 | NO                    |
| Signing `build-unsigned`, `sign-application`, `package-installer`, `sign-installer`          | trusted-ref provenance, isolated certificate handling and Authenticode | Native signed-update metadata is implemented; it is not Authenticode/release-signing equivalence                                              | NOT RUN; protected signing requirement retained                         | NO                    |
| Backend workflow/server tests/shared contracts/Compose/MinIO/LiveKit/ClamAV/deployment files | service/security contracts                                             | Not client legacy                                                                                                                             | Required, unchanged                                                     | NO                    |

## Source and tooling inventory

| Legacy item                                                                                                                                          | Requirement provided                                                     | Rust/Slint replacement                                                                  | Actual local test                                                                                                          | Status                                                            | SAFE TO DELETE                                    |
| ---------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------ | --------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------- | ------------------------------------------------- |
| `client/native/src/main.ts`, `presenter.ts`, `controller.ts`, `services.ts`                                                                          | executable, UI/controller, API/WS, send/retry/scope/lifecycle            | `rust/main.rs`, `presentation.rs`, `application.rs`, `network/*`                        | `cargo test --workspace --locked`, `--verify-ui`, `--verify-ux`, `--verify-api`, `--verify-live-ui`                        | PASS in scoped native evidence                                    | YES                                               |
| `client/native/src/config.ts`                                                                                                                        | explicit local endpoint and secure normal defaults                       | `rust/network/endpoints.rs`                                                             | native endpoint tests + real fixture API                                                                                   | PASS                                                              | YES                                               |
| `client/native/src/session.ts`                                                                                                                       | cookie path/refresh/rotation/clear/protected store interface             | `rust/network/{api,vault}.rs`                                                           | 7 `api-rust` tests, including refresh single-flight, cookie path, no mutation replay, restore and late/logout invalidation | PASS at same fixture boundary; physical keyring consumer separate | YES                                               |
| `client/native/src/calls.ts`, `media.ts`                                                                                                             | native media consent/cancel/lifetime and direct-call policy              | `rust/media/*`, `media_presentation.rs`, application generation gates                   | native synthetic decode/record/PCM tests, late-call test and actual two-account SFU assertions                             | PASS for required synthetic scope                                 | YES                                               |
| `client/native/src/files.ts`                                                                                                                         | bounded user-selected file handling, cancellation and upload             | Rust rfd/owned paths, bounded API download/upload and scope/epoch cancellation          | 6 `upload-retry` tests plus actual private upload/media UI tests                                                           | PASS at synthetic boundary; OS chooser NOT RUN                    | YES                                               |
| `client/native/src/test-exports.ts`                                                                                                                  | TypeScript test bundling only                                            | native Rust test binaries                                                               | Cargo workspace and native drivers                                                                                         | Obsolete implementation-only entry                                | YES                                               |
| `client/native/src/storage.ts` and its persisted-draft test                                                                                          | coalesced durable draft storage                                          | Rust has bounded account/scope drafts in memory; durable drafts are not equivalent      | Native scope/epoch tests do not prove restart persistence                                                                  | PARTIAL                                                           | NO — retain as a reference fixture, not a runtime |
| prototype `client/native/package*.json`, `tsconfig.json`, `scripts/{build,check-ui,smoke}.mjs` and prototype tests except theme/persisted-draft case | Node/Slint prototype build/runtime/tests                                 | Cargo/native build/UI/API/media                                                         | 61 workspace tests and native executable checks; storage reference must remain separately testable                         | Replacement exists for retired prototype runtime                  | YES after relocating retained storage reference   |
| prototype npm dependencies `slint-ui`, `@livekit/rtc-node`, `@napi-rs/keyring`, `tough-cookie`, `zod`, `esbuild` in native package                   | prototype runtime/bundling                                               | Slint/Rust, native LiveKit, keyring, reqwest cookies, typed serde models                | native build/runtime/API/media tests                                                                                       | No production dependency                                          | YES with prototype manifest removal               |
| `client/native/tests/theme-contract.test.mjs`                                                                                                        | native neutral theme/contrast/semantic tokens                            | Already tests canonical Slint source                                                    | 3 Node assertions called by native driver                                                                                  | Canonical development test; not application JS                    | NO                                                |
| `client/src/{main,preload,renderer,shared}`                                                                                                          | reference application and remaining security/service test implementation | Canonical runtime is Rust, but the remaining required reference suites import this tree | retained Integration/moderation/profile/device/permission tests                                                            | PARTIAL coverage transfer                                         | NO                                                |
| `client/tests/{unit,components,accessibility,security,e2e}` and Playwright configs                                                                   | remaining behavioral/security requirements                               | Targeted native suites exist; uncovered cases listed above remain                       | native reports + unchanged reference fixtures                                                                              | PARTIAL                                                           | NO                                                |
| `client/tests/e2e/visual/baselines` and local historical artifacts                                                                                   | historical visual evidence                                               | New native images are separate                                                          | before/after native PNGs opened at three sizes                                                                             | Preserve history; no blind baseline updates                       | NO                                                |
| Electron packaging/build/signing scripts and `client/Dockerfile*`                                                                                    | reference gates, integration and protected signing                       | Native packaging is canonical; these remain referenced by NO rows                       | static dependency inventory                                                                                                | Still required by retained reference suites                       | NO                                                |
| parent `client/package*.json` npm dependencies                                                                                                       | reference tests and development/Compose/evidence tools                   | Cargo replaces production runtime; it does not replace the remaining reference harness  | static imports/workflow inventory                                                                                          | Retained harness dependencies                                     | NO                                                |

The source map distinguishes obsolete runtime entry points from still-unreplaced
requirements. It does not claim persistent drafts, profile exclusivity, complete
moderation UI, PTT/device switching or installed Wayland portal acceptance are
finished by rendering screenshots. These gaps are not silently removed from CI.
No backend/Compose/API/security requirement or historical artifact is discarded.

## Execution status

The eligible TypeScript prototype runtime/tooling was removed after the source map
was committed. `storage.ts` was relocated unchanged to
`client/tests/fixtures/native-legacy-preferences.ts`; the new
`client/tests/unit/native-legacy-storage.test.ts` preserves coalescing, no premature
write and restart persistence. It exited 0 under the existing legacy Vitest harness.
The retained fixture is explicitly not Rust acceptance.

`client/native/artifacts/p9-20261004/e1-removed-prototype.json` lists every removed
tracked file. The native theme test and all Rust/UI/assets/packaging/service/evidence
scripts remain. No ignored node_modules, dist, screenshots, packages, volumes or
historical artifacts were deleted. Remaining NO rows and all backend/integration/
signing/security gates remain in place. Final Windows/Arch/Integration matrices passed twice at df91dd8; see rust-final-local.md.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "node node_modules/vitest/vitest.mjs run tests/unit/native-legacy-storage.test.ts",
      "environment": "Local existing legacy client test harness; owned temporary storage only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/e1-retained-storage.log",
      "reason": "Retained storage requirement passed before removing prototype runtime/tooling; this is not a Rust persistence claim."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "node --test client/native/tests/theme-contract.test.mjs client/scripts/workflow-contract.test.mjs client/scripts/windows-services.test.mjs",
      "environment": "Local Node development tooling, no application runtime or host UI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/e1-contracts.log",
      "reason": "24 native-theme/workflow/service-driver assertions passed after cleanup."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "python client/native/artifacts/p9-20261004/f-final-networkfix.py arch 1; python client/native/artifacts/p9-20261004/f-final-networkfix.py arch 2; python client/native/artifacts/p9-20261004/f-final-networkfix.py integration 1; python client/native/artifacts/p9-20261004/f-final-networkfix.py integration 2",
      "environment": "Owned local Arch Docker and service fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/final-20261005-networkfix/summary.json",
      "reason": "Post-cleanup Arch and Integration passed twice on df91dd8; final report also records Windows twice."
    }
  ],
  "limitations": [
    "Remaining NO rows retain their code/test/security gates.",
    "No historical artifacts, backend files or production resources were removed.",
    "Final Windows/Arch/Integration matrices passed twice; physical/NO coverage rows remain explicitly unverified.",
    "HOSTED_CI is not used for validation."
  ]
}
```
