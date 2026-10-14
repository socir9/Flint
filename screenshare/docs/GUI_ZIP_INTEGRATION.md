# Flint GUI ZIP integration — 2026-10-14

Reference: user-supplied `G:\pobrane\flint-gui.zip`, extracted outside Git.
The alternate `I:\flint-reference\flint-gui.zip` does not exist. ZIP SHA256:
`927cfde76d3fb87fdad776161845ecac5c894d8d8646174817abe38b205fb19e`.
All 595 SOURCE-MANIFEST entries were verified before source inspection; no ZIP
scripts or historical patches were executed. Base integration:
`bd83bf6ac9235f5e2101e4ee6c0a185cd8de4ad5` (Flint 0.2.21).

The starting checkout on `release/flint-updater-0.2.5` contains 394 uncommitted
deletions. It was left intact. A fresh worktree at `I:\flint-gui-integration`
uses `feat/flint-gui-zip-integration` from fetched `origin/integration`.

## Audit and implementation

States describe the comparison before this change. Current production Rust,
Slint/winit, API, credentials, media, package and Android implementations take
precedence over the demo/Qt archive. Missing individual Android source files
often correspond to existing shared modules imported by path, not missing features.

| Feature | Initial state | Action / files relative to screenshare | Risk and verification |
|---|---|---|---|
| Login, registration, remembered sessions | ALREADY IMPLEMENTED | Preserve login/network/vault and Android Keystore | Session/registration/epoch unit regressions; no real account used |
| Home, friends, calls, camera/share/fullscreen | ALREADY IMPLEMENTED | Preserve current backend/RTC and native consent | Call/teardown/history regressions; physical capture NOT RUN |
| Dark, Light, Matugen, Custom / Customize | ALREADY IMPLEMENTED | Existing theme modules retained | New controls compared under common Dark/Light renderer; existing palette tests |
| Desktop left-panel artwork | MISSING | ui/sidebar-image.slint, src/sidebar_image.rs, main.rs, app.slint; native rfd chooser, bounded worker decoding, live preview, anchors, scale/alpha/offsets, remove and persistence | Async restore/save/remove tests, corrupt/missing inputs, input/clipping checks and snapshots |
| Borderless / Left-Normal-Right messages | MISSING | ui/theme-data.slint, message-alignment.slint, chat.slint, app.slint, src/appearance.rs; shared Android behavior | Legacy/numeric/string preferences, atomic replacement, responsive UI, 36 reference control comparisons |
| Incoming-call card scale, reset and preview | PARTIAL | ui/incoming-call.slint, app.slint, src/appearance.rs, chat.rs; shared Android behavior | Existing call-ID acceptance/decline remains authoritative; pure preview never joins RTC; responsive scale/label comparisons |
| Reply and quotes | PARTIAL | Existing API reply_to_id and UUID mapping connected through PendingSend/Command and chat callbacks, drafts and quote rows | Scope, deleted target, failed-send draft, retry nonce and account isolation tests |
| Typing | PARTIAL | Existing WS typing.start/stop and typing.started/stopped; throttled/expiring controller state | Known-peer scope guards; stop on idle/navigation/send/edit and account reset |
| Remote Read / unread badges | PARTIAL | Existing durable read_state.updated, monotonic peer marker and capped badge/Meetings total | Read changes only on explicit peer event; wrong user/scope ignored; markers reset with session |
| Small avatar quality and reuse | PARTIAL | src/profile_images.rs, profile.rs, chat/avatar_cache.rs, app/chat bindings | Premultiplied-alpha Lanczos thumbnails, no repeated peer file decode on render; account generation rejects late cache completions; original large preview retained |
| Still-image attachment frame shape | PARTIAL | Desktop/Android chat.slint adapts existing authorized preview pixels | Square/portrait/landscape and alpha retain source dimensions; video decoder, controls and original viewer unchanged |
| Edit/delete/hide, reactions, multiple attachments, emoji, focus/history | ALREADY IMPLEMENTED | Preserve production adapters and stable message models; per-row menu gains Reply | Existing headless history, emoji, sliders, media and permission/deduplication tests |
| Profile appearance, public profiles, signed updates | ALREADY IMPLEMENTED | Preserve current synchronization, persistent account images and verified installer | Existing profile/update trust tests; no install/release publication |
| Qt, demo services, legacy media and branding paths | CONFLICT | Keep Slint/winit, production Hub, native LiveKit, verified downloads, identities and updater | No demonstration login/transport/update service enters production |
| Account recovery, meeting links and demo account controls | BLOCKED | Existing unavailable/error states retained; no pretend success or invented endpoint | GUI archive itself has no configured service; outside this local GUI port |
| Android sidebar image | CONFLICT | Intentionally desktop-only, as in reference | Drawer, touch, native file/media/lifecycle and newer zoom/RTC retained |

The sidebar defaults off. Preferences use the existing desktop `screenshare`
configuration directory (`sidebar-image.json`); message appearance uses
`message-style.json`, call scale `incoming-call-size.txt`. Android message/call
appearance uses its existing app-private `flint` preference directory. Writes
are atomic on a worker and debounced 250ms. Cancel/invalid selection preserves
the previous picture; Remove clears the reference and never deletes its source.
Rasters retain alpha/aspect ratio; standalone SVG is rendered on the worker at
bounded resolution with external/embedded image references disabled. New UI
callbacks neither do network I/O nor decode files synchronously.

Read state depends on actual peer events received by the current authenticated
session. It is not reconstructed from invented timers or local unread clears.
Unknown read targets use the existing authorized message GET to identify the
boundary. Unloaded/deleted quote targets display the reference unavailable state.

## Test Evidence

Exact executable commands, process exits, timing and all retained FAIL/PASS receipts
are in [the generated process report](GUI_ZIP_TEST_EVIDENCE.md) and
[gui-zip-integration-evidence](gui-zip-integration-evidence/).
The JSON block in that report follows CONTRIBUTING and the PR template.

Observed results include 52 library tests (one isolated FastAPI/MinIO test ignored),
83 production-bin regressions, 43 selected UI/regression tests and 36 exact pixel
comparisons of the new reference controls. Later focused rechecks are listed
separately in the receipts; counts are not added to imply unique coverage.
Android ARM64 compilation and headless phone/landscape/tablet navigation run on
Windows. No signed APK, hardware capture, microphone/camera, visible host GUI or
production-server validation is claimed.

Initial failures are retained: incomplete chat event cases; a Slint parent-width
binding; lockfile update required after declaring existing resvg; wrong requested
test target names; missing offline parity dependencies; Android UI delimiter;
and a local formatting attempt that damaged a changed profile block/module
declarations. Those changes were repaired and subsequently compiled/tested.

Linux client execution is NOT RUN: the available local Docker toolchain was
measured as Rust 1.85.1 / Clang 18, lacking Clang 21, pkg-config and FFmpeg required
by this client. The source uses shared portable Rust/Slint code; Windows results
are not Linux proof. Full-application Qt pixel parity is NOT RUN; the portable
renderer comparison covers the newly ported controls, not all historical
production/mobile differences. Hosted CI and merge state are reported in the PR.

## Delivery and merge gate

[PR #183](https://github.com/socir9/OrbitChat/pull/183) targets `integration`.
Implementation commit: `71bd0a701d245f932cf81935090a8b9c603dcf3d`;
initial evidence commit: `026ffce81d38754ffbad315031dd49c9c8328fd7`.
The published PR is mergeable without source conflicts, but was left open:
[Integration](https://github.com/socir9/OrbitChat/actions/runs/38582139278),
[ScreenShare Windows/Linux](https://github.com/socir9/OrbitChat/actions/runs/38582139363)
and [Test Evidence structure](https://github.com/socir9/OrbitChat/actions/runs/38582139204)
all report FAILURE with no executed steps. Their annotations state:
"The job was not started because an Actions budget is preventing further use."
GitGuardian passed on that head. PR evidence structure separately passed locally.
No failed GitHub check was bypassed and no merge, release or deployment occurred.
