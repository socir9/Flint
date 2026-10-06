# PR #121 P9–P11 local execution

Current final local acceptance is [recorded separately](rust-final-local.md):
Windows/Arch/Integration PASS twice on `df91dd8`. U12 has 27 Release measurements
per OS; see [performance evidence](rust-performance.md). The historical A1-A13
checkpoints below retain their original chronology and failed-before evidence.

Starting source: `6d7f8163316ea5ee9a8a95697362147ce4eb25ae`.
Execution policy: LOCAL_VALIDATION only; no hosted build/test invocation.
Plan and full acceptance checklist: [P9–P11 plan](pr121-p9-p11-plan.md).
This report is in progress; unexecuted acceptance is never promoted to PASS.

## Initial U01–U13 audit

Statuses below identify the complete requirement, not merely whether code exists.
Earlier native core evidence is retained in [local validation](rust-local-validation.md).
P9-specific additions are verified separately before any final status is changed.

| Requirement               | Initial status | Existing evidence and missing acceptance                                                                                                                    |
| ------------------------- | -------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------- |
| U01 avatars               | FAIL           | Private PNG bytes/dimensions work, but actual software-rendered image avatars are square; renderer-independent masking and aspect/pixel checks are required |
| U02 composer focus        | FAIL           | First key/draft/one-send tests pass, but new actual Tab test escapes the modal and types into the background composer                                       |
| U03 voice notes           | PARTIAL        | Finalized Ogg/Opus/private upload/receiver decode pass; UI preview/retry/cancel and failure-path acceptance need expansion                                  |
| U04 About                 | PARTIAL        | Correct Rust/Slint/legal content exists; large badge competes with content and needs bounded scrollable layout at small sizes                               |
| U05 notification sound    | PARTIAL        | Native tone and mute/DND gates exist; end-to-end event dedup/signal and desktop integration require explicit tests                                          |
| U06 neutral dark mode     | PASS           | Neutral tokens, contrast/theme preferences and actual Slint snapshots pass; changed screens will be rechecked                                               |
| U07 image preview         | PARTIAL        | Authorized bounded decoding/cache and thumbnail/large image exist; failure/loading distinction and image-specific viewer controls incomplete                |
| U08 video upload/playback | PARTIAL        | Private MP4/VP9 receiver decoding and native seek/volume pass; complete upload/player UI cancellation/error behavior pending                                |
| U09 profile modal/X       | FAIL           | Long-name close/layout matrix pending; shared dialog Tab/Escape regression reproduced                                                                       |
| U10 audio player          | FAIL           | Real native playback state exists, but media overlay leaks typing and does not handle Escape; loading/error controls need verification                      |
| U11 pins                  | PARTIAL        | Core pin/menu/reveal works against actual services; keyboard row activation fails and full native unpin/reentry/two-client acceptance needs explicit checks |
| U12 RAM                   | NOT RUN        | Comparable release scenario samples are Batch C; no memory improvement is claimed                                                                           |
| U13 24-hour time          | PASS           | Persistent preference and actual live chat redraw verified; API timestamps remain unchanged                                                                 |

Additional P9 audit: notification OS adapter/tray and emoji picker are missing;
clickable navigation/dialog/member/friend rows lack equivalent keyboard activation.
Basic button semantics and Slint's accessibility feature exist, but a full
accessible-label/keyboard/DPI pass and isolated adapter checks remain to be done.
Physical devices, hotplug, Intel, physical Linux GPU and host desktop services
remain NOT RUN without the operator's explicit approval.

## Batch A regression record

Before changing UI, 12 original release snapshots were captured successfully under
`client/native/artifacts/p9-20261004/before/windows`: chat, login, settings and
About at 800×600, 1280×800 and 1920×1080. The settings/About images were opened at
all three sizes; baseline files are retained, never blindly rewritten.

The test-only headless harness then added actual keyboard-event tests and richer
synthetic view data, with UI source still byte-identical to the starting head.
Local Windows `native-cargo.ps1 -CargoArguments @('build','--locked')` exited 0.
`native-cargo.ps1 -CommandArguments @('target/debug/orbitchat.exe','--verify-ux')`
exited 1, recording five failures in `artifacts/p9-20261004/ux-before.log`:

- Modal Tab traversal leaks typing to the background composer.
- Escape fails after focus escapes the modal.
- Media overlay leaks typing to the composer.
- Escape does not invoke media close.
- Conversation rows cannot be activated by Tab/Enter.

The fixes use the existing Slint 1.18.1 FocusScope, explicit background interaction
gates and keyboard activation on interactive rows. Local re-execution of
`--verify-ux` now exits 0 for all five original regressions. No API, realtime or
media transport redesign was needed. Pinned Slint compiler/runtime sources were
checked for focus/keyboard semantics. Native PopupWindow was considered, but
retaining the current overlay preserves nested voice-preview state and lifecycle;
see the [official popup reference](https://docs.slint.dev/latest/docs/slint/reference/window/popupwindow/)
and [keyboard reference](https://docs.slint.dev/latest/docs/slint/reference/keyboard-input/focusscope/).

The extended 33 original screenshots all rendered before UI changes. Pixel
inspection of `emoji-800x600.png` exposed another real defect: image avatars are
square despite the declared border radius. The pinned software renderer's
`combine_clip` ignores its `_radius` argument. U01 is therefore FAIL until native
image presentation supplies renderer-independent round masking and its pixels
are verified. This is a display transform, not a new media architecture.

The first concurrent Windows quality run failed during `cargo test` with the
primary diagnostic `rustc-LLVM ERROR: out of memory` / `Allocation failed` and
exit 101. The later E0463/missing Slint types and STATUS_STACK_BUFFER_OVERRUN are
secondary compiler-crash diagnostics, not proof of missing source definitions.
The failed log/manifests are preserved. Heavy platform builds are now serialized;
the Windows retry uses `CARGO_BUILD_JOBS=1` without host memory/pagefile changes.
The serial retry completed with exit 0: fmt/check/22 Rust tests/Clippy/three theme
tests/release/actual UI/new UX regressions/build-info/synthetic media all passed.
Arch's complete quality/release/UI/UX/media matrix exited 0 in 414.453s.

Issue #117 was read through GitHub MCP and remains open. Its video requirements
also include no unsolicited audible autoplay, repeated-open cleanup, bounded
authorized content fetching and idempotent retry. Those remain explicit A2/C
acceptance cases; the issue is not closed by earlier core upload/decode checks.

Linux's new actual `emoji` screenshots (all three sizes) were opened. The penguin,
party and skin-tone glyphs disappear with the present software font fallback;
font packages alone have not established emoji support. Preserve these as the
before-images for the native font/emoji fix.

## A1 verified scope

Background controls are excluded from keyboard interaction while a dialog or
media overlay is active. Navigation/friend/member/dialog rows have native button
semantics and Tab/Enter activation; fields, close buttons and media sliders have
explicit accessible names. Dialog content scrolls below a fixed close header;
AboutSlint has bounded height and audio controls have readable spacing. Media
Escape uses the existing close action. The five original regressions pass on
Windows and Arch. This is one small UX batch, not completion of all P9–P11 work.

Actual 800×600/1280×800/1920×1080 settings, About, long-name profile and audio
screenshots were opened and compared before/after. Close buttons remain visible,
text stays inside the modal, attribution remains present, and player controls no
longer run together. Other prepared scenes retain initial states for the next
batches. Snapshot capture itself does not claim visual inspection.

## A2 avatar acceptance

The pixel regression first failed with 100% rectangular probe coverage. Native
presentation now cover-crops the center square into a bounded 128px RGBA image,
preserves source transparency and applies a circular alpha edge. Explicit Slint
image bounds prevent the larger masked image from being clipped at its center.
Private source bytes, authorization and the original thumbnail stay unchanged.

Four crop/alpha/bounds tests passed. The same PNG checker rejects all three old
Windows avatar screenshots and accepts all three corrected screenshots. Windows
and Arch before/after avatar images were opened at 800×600, 1280×800 and 1920×1080.
The avatar is circular, centered, and does not change row/footer layout. Arch's
first strict Clippy run found a Rust 1.99 `chunks_exact_to_as_chunks` lint; the
code uses the supported typed chunk API, and the rerun passed. Both OSes passed
all 26 Rust tests and strict Clippy; actual headless UI/UX checks also passed.
U01's synthetic proportion/cropping acceptance is now PASS; physical GPU and
unmeasured device rendering remain outside that claim.

## A3 font fallback acceptance

A glyph-only actual Slint regression reproduced zero ink for penguin, party and
skin-tone emoji on Linux. Merely importing an outline font did not change the
fallback chain. Making an emoji font the primary font rendered the emoji but
visibly damaged ordinary spacing/digits; that experiment was rejected after
opening its images. The final bootstrap uses Slint's supported primary/fallback
chain: Inter, Noto Emoji outlines and Noto Sans JP. Unmodified font bytes are
pinned by upstream commit, Git blob and SHA-256, with OFL notices in both packages.

The three fonts are embedded, exposed through a newly owned temporary directory
before any application threads/platform exist, and removed at process exit.
No host font installation or persistent font settings are changed. A hash/cleanup
unit test passed. Latin, digit, five emoji/skin-tone and three CJK glyphs produced
actual, distinct non-placeholder pixels on Windows and Arch. Actual emoji/chat/
settings scenes were captured; before/after emoji images were opened at all three
sizes on both OSes. Text spacing, 24-hour timestamps, Polish and CJK text remain
readable. A copy of the Arch binary also passed outside the source tree with
font environment overrides removed. Release ZIP/pacman acceptance remains in
Batch F; installed/extracted verification scripts now include the glyph check.

## A4 emoji picker acceptance

The native picker now uses the six existing client choices (sparkles, herb,
dizzy, thumbs-up, heart and party), with named keyboard-accessible buttons.
A red actual UI test first showed no picker and no insertion. Its passing version
uses Tab/Enter to choose a glyph at the existing native caret, then checks Escape,
outside click, account/scope cancellation, control-input rejection and full-draft
preservation. Delivery is queued on the UI thread after focus restoration and uses
Slint's input event API; no OS/global input or clipboard is accessed.

The first screenshot fixture opened the picker before initial scope-change
callbacks settled; opening those PNGs exposed a missing popup despite successful
capture. The fixture now settles initial state first and fails if a requested
picker is not actually open. Corrected picker images were opened at all three
sizes on both OSes; all six glyphs and the close button are visible and bounded.
The before composer images remain preserved. Both platforms passed Rust tests,
strict Clippy, actual UX and glyph checks. No transport architecture changed.

## A5 media acceptance

Actual HTTP/controller tests reproduced missing loading state, blocked cancellation,
hidden errors and stale preview images. Native GStreamer tests additionally
reproduced replay-after-EOS and coarse Ogg seek failures. The bounded fixes now
cancel promptly, clear stale pixels, report errors inside the preview, remain
paused on attachment open, seek accurately and restart at EOF. The real UI test
also drives volume, play/pause/position and synthetic recording finalization,
preview and cancellation; no physical source/output is opened.

Windows and Arch passed all 30 Rust tests, strict Clippy, debug build, actual UX
and synthetic media. Arch also passed the UI acceptance command. The first new
Arch Clippy check failed on the Rust 1.99 is_multiple_of lint; the correction and
successful rerun are retained. Earlier failing fixtures (an incorrect expected
thumbnail width and a callback race) remain in the logs, distinguished from the
four product regressions and native seek/EOS failures.

Actual audio/image/video/loading/error PNGs were opened on both platforms at
800x600, 1280x800 and 1920x1080. Controls, error text and close buttons remain
visible; image previews have no playback controls; audio uses a compact panel.
Arch portrait/square video PNGs at all three sizes retain their aspect ratio;
real 180x320 and 240x240 native codec tests decoded multiple frames. Historical
before images are preserved beside the new after-media-final directories.

The reused Arch invocation retained an old ORBITCHAT_SOURCE_SHA environment
label (ffb824e). That label does not identify A5 source; capture manifests include
actual input/binary hashes. These intermediate records do not certify the final
release/package matrix. Upload retry/account cache coverage remains active work.

## A6 private image retry and session isolation

A real HTTP/Slint regression exposed absent thumbnail error/retry state, reuse
of private pixels across a coalesced account change, and profile pixels/identity
remaining in the view after logout. Those failures are retained in a6-red-linux.
The final cache test now verifies one failed GET, twelve passive redraw requests
without extra GETs, one explicit successful retry and a new authorized GET after
session invalidation. The initial combined test's last count failure depended on
the earlier missing retry; its final form checks the session fetch independently.

View caches now belong to the account/epoch. Logout clears profile identity and
pixels; the worker clears its bounded cache when the account token is cancelled,
including while idle. Avatar masks and uncropped thumbnails are retained under
separate roles. A same-asset regression proves that redraw preserves both images
and the ready state. Failed prefetch is bounded and cannot loop after its 128-item
failure budget; explicit activation can retry. The thumbnail has keyboard and
accessibility button semantics, explicit loading/error text and contain scaling.

Windows passed all 30 Rust tests, strict Clippy and debug build; Arch passed the
controller regression, strict Clippy, build and actual UX. The final extended
role test also passed on Arch in the first command of a7-upload-red-linux.log;
the later upload test belongs to A7. Before/after images and both new states were
opened at all three requested resolutions on both platforms. Aspect ratios and
loading/error text are visible inside bounded tiles. These are intermediate
local checks; final release/package/service matrices are still Batch F.

## A7 private upload retry

The initial real HTTP/storage regression failed: after the server committed an
upload but its completion response was lost, retry called prepare twice and
uploaded duplicate bytes. A selected native transfer now owns an in-memory
UploadAttempt across explicit retries. It retains the prepared ID and confirmed
storage stage, binds them to the session and exact content/destination fingerprint,
and reuses the existing server completion endpoint. Presigned fields are never
persisted. Cancel/account invalidation promptly interrupts the attempt.

Six actual HTTP tests now pass on Windows and Arch: lost completion response,
ambiguous prepare response, changed file, account change, cancellation before
prepare and cancellation during storage followed by retry of the same ID. Both
platforms passed the full 36-test Rust suite, fmt and strict Clippy. No backend,
API contract or production service changed.

Transparent recovery when the prepare response itself is lost is unavailable:
that endpoint has no idempotency-key contract. Retry fails closed, asks for
explicit discard/reselection and does not blindly issue another prepare POST.
This limitation and the required backend-owner contract are CR-017 in
`docs/coordination/client-contract-requests.md`. No server-side idempotency support
is claimed. This batch changes transfer lifecycle; no Slint layout changed.

## A8 recording discard and notification signal

Both OSes reproduced a finalized voice recording remaining playable after X
closed its dialog. Closing a voice/upload dialog now invokes its existing discard
operation; discard drops the recording/player/temp-file owners and clears the
preview. The actual controller regression verifies that a subsequent preview
cannot recover the discarded recording. Controller screenshots before/after close
were captured and opened at all three sizes on Windows and Arch. These Rust test
harness captures use each test process's software font environment; embedded-font
production bootstrap is separately verified by A3/--verify-fonts.

A worker regression reproduced four notification events where two were expected:
reconnect history and a duplicate canonical message were signalled again. Every
connection-ready event now renews the replay boundary, notifications wait for that
boundary, and a bounded per-session message-ID set prevents duplicates. Session
clear/logout resets the set. Own messages remain silent.

A real GStreamer appsink test exercises the same notification source/conversion
pipeline as production and measures exactly 4320 finite PCM samples at 48 kHz
(90 ms), peak <=0.081 and RMS between 0.04 and 0.07. Physical output is NOT RUN.
The production sink remains native; only the test replaces it with an appsink.
Windows and Arch passed all 38 Rust tests and strict Clippy. Desktop notification
adapters/tray and the full mute/DND/DPI acceptance still require their next batch.

## A9 DPI and notification gating

The actual --verify-ux command now exercises 800x600, 1280x800 and 1920x1080
logical viewports at native Slint scale factors 1.0, 1.5 and 2.0. At every scale it
inserts/deletes Unicode through the real editor, checks modal typing isolation,
Escape/focus restoration and actual physical snapshot dimensions. These checks
passed on Windows and Arch. They do not simulate an OS IME or physical monitor
hotplug; those remain NOT RUN.

The same view/controller sound path checks mute, DND, stale epoch and logout.
The initial command failed only on logout: an unauthenticated view could still
emit a sound action before account invalidation completed. The final production
gate also requires an authenticated view; the corrected command passes on both
platforms. Physical audio output remains NOT RUN (A8 measures native PCM).

Both platforms passed fmt/strict Clippy/debug build/--verify-ux. Capture tooling
recorded 18 actual DPI PNGs per platform (chat/About/profile, all three logical
sizes at 150% and 200%). About and long-name profile at 200% were opened at all
three sizes on both OSes: close controls and content remain bounded and readable.
No Slint layout correction was needed. The 100% before/after UI evidence remains
in A1-A6; these new PNGs explicitly distinguish logical sizes from physical pixels.

A1-A8 were pushed once to d71e31f and the draft PR description was rewritten to
state current intermediate acceptance and pending batches. A single GitHub MCP
metadata observation found automatic Client run 37230948010, Integration run
37230948035 and evidence-structure runs 37230948013/37231018442. Their test results
were not inspected, awaited or used. HOSTED_CI: AUTO-TRIGGERED, NOT USED AS
VALIDATION SOURCE. No manual workflow invocation occurred.

## A10 pin context and faster local service acceptance

The actual live UI first failed on both platforms: selecting an older pinned
message left the timeline showing later messages. The saved before PNGs show the
target offscreen. The view now presents the selected canonical message with up
to two preceding cached messages and an explicit Back to latest messages action.
The canonical cache stays ordered and bounded at 512, retaining the explicitly
revealed target while live traffic advances it. Scope changes/latest navigation
clear the focused view. No API/transport or server change was needed.

The extended service checks pass on Windows and Arch: both accounts see canonical
pin/unpin state after reopening; actual Slint clicks reveal the old target, return
to latest, unpin, reopen the panel and reenter the channel while keeping the
unsent draft. Before/after-open/after-unpin PNGs were opened at all three sizes on
both OSes. A 600-message regression verifies that focused retention stays bounded.
Each OS passed 39 Rust tests, strict Clippy and debug build, followed by actual
owned-service API/RTC/live-UI acceptance. Final decoded receiver counters were
149760 nonzero PCM samples/56 distinct frames on Windows and 151680/53 on Arch.
These are intermediate debug checks, not Batch F release/package acceptance.

The local service drivers now optionally use a prebuilt debug binary; the default
remains release with both API and UI checks. Windows can select api/ui for a
focused local diagnosis; the acceptance default remains all. 21 workflow/service
contract tests passed after these changes.

The first Windows debug full API run failed independently before the pin UI:
main-thread stack overflow (exit 3221225725) during RTC verification. PE headers
show a 1048576-byte main-stack reserve in both existing debug and release files;
the historical optimized release passed. A diagnostic large-futures Clippy run
reported no lint. The owned --verify-api task now runs on an explicitly bounded
8 MiB thread, leaving normal UI startup unchanged. The focused debug API rerun
passed (155520 PCM samples/61 distinct frames), then the final combined debug
API/UI run also passed. Failed logs are preserved separately from pin failures;
none of these failures concern hosted artifacts or quota.

## A11 voice send/retry interaction

The real Slint dialog action route is shared with the controller test, which now
records/finalizes an Ogg file, sends it through actual loopback HTTP multipart,
loses the first completion response, retries and emits exactly one attachment
command plus one Send callback for the original conversation. The fixture checks
the actual Ogg payload, byte count, SHA-256, MIME and voice purpose. Preparation
and storage transfer each occur once; completion occurs twice for the same ID.
Canonical receiver playback/duration remain covered by A10's actual backend tests.

The initial test incorrectly required the error to be inside dialog-description.
Opening the PNGs showed that the existing dialog already renders root.error in a
visible label. That assertion was corrected, and no duplicate error layout was
added. The corrected regression then found a real defect on both OSes: the old
error banner remained after successful retry. Beginning an explicit upload attempt
now clears the previous error. The corrected controller test, strict Clippy and
debug build pass on both platforms. Successful-retry before/after PNGs were opened
at all three sizes on both OSes and show the stale banner disappearing.

All initial failed logs remain available, with the incorrect test oracle separated
from the real stale-error regression. Fresh settings PNGs for the upcoming native
desktop adapter batch were also captured and opened at all three sizes on both
OSes before any desktop settings change.

## A12 native tray

The pinned Slint 1.18.1 SystemTrayIcon now provides the native menu: open,
preferences, quiet persistent DND, guarded microphone toggle and quit. Close to
tray is opt-in and persisted; the default close exits. Hiding is blocked while
recording, uploading or screen sharing, so capture controls stay reachable.
Tray preferences do not replace an existing modal or steal its edit focus.
The existing application icon is embedded unchanged. The settings summary now
shows sound/DND/close behavior; its content remains scrollable below a fixed X.
Before/after settings PNGs were opened at all three sizes on both OSes.

The initial actual view test reproduced the missing close/DND callbacks. An initial
helper compile error (wrong SetPlatformError conversion) was fixed and preserved
in a12-tray-controls-linux.log. An intermediate empty-icon tray test invoked the
native constructor inside Docker and logged an image-conversion error; final
headless verification never constructs a native tray at all. That final control
route passed on Windows and Arch, including actual Slint close/hide/restore/quit,
recording guard, modal protection, persisted DND and microphone action gates.
Both platforms also passed all 39 Rust tests, strict Clippy, build and --verify-ux.

The separate Linux --verify-tray-system command ran inside a guarded Docker
private D-Bus/Xvfb session. It observed actual SNI registration, title and nonzero
icon bytes, a published menu, event-loop keepalive while the virtual window hid,
D-Bus Activate restoring it, quit and loss of the tray service owner after drop.
This is real native protocol/window-lifecycle evidence, not a host desktop test.
Windows OS-shell icon acceptance and physical desktops remain NOT RUN.

The Arch test image adds Xvfb/xauth; the prior image remains tagged
orbitchat-slint-arch:pr121-before-desktop-20261004. Only two new resolved packages
were needed for Slint's tray feature (ksni/task-local); existing versions remain
locked. Headless tray checks are wired into quality/extracted-package commands,
and the private native tray check into installed Arch acceptance. Those final
installed/extracted release checks remain Batch F. Driver contracts passed 21/21.

Reference: [Slint SystemTrayIcon](https://docs.slint.dev/latest/docs/slint/reference/window/systemtrayicon/),
checked against the locally resolved 1.18.1 sources; no second GUI toolkit added.

## A13 native notifications and P9 software checkpoint

Desktop notifications are opt-in and persisted, with foreground/DND/auth/session
gates independent of the existing native sound path. OS payloads contain only a
generic new-message notice. Live entries are bounded, activations are consumed
once, and logout/account change clears owned notifications. Activation rechecks
the epoch, opens the window, preserves active modals/media/attachments and routes
a typed message ID through the existing authorized API. Cross-channel activation
preserves the previous draft and server context. A real service regression caught
an initially cleared member list; the corrected flow passes on both platforms.

Linux uses native freedesktop D-Bus. The private Docker fixture observed Notify
parameters, no private text, suppress-sound, exactly-once ActionInvoked handling,
CloseNotification, epoch invalidation, disable, missing service and bounded stop.
Windows uses the pinned Windows SDK WinRT APIs on one owned MTA thread. On actual
opt-in delivery it creates/updates only its AppUserModelID shortcut, rejects a
foreign/reparse shortcut, atomically replaces an owned link, uses silent generic
XML and unique per-instance groups, and removes its own toast handlers/history.
The Windows adapter was compiled and linted; Windows toast/shortcut OS operations
were NOT RUN because host-shell notification testing is not authorized. Headless
verification starts no OS notification backend on either platform.

Both platforms passed 39 Rust tests, strict Clippy, build, actual --verify-ux and
--verify-notifications. Owned-service API/RTC/live-UI including cross-channel and
stale-epoch routing passed. Latest receiver counters: Windows 149280 nonzero PCM
samples/58 distinct frames; Arch 152160/60. Driver contracts passed 21/21.
Initial missing-preference, member-context and Windows PROPVARIANT compile failures
remain in the logs. The corrected Windows check and subsequent full run passed.

Preferences use a larger bounded panel and retain scrolling at 800x600. Actual
settings and wheel-scrolled settings-bottom PNGs were opened at all three sizes
on both platforms; the final desktop toggle and About remain reachable with X
fixed above the scrolling body. Earlier screenshots remain preserved.

| Requirement | Software checkpoint | Scope/remaining limitation                                                                                                      |
| ----------- | ------------------- | ------------------------------------------------------------------------------------------------------------------------------- |
| U01         | PASS                | Circular/cropped private avatars; actual pixels and aspect cases                                                                |
| U02         | PASS                | Keyboard/first key/drafts/modal/Escape/Unicode/DPI; OS IME and physical PTT setup NOT RUN                                       |
| U03         | PASS                | Synthetic native record/finalize/preview/send/retry/discard and actual receiver playback; CR-017 ambiguous prepare fails closed |
| U04         | PASS                | Rust/Slint About/legal layout; native updater is Batch B                                                                        |
| U05         | PASS                | Actual bounded PCM plus DND/mute/epoch/replay gates; physical output NOT RUN                                                    |
| U06         | PASS                | Neutral theme contracts and inspected changed views                                                                             |
| U07         | PASS                | Authorized thumbnails/viewer, aspect, loading/error/retry and bounded session cache                                             |
| U08         | PASS                | Private actual MP4 upload/receiver decode, engine state/seek/volume and shared retry; physical file-picker interaction NOT RUN  |
| U09         | PASS                | Long-name profile/close/focus/Escape at three sizes and DPI                                                                     |
| U10         | PASS                | Native engine-derived audio controls and lifecycle                                                                              |
| U11         | PASS                | Two-account canonical pin/unpin and actual UI reveal/reentry/draft/context checks                                               |
| U12         | PASS                | Nine scenarios, three Release runs per OS; distinct OS RAM categories and no comparative runtime claim                          |
| U13         | PASS                | Persistent clock preference and live timestamp presentation                                                                     |

P9 desktop adapters, emoji, keyboard and accessible control labels are implemented
and covered as detailed above. Actual Windows shell/assistive-technology consumers,
physical devices/GPUs/portal/hotplug and OS IME remain NOT RUN. This checkpoint is
not the final cleaned-source matrix and does not yet authorize blanket legacy
removal. P10 and final local B-F results are now recorded in rust-updater.md and rust-final-local.md; broader retained parity remains open.

References: [Windows AppUserModelID toast requirements](https://learn.microsoft.com/en-us/windows/win32/shell/enable-desktop-toast-with-appusermodelid),
checked against resolved Windows SDK 0.62.2 sources. No Electron notification
service, Node runtime or browser media path is used by these native adapters.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "scripts/native-cargo.ps1 -CommandArguments @('target/debug/orbitchat.exe','--verify-ux')",
      "environment": "Local Windows; original Slint view plus test-only harness",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/ux-before.log",
      "reason": "Five actual keyboard/focus regressions reproduced before the UI fix."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "node ../../.github/scripts/test-evidence.mjs run artifacts/p9-20261004/a1-windows.json -- pwsh -NoProfile -File scripts/verify-windows.ps1",
      "environment": "Local Windows; four Cargo jobs concurrently with Arch release build",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/a1-windows.log and a1-windows.json",
      "reason": "rustc-LLVM out of memory during cargo test; secondary crate/type errors followed the compiler crash. Historical failed evidence is preserved."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "node ../../.github/scripts/test-evidence.mjs run artifacts/p9-20261004/a1-windows-serial.json -- pwsh -NoProfile -File scripts/verify-windows.ps1",
      "environment": "Local Windows; cwd client/native; private MSVC/GStreamer; CARGO_BUILD_JOBS=1, CARGO_INCREMENTAL=0, CARGO_PROFILE_DEV_DEBUG=0, CARGO_PROFILE_TEST_DEBUG=0; heavy platform builds serialized",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/a1-windows-serial.json and a1-windows-serial.log; 22 Rust tests, 3 theme tests, release, UI/UX and synthetic native media"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "python scripts/verify.py --output artifacts/p9-20261004/a1-arch-details.json",
      "environment": "Owned local orbitchat-slint-arch container; cwd /workspace/client/native; CARGO_TARGET_DIR=/build, persistent owned target/cargo volumes, clang, no host display or media devices; full docker command in manifest",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/a1-arch.json, a1-arch-details.json and a1-arch.log; complete quality/release/UI/UX/media exit 0"
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "visual",
      "command": "Open actual settings, settings-about, profile and audio PNGs at 800x600, 1280x800 and 1920x1080, compare BEFORE and AFTER pixels",
      "environment": "Local headless Slint PNGs opened with view_image; no host screen capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/before/windows and after-focus/windows; visible close controls, bounded About/legal content, readable player spacing"
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "visual",
      "command": "Open emoji-800x600.png, emoji-1280x800.png and emoji-1920x1080.png",
      "environment": "Actual Slint software output from the owned Arch container",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/after-focus/linux",
      "reason": "Penguin, party and skin-tone glyphs are missing. These are preserved before-images for subsequent font fallback work."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --workspace --locked; cargo clippy --workspace --all-targets --all-features --locked -- -D warnings",
      "environment": "Local native SDK/toolchain; headless/synthetic; exact owned Docker command or native-cargo environment in logs",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/a2-windows-tests.log; a2-windows-clippy.log; avatar-unit-final.log; avatar-bounds-green.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo fmt --all -- --check; cargo test --workspace --locked; cargo clippy --workspace --all-targets --all-features --locked -- -D warnings; cargo build --locked; /build/debug/orbitchat --verify-ui; /build/debug/orbitchat --verify-ux",
      "environment": "Local native SDK/toolchain; headless/synthetic; exact owned Docker command or native-cargo environment in logs",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/a2-avatar-arch-rerun.json; a2-avatar-arch-rerun.log"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "target/debug/orbitchat.exe --verify-avatar-pixels <PNG>; six exact invocations in avatar-pixel-controls.json",
      "environment": "Actual saved Slint RGBA8 PNGs at all three requested sizes; 3 negative controls and 3 positive controls",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/avatar-pixel-controls.json; after-avatar/{windows,linux}; images opened and inspected"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo clippy --workspace --all-targets --all-features --locked -- -D warnings",
      "environment": "First A2 local Arch check, Rust 1.99",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/a2-avatar-arch.json and a2-avatar-arch.log",
      "reason": "New chunks_exact_to_as_chunks lint in the new avatar tests/checker; corrected and passed in the preserved rerun."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "/build/debug/orbitchat --verify-fonts",
      "environment": "First local Slint software glyph probe before the fallback fix",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/font-red-linux.log",
      "reason": "Three emoji glyphs had zero rendered ink. Import-only and visually poor primary-emoji-font experiments are also preserved, not treated as final acceptance."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --workspace --locked; cargo clippy --workspace --all-targets --all-features --locked -- -D warnings; orbitchat --verify-fonts",
      "environment": "Local native debug toolchain, actual software-rendered glyphs; 27 Rust tests including embedded-font hashes and temporary-file cleanup; complete invocation/environment in retained logs",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/a3-windows-tests.log; a3-windows-clippy.log; font-embedded-windows.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --workspace --locked; cargo clippy --workspace --all-targets --all-features --locked -- -D warnings; orbitchat --verify-fonts",
      "environment": "Local native debug toolchain, actual software-rendered glyphs; 27 Rust tests including embedded-font hashes and temporary-file cleanup; complete invocation/environment in retained logs",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/font-embedded-linux.log; font-clean-linux.json; font-clean-linux.log"
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "visual",
      "command": "Open and inspect emoji screenshots at 800x600, 1280x800 and 1920x1080 before and after the font fallback change",
      "environment": "Actual headless Slint PNGs; no physical screen capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/after-font-embedded/windows"
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "visual",
      "command": "Open and inspect emoji screenshots at 800x600, 1280x800 and 1920x1080 before and after the font fallback change",
      "environment": "Actual headless Slint PNGs; no physical screen capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/after-font-embedded/linux"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "/build/debug/orbitchat --verify-ux",
      "environment": "Initial native emoji regression with the unimplemented picker contract",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/emoji-red-linux.log",
      "reason": "Actual picker did not open; native-caret insertion did not happen."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --workspace --locked; cargo clippy --workspace --all-targets --all-features --locked -- -D warnings; orbitchat --verify-ux; orbitchat --verify-fonts",
      "environment": "Local native platform; actual Slint input dispatch, owned synthetic state, no host GUI/devices/clipboard",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/a4-windows-tests.log; a4-windows-clippy.log; a4-windows-ux.log; a4-windows-fonts.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --workspace --locked; cargo clippy --workspace --all-targets --all-features --locked -- -D warnings; orbitchat --verify-ux; orbitchat --verify-fonts",
      "environment": "Local native platform; actual Slint input dispatch, owned synthetic state, no host GUI/devices/clipboard",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/emoji-checks-linux.json; emoji-checks-linux.log"
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "visual",
      "command": "Open before composer and corrected actual emoji-picker PNGs at 800x600, 1280x800 and 1920x1080",
      "environment": "Local Slint software screenshots, inspected with view_image",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/after-emoji-verified/windows; baseline after-font-embedded/windows"
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "visual",
      "command": "Open before composer and corrected actual emoji-picker PNGs at 800x600, 1280x800 and 1920x1080",
      "environment": "Local Slint software screenshots, inspected with view_image",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/after-emoji-verified/linux; baseline after-font-embedded/linux"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --workspace --locked; cargo clippy --workspace --all-targets --all-features --locked -- -D warnings; cargo build --locked; orbitchat --verify-ux; orbitchat --verify-media",
      "environment": "Local native debug toolchain; owned HTTP fixture, Slint software window and synchronized synthetic GStreamer sink; 30 Rust tests",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/a5-windows-tests.log; a5-windows-clippy.log; a5-windows-build.log; a5-windows-ux.log; a5-windows-media.log"
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "visual",
      "command": "Open actual before/after audio, image and video PNGs plus loading/error states at 800x600, 1280x800 and 1920x1080",
      "environment": "Headless Slint software PNGs opened with view_image; no host screen capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/after-media-final/windows"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --workspace --locked; cargo clippy --workspace --all-targets --all-features --locked -- -D warnings; cargo build --locked; orbitchat --verify-ux; orbitchat --verify-media",
      "environment": "Local native debug toolchain; owned HTTP fixture, Slint software window and synchronized synthetic GStreamer sink; 30 Rust tests",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/a5-media-linux.log; a5-media-linux-rerun.json; a5-media-linux-rerun.log"
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "visual",
      "command": "Open actual before/after audio, image and video PNGs plus loading/error states at 800x600, 1280x800 and 1920x1080",
      "environment": "Headless Slint software PNGs opened with view_image; no host screen capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/after-media-final/linux"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --bin orbitchat media_ui_tests -- --nocapture; cargo test --locked --lib playback_tests -- --nocapture",
      "environment": "Initial local actual HTTP/Slint/native GStreamer regressions before fixes",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/media-ui-red2-linux.log; playback-eos-red-linux.log; media-engine-ui-linux.log",
      "reason": "Loading, cancellation, visible error and stale-image regressions plus EOS replay and accurate seek reproduced. Corrected runs passed."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --workspace --locked; cargo clippy --workspace --all-targets --all-features --locked -- -D warnings; cargo build --locked",
      "environment": "Local native toolchain; isolated HTTP fixture and actual headless Slint model; no physical device or host desktop service",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/a6-windows-tests.log; a6-windows-clippy.log; a6-windows-build.log"
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "visual",
      "command": "Open before/after images and thumbnail-loading/thumbnail-error PNGs at 800x600, 1280x800 and 1920x1080",
      "environment": "Actual Slint software rendering, viewed with view_image",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/after-thumbnails/windows"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --bin orbitchat media_ui_tests -- --nocapture; cargo clippy --workspace --all-targets --all-features --locked -- -D warnings; cargo build --locked; orbitchat --verify-ux",
      "environment": "Local native toolchain; isolated HTTP fixture and actual headless Slint model; no physical device or host desktop service",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/a6-green-linux.json; a6-green-linux.log; a7-upload-red-linux.log (first command only)"
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "visual",
      "command": "Open before/after images and thumbnail-loading/thumbnail-error PNGs at 800x600, 1280x800 and 1920x1080",
      "environment": "Actual Slint software rendering, viewed with view_image",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/after-thumbnails/linux"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --bin orbitchat media_ui_tests -- --nocapture",
      "environment": "Local Arch before cache/presentation corrections",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/a6-red-linux.log",
      "reason": "Missing thumbnail retry/state and cross-session view-cache/profile clearing regressions. Final corrected runs pass."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "cargo test --locked --test upload-retry -- --nocapture",
      "environment": "Initial owned loopback API/storage failure fixture",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/a7-upload-red-linux.log",
      "reason": "Lost completion response caused two prepare calls instead of one."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "cargo test --workspace --locked; cargo clippy --workspace --all-targets --all-features --locked -- -D warnings",
      "environment": "Local native toolchain; 36 Rust tests including six controlled actual HTTP/storage failure cases; Windows Cargo jobs=1 and serialized Arch Docker build",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/a7-windows-tests.log; a7-windows-clippy.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "cargo test --workspace --locked; cargo clippy --workspace --all-targets --all-features --locked -- -D warnings",
      "environment": "Local native toolchain; 36 Rust tests including six controlled actual HTTP/storage failure cases; Windows Cargo jobs=1 and serialized Arch Docker build",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/a7-upload-green-linux.json; a7-upload-green-linux.log"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --workspace --locked; cargo clippy --workspace --all-targets --all-features --locked -- -D warnings",
      "environment": "Local native toolchain; 38 Rust tests; actual Slint/GStreamer recording discard and bounded synthetic notification PCM; no host devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/a8-windows-tests.log; a8-windows-clippy.log"
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "visual",
      "command": "Open actual controller record-before-close and record-after-close PNGs at 800x600, 1280x800 and 1920x1080",
      "environment": "Headless Slint controller captures; no host screen capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/record-before/windows; record-after/windows"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --bin orbitchat media_ui_tests -- --nocapture",
      "environment": "Initial actual native controller before discard correction",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/a8-red-windows.log",
      "reason": "Closing the voice dialog retained its finalized private recording. Arch also reproduced duplicate notification/reconnect events in the worker test."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --workspace --locked; cargo clippy --workspace --all-targets --all-features --locked -- -D warnings",
      "environment": "Local native toolchain; 38 Rust tests; actual Slint/GStreamer recording discard and bounded synthetic notification PCM; no host devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/a8-green-linux.json; a8-green-linux.log"
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "visual",
      "command": "Open actual controller record-before-close and record-after-close PNGs at 800x600, 1280x800 and 1920x1080",
      "environment": "Headless Slint controller captures; no host screen capture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/record-before/linux; record-after/linux"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --bin orbitchat media_ui_tests -- --nocapture",
      "environment": "Initial actual native controller before discard correction",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/a8-red-linux.log",
      "reason": "Closing the voice dialog retained its finalized private recording. Arch also reproduced duplicate notification/reconnect events in the worker test."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "cargo clippy --workspace --all-targets --all-features --locked -- -D warnings; cargo build --locked; orbitchat --verify-ux",
      "environment": "Local actual Slint software backend; nine viewport/scale combinations at 100/150/200 percent; Unicode/modal focus and actual notification action gates",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/a9-windows-clippy.log; a9-windows-build.log; a9-windows-ux.log"
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "visual",
      "command": "Open About/profile DPI PNGs at 800x600, 1280x800, 1920x1080 logical and scale 2.0",
      "environment": "Actual physical 1600x1200, 2560x1600 and 3840x2160 Slint images; opened with view_image; largest tool previews were resized for display",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/dpi/windows"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "cargo clippy --workspace --all-targets --all-features --locked -- -D warnings; cargo build --locked; orbitchat --verify-ux",
      "environment": "Local actual Slint software backend; nine viewport/scale combinations at 100/150/200 percent; Unicode/modal focus and actual notification action gates",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/a9-green-linux.json; a9-green-linux.log"
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "visual",
      "command": "Open About/profile DPI PNGs at 800x600, 1280x800, 1920x1080 logical and scale 2.0",
      "environment": "Actual physical 1600x1200, 2560x1600 and 3840x2160 Slint images; opened with view_image; largest tool previews were resized for display",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/dpi/linux"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "/build/debug/orbitchat --verify-ux",
      "environment": "Initial native DPI/action-gating acceptance",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/a9-dpi-red-linux.log",
      "reason": "Logout failed to suppress the sound action; the added authenticated-view guard passes the rerun. DPI assertions passed."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "cargo test --workspace --locked; cargo clippy --workspace --all-targets --all-features --locked -- -D warnings; cargo build --locked; scripts/verify-windows-api.ps1",
      "environment": "Local native toolchain; 39 Rust tests; prebuilt debug executable, owned service fixtures; Windows ORBITCHAT_NATIVE_PROFILE=debug ORBITCHAT_NATIVE_VERIFY=all; no physical devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/a10-windows-tests.log; a10-windows-clippy.log; a10-windows-build.log; a10-pins-green-windows.log"
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "visual",
      "command": "Open before-fix and corrected after-open-pin/after-unpin live Slint screenshots at 800x600, 1280x800 and 1920x1080",
      "environment": "Actual native client against controlled local backend; target/draft/Back to latest action visible and pin label removed after unpin",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/pin-live/91ac6c44-68cc-44b2-88b4-7b4ddcbded54"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "orbitchat --verify-live-ui <owned configuration>",
      "environment": "Initial local older-pin regression before focused-history fix",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/a10-pins-red-windows-ui.log",
      "reason": "Opening a pin left the target above the visible history. Preserved PNGs confirm it; corrected runs pass."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "cargo test --workspace --locked; cargo clippy --workspace --all-targets --all-features --locked -- -D warnings; cargo build --locked; python client/native/scripts/verify-ci-backend.py --profile debug",
      "environment": "Local native toolchain; 39 Rust tests; prebuilt debug executable, owned service fixtures; Windows ORBITCHAT_NATIVE_PROFILE=debug ORBITCHAT_NATIVE_VERIFY=all; no physical devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/a10-pins-green-linux.json; a10-pins-green-linux.log"
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "visual",
      "command": "Open before-fix and corrected after-open-pin/after-unpin live Slint screenshots at 800x600, 1280x800 and 1920x1080",
      "environment": "Actual native client against controlled local backend; target/draft/Back to latest action visible and pin label removed after unpin",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/pin-live/d11cd3dd-db8b-42cc-a494-cb37fb130f22"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "orbitchat --verify-live-ui <owned configuration>",
      "environment": "Initial local older-pin regression before focused-history fix",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/a10-pins-red-linux.log",
      "reason": "Opening a pin left the target above the visible history. Preserved PNGs confirm it; corrected runs pass."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "scripts/verify-windows-api.ps1",
      "environment": "First local debug profile API/RTC run on the executable main stack",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/a10-pins-red-windows.log",
      "reason": "Main-thread stack overflow during RTC verification, exit 3221225725. Fixed bounded verification thread passes both focused and combined reruns."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "node --test client/scripts/workflow-contract.test.mjs client/scripts/windows-services.test.mjs",
      "environment": "Local Node, static/mocked driver and ownership contracts",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/debug-profile-final-contracts.log; 21/21"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "cargo test --locked --bin orbitchat media_ui_tests -- --nocapture; cargo clippy --workspace --all-targets --all-features --locked -- -D warnings; cargo build --locked",
      "environment": "Actual compiled Slint dialog callbacks, native synthetic finalized Ogg, owned HTTP/multipart fixture; no physical source/output",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/a11-voice-green-windows.log; a11-windows-clippy.log; a11-windows-build.log"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --bin orbitchat media_ui_tests -- --nocapture",
      "environment": "Corrected initial actual voice retry regression, before one-line error-state fix",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/a11-voice-red2-windows.log",
      "reason": "Successful voice upload retained the previous error banner. Earlier a11-voice-red logs instead contain an incorrect dialog-description oracle; opened PNGs disproved that original assumption."
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "visual",
      "command": "Open successful-retry before/after PNGs at 800x600, 1280x800 and 1920x1080",
      "environment": "Actual headless Slint controller output, viewed with view_image",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/voice-send-before-complete/windows; voice-send-after/windows"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "cargo test --locked --bin orbitchat media_ui_tests -- --nocapture; cargo clippy --workspace --all-targets --all-features --locked -- -D warnings; cargo build --locked",
      "environment": "Actual compiled Slint dialog callbacks, native synthetic finalized Ogg, owned HTTP/multipart fixture; no physical source/output",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/a11-voice-green-linux.json; a11-voice-green-linux.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --bin orbitchat media_ui_tests -- --nocapture",
      "environment": "Corrected initial actual voice retry regression, before one-line error-state fix",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/a11-voice-red2-linux.log",
      "reason": "Successful voice upload retained the previous error banner. Earlier a11-voice-red logs instead contain an incorrect dialog-description oracle; opened PNGs disproved that original assumption."
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "visual",
      "command": "Open successful-retry before/after PNGs at 800x600, 1280x800 and 1920x1080",
      "environment": "Actual headless Slint controller output, viewed with view_image",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/voice-send-before-complete/linux; voice-send-after/linux"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --workspace --locked; cargo clippy --workspace --all-targets --all-features --locked -- -D warnings; cargo build --locked; orbitchat --verify-ux; orbitchat --verify-tray",
      "environment": "Local native toolchain; 39 Rust tests; actual Slint control callbacks without constructing a host tray",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/a12-windows-tests.log; a12-windows-clippy.log; a12-windows-build.log; a12-windows-ux.log; a12-windows-tray.log"
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "visual",
      "command": "Open settings before/after tray preference changes at 800x600, 1280x800 and 1920x1080",
      "environment": "Actual headless Slint PNGs, fixed close header and scrollable preferences",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/desktop-before/windows; desktop-tray-after/windows"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --workspace --locked; cargo clippy --workspace --all-targets --all-features --locked -- -D warnings; cargo build --locked; orbitchat --verify-ux; orbitchat --verify-tray",
      "environment": "Local native toolchain; 39 Rust tests; actual Slint control callbacks without constructing a host tray",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/a12-tray-quality-linux.json; a12-tray-quality-linux.log; a12-tray-native-linux.json; a12-tray-native-linux.log"
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "visual",
      "command": "Open settings before/after tray preference changes at 800x600, 1280x800 and 1920x1080",
      "environment": "Actual headless Slint PNGs, fixed close header and scrollable preferences",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/desktop-before/linux; desktop-tray-after/linux"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "ORBITCHAT_ISOLATED_DESKTOP=1 WINIT_UNIX_BACKEND=x11 dbus-run-session -- xvfb-run -a /build/debug/orbitchat --verify-tray-system",
      "environment": "Owned local Arch container, private session bus with synthetic SNI watcher, software Winit window in private Xvfb; no host display/device mounts",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/a12-tray-native-linux.json and a12-tray-native-linux.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "/build/debug/orbitchat --verify-ux",
      "environment": "Initial native desktop preference contract before handlers were added",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/a12-tray-red-linux.log",
      "reason": "Close-to-tray and quiet DND callbacks were missing; corrected runs pass."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "cargo test --workspace --locked; cargo clippy --workspace --all-targets --all-features --locked -- -D warnings; cargo build --locked; orbitchat --verify-notifications; orbitchat --verify-ux; scripts/verify-windows-api.ps1",
      "environment": "Local native toolchain, 39 Rust tests, headless notification controls with no host backend, owned backend/SFU/storage; debug profile",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/a13-windows-tests.log; a13-windows-clippy.log; a13-windows-build.log; a13-windows-notifications.log; a13-windows-ux.log; a13-route-windows.log"
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "visual",
      "command": "Open settings and settings-bottom actual Slint PNGs at 800x600, 1280x800 and 1920x1080",
      "environment": "Headless native UI; settings-bottom performs real PointerScrolled input; compared to retained A12 views",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/notifications-after/windows"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "cargo test --workspace --locked; cargo clippy --workspace --all-targets --all-features --locked -- -D warnings; cargo build --locked; orbitchat --verify-notifications; orbitchat --verify-ux; python client/native/scripts/verify-ci-backend.py --profile debug",
      "environment": "Local native toolchain, 39 Rust tests, headless notification controls with no host backend, owned backend/SFU/storage; debug profile",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/a13-final-linux.json; a13-final-linux.log"
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "visual",
      "command": "Open settings and settings-bottom actual Slint PNGs at 800x600, 1280x800 and 1920x1080",
      "environment": "Headless native UI; settings-bottom performs real PointerScrolled input; compared to retained A12 views",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/notifications-after/linux"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "ORBITCHAT_ISOLATED_DESKTOP=1 dbus-run-session -- /build/debug/orbitchat --verify-notifications-system",
      "environment": "Owned Arch container/private bus/native freedesktop service fixture; no host notification daemon",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/a13-final-linux.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "python client/native/scripts/verify-ci-backend.py --profile debug",
      "environment": "Initial new notification cross-scope route against owned services",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client/native/artifacts/p9-20261004/a13-route-linux.log",
      "reason": "Activation cleared the existing server member context. Final service runs on both OSes pass after preserving/reloading it."
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "client",
      "command": "Opt in to native OS notifications, receive/click a Windows toast and inspect owned shortcut registration",
      "environment": "Physical Windows desktop shell",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none - host-shell operation not authorized",
      "reason": "The task forbids host desktop notifications/visible GUIs; compiled WinRT code is not claimed as physical shell acceptance."
    }
  ],
  "limitations": [
    "P9 software checkpoint is detailed above. Native signed updater, release resource measurements, per-item legacy coverage transfer/cleanup and all final matrices remain active work.",
    "No physical devices or host desktop services are used. Actual assistive-technology consumers, Intel and physical Linux GPU remain NOT RUN.",
    "Final package/install/API/integration matrices twice from the final cleaned source tree are Batch F, not established by these intermediate quality tests.",
    "HOSTED_CI: NOT USED FOR VALIDATION. No workflow dispatch/retry or production change.",
    "Ambiguous lost prepare response fails closed; transparent recovery needs backend idempotency contract CR-017. No backend change is included."
  ]
}
```
