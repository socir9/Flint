# Client coordination

## 2026-12-16 — Settings during a call

Desktop microphone checks reuse the call input when available. A muted local
check leaves the outgoing track muted. While sharing system audio, the check
shows the meter without playing a local echo. Audio quality changes use the
same LiveKit room. Both Slint clients can preview the notification card during
a call. Desktop updates can download and verify during a call. Installing and
restarting still requires a separate click afterwards.

Android can restore system input routing without reconnecting. The Compose
client can check levels and record a voice note using local microphone samples
before mixing in screen audio. A microphone test or voice note does not change
the call mute setting. LiveKit Android 2.29 and its WebRTC recorder have
version-specific APIs for bitrate and device routing. Recheck these when
upgrading. See [verification](../verification/in-call-settings.md).

## 2026-12-15 — Direct message deletion

Desktop and Android show **Delete for me** and **Delete for everyone** on received
DMs. The latter requires confirmation, applies to the whole message and its attachments,
and waits for the server response or deletion event. An older server may reject the
request. The existing local hide option remains session-only. Copies already saved
outside the chat remain on the device.

## 2026-10-14 — Flint 0.2.22 publication and password policy

Owner requested minimum 8 characters, normal PR/merge, production rollout and local
EXE/tar.gz. PR184 includes PR183 GUI changes; merged normally to integration as
52ad16f. Shared Windows/Android validator and backend/OpenAPI minimum agree at eight
Unicode characters; bytes/username/session guards remain. Windows/Arch/Android
builds, signatures, feed CAS, ten public file hashes and healthy API image-only
rollout passed. Server client code was backed up locally and removed while retaining
runtime packages, rollback, backend data, caches and evidence. Physical installed
GUI/device acceptance and hosted Actions remain separate. [Delivery and exact Test
Evidence](../../screenshare/docs/RELEASE_0.2.22.md).

## 2026-10-14 — current Flint ZIP GUI integration

Compared the verified 595-file archive (SHA256
`927cfde76d3fb87fdad776161845ecac5c894d8d8646174817abe38b205fb19e`)
with integration `bd83bf6`. Added desktop sidebar artwork, persisted message
appearance/call card scaling, replies, scoped realtime typing/read receipts,
unread badges, cached filtered avatars and proportional still-image cards.
Android shares message/call behavior and retains native lifecycle/consent, Keystore,
IME/safe-area layout and newer RTC/zoom implementations. No backend contract,
server, feed, signer or release changes. The original dirty checkout is retained;
implementation uses `feat/flint-gui-zip-integration` in a separate worktree.
See [audit and Test Evidence](../../screenshare/docs/GUI_ZIP_INTEGRATION.md).

## 2026-10-14 — screen receive latency

Separate cancelled stats worker from video decoding; present fresh frames once at 16ms; downsample Android UI texture before readback; hide monitor placeholder over live frames. No backend/contract change. Physical controlled p95 decode availability 107ms (+/-34ms clock alignment), with 1500ms stats delay. [Evidence](../../screenshare/docs/SCREEN_LATENCY_REPAIR.md).

## 2026-10-14 — Android portrait screen and fullscreen video

Accepted rotated 4K within unchanged pixel budget; connected Android local preview to the actual published track and cancelled superseded consent work. Fullscreen video now fills the available viewport proportionally. Physical Android -> Windows: 182 frames at 1440x3120. No backend/contract change. [Evidence](../../screenshare/docs/SCREEN_FULLSCREEN_REPAIR.md).

## 2026-10-14 — phone-verified point zoom and touch focus

Preserved latest integration plus previous client fixes. Both viewers anchor zoom at the tap position and support pan/Fit; Android honors physical density and suppresses pointer-acquired focus outlines. No contract or backend change. Physical phone and bounded headless evidence: [ANDROID_POINT_ZOOM.md](../../screenshare/docs/ANDROID_POINT_ZOOM.md).

## 2026-10-13 — local acceptance of PR 179

Verified integration `5d4f510` with 13 focused Windows and 13 Linux regressions,
ARM64/Kotlin/Java/APK compilation and the connected Samsung. Fixed Android Rust
handling of denied/superseded microphone intents. Physical 4K pixels, EXIF rotation,
selected input, receive-only join, tester shutdown and publish/mute/unmute passed;
Windows received nonzero PCM from the phone. Original installed APK restored.
No contract, backend, migration, production feed or GitHub CI change.
See [local evidence and limits](../../screenshare/docs/PR179_LOCAL_VERIFICATION.md).

## 2026-10-13 — resumable Flint transfers

Shared Rust adapters add streamed S3 multipart for ordinary attachments >=16 MiB,
private account/API/selection journals, confirmed-part resume, fresh URL retry,
token renewal and authenticated asynchronous verification polling. Restart resume
uses reselecting the same local file/target after sign-in. Large private downloads
persist synced Range checkpoints and return only whole-hash verified unique files.
Uploaded-original cache copying is limited to 64 MiB. Desktop/Android dependency
locks include Content-MD5 transport integrity; no signer/updater/release change.

Backend must be migrated through 20261013_0016 first. Old servers fall back to
legacy transfer up to 5 GiB; larger files require protocol 2. Native Windows,
Android and real 100 GB acceptance are separate from Linux headless evidence.
See [protocol guide](../LARGE_FILE_TRANSFERS.md) and
[verification](../verification/large-file-transfers-2026-10-13.md).

## 2026-10-11 — frontend/backend integration audit

Audit base: `integration` at `a497ca990af2f33ee5453a81f57dc6bb31d053ee`.
Existing OpenAPI 0.8.0 and realtime v1 contracts remain compatible. Client
adapters now renew rejected mutations, confirm logout revocation honestly,
resolve compact edit events through canonical authorized message GET, restore
server unread counts, apply peer presence without history reloads, coalesce
resync requests and refresh after reconnect. Status selection sends existing
presence commands (UI Offline maps to invisible); reconnect restores the selected
status. Display-name writes are debounced and bound to the originating epoch.
Native RTC exposes SDK reconnect/reconnected state without duplicating its retry
mechanism. Tests include short-token expiry and parent-controlled disposable API
restart; neither can target the default production endpoint.

Evidence and remaining gaps: [audit report](../verification/integration-audit-2026-10-11.md).
No deployment, production configuration, CI or public API change is included.

## 2026-10-10 — local client replacement reset

Owner requested removal of previous desktop code, dependencies, tests,
packaging, updater/release tooling and client-only local outputs. This includes
copies in `.worktrees/perf-native-release`, `.worktrees/release-0.1.14` and
`.kilo/worktrees/grand-glockenspiel`; Git metadata and backend source remain.

`client/` contains replacement instructions only. Technology and implementation
are pending. [Integration guide](../NEW_CLIENT.md) uses unchanged OpenAPI 0.8.0,
realtime v1 and permission contracts. No contract change is requested.
Backend CI/tests remain; local shared test commands now run backend only.
No push, deployment, published release or installed user profile was changed.

[Reset Test Evidence](../verification/client-reset-2026-10-10.md).

## 2026-10-10 — ScreenShare integration

Client ownership now covers `screenshare/**`: supplied Rust/Slint UI, epoch-bound
backend adapters, native LiveKit and relocated signed updater. Version 0.2.0,
display name ScreenShare; backend API 0.8.0/events remain unchanged. No server,
infra, deployment, backend CI or contract edits. Shared build/readme docs and
headless client workflow point at the new client. Legacy package/process names
are compatibility boundaries for already installed signed helpers.

See [scope](../../screenshare/README.md), [plan](../superpowers/plans/2026-10-10-screenshare-integration.md)
and [structured evidence](../verification/screenshare-integration-2026-10-10.md).

## 2026-10-11 — native codec and P1 implementation branch

`feat/native-codecs-p1`, based on `origin/integration` c27b8a6. Typed outgoing
H.264/HEVC/AV1 selection reaches SDK `TrackPublishOptions`; VP9 preferences migrate
to H.264, while receive interoperability stays intact. Native runtime capability
checks and signed receiver declarations govern H.264 fallback. RTC statistics
verify the actual encoder/codec; FFmpeg shutdown is awaited. Audio selection uses
SDK device GUIDs. X11/Windows selectors and X11 window IDs are resolved at start.
The UI consumes history cursors, reaction snapshots and all message attachments.

This branch is a draft implementation, not acceptance of the complete P0/P1 goal.
HEVC/GPU, Windows, hardware microphones/screens, sustained 120 FPS, adverse-network
coverage, full MinIO uploads and actual Arch installation remain unverified or
blocked. System audio and Wayland portal capture remain explicitly unavailable.
Detailed changes, measurements, regressions and operator steps are in the
[implementation report](../verification/native-codecs-p1-2026-10-11.md).


## 2026-10-11 — Flint GUI update, 0.2.1

Desktop-only three-way port from the supplied `flint-gui.zip`: preserve the
existing authenticated backend adapters, vault/session boundaries, history,
reactions, multiple attachments and native codec policy. Display branding is
Flint; crate, installed executables, update trust and profile identities remain
compatible. Chat timestamps use 24-hour `HH:MM`. Emoji use cached SVG artwork
and a renamed outline fallback because the existing software renderer cannot
render the supplied COLR glyphs. Editing focus, app volume and live settings
sliders are connected; playback volume retains release-only updates.

The server lacked the already-reviewed PR155 media request field and rejected
the P1 client declaration. Only those two merged Python files were staged into
an image derived from the actual running API, with its original image retained.
Activation verified zero LiveKit participants, API readiness, the field's
presence, and unchanged LiveKit/PostgreSQL/MinIO/Redis container IDs. No local
backend, contracts, migrations, shared CI or production secrets are changed.

Headless checks disable symbols/incremental copies and reuse caches; previews
write no snapshots by default. GitHub Actions/CI are skipped at the owner's
request. See [structured evidence](../verification/flint-ui-2026-10-11.md) for
actual commands, failed intermediate attempts, platform limits and publication.


## 2026-10-11 — Flint Android and palette update, 0.2.2

Owner explicitly enables Android and connected-phone acceptance. Client ownership
includes `screenshare/android/**`. Supplied phone UI uses the existing production
Rust adapters, Android Keystore and native Android LiveKit bridge. Desktop adds
supplied custom palettes; 24-hour time is retained and Android uses local time.
No backend/contract/infra or hosted-CI change; shared legacy profile/update names
stay compatible. ARM64 APK has its own stable signer and HTTPS update path.

[Structured evidence](../verification/flint-mobile-ui-2026-10-11.md) records actual
Windows/Linux/phone results, retained failures, bounded storage and remaining
physical/background/encoder acceptance. GitHub Actions/CI are skipped as requested.


## 2026-10-11 — Flint system application name, native 0.2.3

Client-owned packaging restores the reviewed signed Inno wrapper with Flint
Start menu/Installed Apps display names, static-CRT helper and current logo.
Verified updater metadata migrates the legacy display name, preserving exact
root/publisher/uninstaller checks. Windows PE product and portable Flint.exe are
Flint; Arch search metadata is explicit. Local existing shortcut renamed without
stopping its process. Existing signed Android 0.2.2 already labels itself Flint
and uses the normal production HTTPS API. No backend/contracts/CI edits.

See [structured evidence](../verification/flint-system-name-2026-10-11.md).

## 2026-10-11 — bounded Flint UI/session polish, 0.2.4

Retain the supplied Flint GUI and existing authenticated backend adapters.
Fix login checkbox, message action spacing, sticky chat/history anchoring,
software-rendered circular profile assets, Settings overlap/access and excessive
wheel amplification. Temporary keyring/network failures no longer erase the
nonsecret restoration marker. Secure vault/backend validation remain unchanged;
GNOME Keyring is an optional Arch dependency. No backend/contracts/Android changes.

See [structured evidence](../verification/flint-ui-session-2026-10-11.md) and
[operator instructions](../../screenshare/docs/UI_SESSION_UPDATE.md).

## 2026-10-11 — Android UI polish, 0.2.4

Port desktop UI/session fixes while retaining the supplied phone layout, touch
gestures and system/IME insets. Mobile at-bottom publishes explicit changes to
avoid its parent two-way default masking the real scroll position. Android
Keystore and production shared adapters remain unchanged. Separate compile-time
phone preview has synthetic data, distinct package/files/JNI and no backend Hub.
Final signed APK installed on the connected Samsung; visual checks only.

See [structured evidence](../verification/flint-android-ui-2026-10-11.md).
No desktop/backend/contracts/infra/production feed change.

## 2026-10-11 - Flint Arch identity

Package flint-chat, command flint, menu Flint. Official numerical flint stays
independent. Known-name helper migration/rollback and bounded archive validation
retain compatibility/profile identities. Real owned pacman fixture passed.
One manual name transition; existing signed 0.2.4 feed retained.
[Evidence](../verification/flint-arch-name-2026-10-11.md).

## 2026-10-11 — Uploaded Flint ZIP UI parity

Restored desktop/Android reference UI while retaining production adapters and contracts.
90 layout comparisons, 120 native regressions and isolated real API/chat adapter
scenario passed on Linux. Windows and physical Android remain unverified.
[Structured evidence](../../screenshare/docs/FLINT_ZIP_PARITY.md).

## 2026-10-11 — Native media previews, microphone check and profile gradients

Received attachments are categorized from their filenames before private download,
and recognized media suffixes survive cache creation. The new shared
`chat-preview-attachment(int)` Slint callback fetches previews separately from Save;
small supported media preloads in the active chat. Desktop and Android UI bindings
match the shared Rust adapter. Chat headers resolve both authors' usernames.
Desktop microphone testing uses selected-input FFmpeg PCM, a visible RMS meter and
windowless ffplay monitoring with cancellation/timeout cleanup. Software profile
pill backgrounds and palette swatches use alpha masks for rounded gradients.

[Structured local evidence](../../screenshare/docs/MEDIA_PROFILE_FIXES.md) records
native checks, synthetic media tests, rendered UI checks and unavailable Windows,
physical microphone and Android APK coverage.

## 2026-10-12 — Android UI and attachment actions 0.2.8

Bounded dialogs and compact navigation remain usable with a reduced viewport.
Media overlays take pointer precedence; existing download callbacks are now wired
on Android, and downloaded manual previews open without an extra tap. Playback
reset and stable chat rows prevent stale overlays and lost pointer actions. No
backend contract changes. [Structured evidence](../../screenshare/docs/ANDROID_UI_0.2.8.md)
records the failing baseline, short authorized headless review and APK build/signing.
Physical Android and desktop Windows/Linux tests are NOT RUN.

## 2026-10-12 — Windows/Linux attachment previews, 0.2.7

Client-owned draft/message attachment cards retain previews during upload, cache completed outgoing media only after size/hash verification, and open/play verified downloads after an explicit click. Background preload does not save or play. Additional attachments have index-aware preview/download callbacks; shared Android declarations retain the adapter ABI, with Android publication unchanged at 0.2.6. Backend/contracts unchanged. Tests skipped at the owner's request; see screenshare/docs/ATTACHMENT_PREVIEWS.md and its process evidence.

## 2026-10-12 — preserve attachment presses during refresh, 0.2.8

A bounded headless reproduction confirmed that progress-triggered ModelRc replacement swallowed an attachment mouse release. Client message, nested attachment/reaction, thumbnail and draft models now update in place when identity is unchanged; a conversation/order change still cancels the press. Old-chat preload attempts reset on conversation changes. Read-only backend inspection found all 15 ready attachment objects present with matching sizes and populated checksums; no backend/contract changes are needed for this defect. The owner authorized only the focused click/decode probe. See screenshare/docs/MEDIA_PREVIEW_REPAIR.md for retained red/green receipts and platform limits.

## 2026-10-12 — issue 167: current native call paths

The retired TypeScript audit was mapped to Rust/Slint. Compose development media
origin, incoming invitation delivery/notification/consent and receive mute routing
were repaired; settings navigation remains session-preserving. Physical Android
preview exposed and verified a viewport-inset fix. No production feed/deployment
was changed. [Structured evidence](../../screenshare/docs/ISSUE_167.md) separates
headless regressions, physical synthetic UI and unavailable real-media acceptance.

## 2026-10-12 — Windows/Linux audio and diagnostics, 0.2.9

Two distinct native OS peers reproduced a UI-thread mute panic after successful
bidirectional PCM. SDK controls now enter their owning Tokio context; receiver
diagnostics use live publication mute state. Real SFU tests passed both directions,
independent screen audio, mute/unmute, close/webhook/rejoin and stale-frame guards.
Bounded private JSONL adds connection/audio diagnostics without payloads or tokens.
[Structured evidence](../../screenshare/docs/CROSS_PLATFORM_AUDIO_0.2.9.md).


## 2026-10-12 — friends, public profiles and media 0.2.10

Fixed shared user search query, added session-safe profile appearance/image sharing and viewer, improved old/large photo and video previews, removed white swatch outline and reduced microphone-test buffering. Backend contract request and separate owner implementation retained. See [evidence](../../screenshare/docs/SOCIAL_MEDIA_0.2.10.md).


## 2026-10-13 — DDNS/media/Android/profile persistence candidate

Prepared on `fix/ddns-media-android-profiles` from `integration`; see [candidate behavior and Test Evidence](../verification/ddns-media-android-profiles-2026-10-13.md). Public LiveKit production configuration rejects fixed-IP signaling endpoints. Client changes retain own profile images in the account data directory, improve chat image previews, and continue Android calls after microphone consent with low-latency WebRTC audio. No HTTP/realtime schema, authorization, storage data or migration changes. Executor startup failed; compilation, local tests, physical acceptance and production deployment are **NOT RUN**. Merge/release remains pending verification.


### Follow-up: explicit merge without GitHub CI

User authorized merge to `integration` and requested no GitHub CI. Follow-up fixes cover native Android original-image decoding, actual microphone input selection, mute before initial publication, and ordered/cancelled avatar changes with stale-download rejection. Internal own-profile events now include image-intent revisions; no HTTP/realtime contract or migration changes. All intended local checks remain **NOT RUN** because the managed executor failed before exposing a shell. See the same verification report. Subsequent commits and the merge use `[skip ci]`; no runtime success or release acceptance is claimed.


2026-10-14: Android video color/FPS/JNI repair on fix/android-video-codecs-color-stability; evidence screenshare/docs/ANDROID_VIDEO_REPAIR.md. No backend contract change.

2026-10-14: System playback sharing repaired for Android/Windows, existing capture setting and RTC grant retained. Android SDK mixed input documented in screenshare/docs/STREAM_AUDIO_REPAIR.md; no backend contract change.

2026-10-14: Gallery stream verification exposed late desktop output activation; platform output now acquired before subscription. Android hardware encoder selection, preview cadence/background gates and numeric capture diagnostics; no backend contract change. See screenshare/docs/GALLERY_STREAM_REPAIR.md.

2026-10-14: Actual call diagnostics found Windows communications output on Virtual Audio Cable; client now selects normal system output before connection. Android cancellable 2-second FPS warmup retains original dimensions. No backend contract change. Evidence screenshare/docs/AUDIO_ROUTE_REPAIR.md.

2026-10-15: Linux Niri/Hyprland Settings now lists active monitors and Both; direct output capture starts without a portal picker. Separate call voice and screen audio players apply live percentage faders. No server/signaling contract change. Headless branch-compatibility and packaging evidence: screenshare/docs/FLINT_DIRECT_CAPTURE_PUSH_EVIDENCE.md. Live capture and playback remain unverified.

## 2026-10-17 — Stage C: bounded thumbnails and media workers

`fix/stage-c-bounded-media`, base `integration` 36c8fce. Client-only OC-05/OC-14:
32 MiB desktop / 16 MiB Android byte-accounted thumbnail LRU, real Slint row/card
viewport and half-screen prefetch, bounded replaceable decode work and explicit UI
reference release. Shared internal viewport callbacks and media epoch/revision are
added to both AppWindow declarations; authenticated download/hash/session contracts
remain unchanged. Original/fullscreen pixels retain separate ownership and quality.
Short FFmpeg/ffprobe work has cancellation, deadlines, bounded output and kill/reap;
original loading has its own bounded lane. Native Android thumbnails keep native
scaling plus a 96 MiB Rust fallback and per-job retriever cleanup.

PR #219/#220 remain open and are excluded from this branch. Android extra cards
from A need the corresponding per-card geometry callback when A is integrated;
C does not claim to fix OC-07. No backend, external API, release or deployment.
[Polish report and structured Test Evidence](../../screenshare/docs/BOUNDED_MEDIA_STAGE_C.md)
separate 331 Rust cases (after rerunning two corrected observer suites), 13 Android
headless cases, synthetic measurements, retained intermediate failures and native
Windows/Android NOT RUN. Default ignored fixtures remain unchanged.

## 2026-10-16 — etap B: OC-03 i OC-12

Baza `integration` 36c8fce; PR #219 nadal otwarty, bez jego zmian. Shared Hub
Windows/Linux/Android ma bounded control/interactive/transfer/snapshot lanes,
serializację kluczy, rezerwowane pule HTTP, session cancellation i descriptor epoch.
Reconciliation scala unread/compact/peer-read z freshness tickets (4 workery,
512 intents). Transport ACK używa applied cursor i zależności canonical,
z barierą snapshot/nowszy unread oraz replay od bezpiecznego kursora. Nonce,
weryfikacja plików i jedna nierozstrzygnięta wysyłka na rozmowę zachowane.
Zmiana wewnętrznej sygnatury realtime::run: dodatkowy watch applied cursor;
HTTP/realtime schema bez zmian. Backend, wersja i C–F nietknięte.

Linux Docker: 322 testy workspace PASS, 17 domyślnie ignored; po lock review
104 testy aplikacji ponownie PASS, osobno 2 PCM PASS, Clippy exit 0 z istniejącymi
ostrzeżeniami. Nowe pliki fmt PASS; globalny fmt FAIL również na bazie, residual
scan nie wykazuje nowych hunks. Windows i natywny Android NOT RUN. Harness 20 prób:
accept call mediana 84,911 → 0,793 ms, tekst 84,172 → 0,677 ms; 128 wiadomości
128 → 1 GET read-state. To nie pomiary natywnej aplikacji.
[Raport, pełne Test Evidence, benchmarki i instrukcje natywne](../../screenshare/docs/COMMAND_CONCURRENCY_STAGE_B.md).

## 2026-10-16 — etap A: załączniki Androida (OC-04, OC-07)

Baza integration `36c8fce`, po scalonym PR #218. Mobilny zapis pliku bez lokalnej
ścieżki uruchamia istniejące authenticated download, a jawna intencja save
przetrwa trwający preview/preload. UI Androida renderuje wszystkie załączniki
z indeksowanymi callbackami i poprawną wysokością. Wewnętrzny callback
`chat-save-attachment-requested` jest zadeklarowany w obu AppWindow; kontrakty
HTTP/realtime, backend i wersja pozostają bez zmian. OC-01/OC-02 tylko w regresjach.

307 testów Rust PASS (17 domyślnie ignored), 2 testy rzeczywistego mobilnego UI
na Linux PASS, syntetyczny E2E Hub/HTTP/verified download/fake SAF PASS, końcowy
Clippy exit 0 z istniejącymi ostrzeżeniami. Windows i natywny Android APK/SAF
NOT RUN. Pełny rustfmt FAIL także na plikach bazy; nowe pliki i mobilny zapis PASS.
[Raport, Test Evidence i kontynuacja B–F](../../screenshare/docs/ANDROID_ATTACHMENTS_STAGE_A.md).

## 2026-10-17 — Android media lifecycle, Stage D

OC-08/09/10: source-specific camera/screen generations span Rust/JNI/Kotlin,
immutable consent tickets, bounded serialized controls and confirmed UI states.
Microphone gain changes outgoing PCM before playback mixing and remains independent
of mute. SDK-owned room/track boundaries, consent, codec policy and existing screen
audio are preserved. No backend, contracts, version, deployment or OC-06 change.
See [Stage D implementation and Test Evidence](../../screenshare/docs/ANDROID_MEDIA_STAGE_D.md).
Physical Android/RTP and Windows acceptance remain NOT RUN; PR221 is not included.


## 2026-10-17 — PR #221: promotion A+C from the tested trial

Merge `8e8f288` preserves original C `16f2163`/`13a8b91` and integration `14a5b5a`.
A+C keeps sorted/bounded four-request preload with explicit Preview/Save intent,
indexed actions, per-extra-card Android geometry/prefetch and retained aspect ratio.
Real desktop/Android Slint covers 40 cards, >30 indices, eviction and 100/500 images.
Local Rust: 354 PASS / 0 FAIL / 17 default ignored; Android preview 15 PASS;
ARM64 check and Linux/Android Clippy PASS. Gradle compiles Java/Kotlin; JUnit
NO-SOURCE. Local C+#225 app suite: 118 PASS; its fixture is not in C's PR scope.
D/E/F branches are untouched. Future JNI must keep C thumbnailImage/thumbnailVideo
separate while E introduces process CallSession and F introduces static import ownership;
keep explicit mute alongside F Back. Exact order: #222 D, then #223 E, then #224 F.
[Polish report, SHA/diff manifest, receipts and platform limits](../../screenshare/docs/STAGE_C_PROMOTION.md).
No PR merge, deployment, release, version or CI change.


## 2026-10-17 — PR #222: tested C+D promotion

Code merge `9eab971` preserves D `d05a559`/`2de1980` and current C `75d95d3`.
PR222 is prepared as a stacked child of C while PR221 remains open. Source owners,
confirmed capture phases, camera/screen generation fencing and outgoing PCM gain
coexist with C viewport/cache, indexed actions and sorted preload ≤4 preserving
Preview/Save. New actual scheduler/UI + Android adapter regression covers blocked
decode, camera toggles and late results before/after reconnect/thumbnail epoch.
Local full Rust359 PASS (17 default ignored), mobile Slint16 PASS, JVM24 PASS,
ARM64 check/dev JNI link/unsigned APK and Clippy Linux/Android PASS. Global fmt
retains inherited debt; scoped comparison finds zero new debt. Temporary C+D+#225
app118 PASS and ACK standard/load/overlap100 each (300/300) PASS; fixture stays out
of D. No E/F sources or branch updates, no PR merge/release/deployment/version/CI
change. E must preserve C thumbnail JNI methods while moving RTC to process owner;
F later preserves E ownership and explicit mute alongside import lifetime/Back.
[Polish report, exact SHA, ABI, receipts and native/CI limits](../../screenshare/docs/STAGE_D_PROMOTION.md).

## 2026-10-17 — etap F: OC-11/13/15

Osobna gałąź od integration 14a5b5a, bez niescalonych C/D/E. Deadline complete
już poprawny; dodano testy rzeczywistego HTTP i uzgadnianie niepewnego POST przez
GET. Android Attachment ma współdzielony lease prywatnego importu; trwały journal
resume jest osobnym właścicielem. Statyczne JNI import* działa także bez Activity;
reset sesji niszczy callback/receiver pickera. Back respektuje stos warstw i zamyka
Friend requests. Kontrakty HTTP/realtime i wersja bez zmian. Zachować te lifetime
przy integracji FGS/Room z E i dekoderów z C/D.

ARM64, Gradle/JUnit i Clippy Linux/Android PASS; końcowa regresja Rust: 326 PASS,
1 FAIL snapshot ACK z B, 16 ignored. Wcześniejszy test kontrolny PASS, problem
intermittent nie jest naprawiony w F. Windows i natywny Android NOT RUN.
[Raport i Test Evidence](../../screenshare/docs/STAGE_F_UPLOAD_IMPORT_BACK.md).


## 2026-10-20 — Stage F: integracja z E po merge #223

Merge kodu `81a982a181d75b3f05b072f2f2aeae8bfa7451f2` zachowuje F `e5aeabf`
oraz integration/E `dc66df4`, razem z C/D i #225/#226. Sześć konfliktów rozwiązano
semantycznie; procesowy CallSession/FGS/Room i static ImportStore/leases współistnieją.
Nowa regresja: Rust377 PASS/17 ignored, JVM110 PASS, Slint21 PASS, ACK140/140;
ARM64/JNI, Gradle, Clippy i aktualny APK16KiB exit0. Android runtime/Windows NOT RUN.
[Raport, nazwy konfliktów i nowe dowody](../../screenshare/docs/STAGE_F_CONFLICT_RESOLUTION.md).
PR #224 nadal do oceny; ten etap nie scala go do integration ani nie wdraża produktu.


## 2026-10-25 — shared audio controls

Windows/Linux now scale decoded stereo PCM before playback; Android retains native per-track volume. Microphone preferences persist `audio_processing` with echo/noise/high-pass switches, bounded automatic gain strength, and a soft noise gate (-80..-20 dB threshold, 0..100% strength). `rtcConnect` carries initial processing/input gain; `rtcProcessing` updates the current Android owner without unmuting. Desktop processing uses explicit APM and bounded render references. Android screen mixing keeps HPF/gate/gain before the mixer and requires platform-only AEC/NS; unavailable or unconfirmed hardware activation is visible rather than falling back to processing shared music. No backend contract, version or release change. Test commands/results and native-device limits: `screenshare/docs/audio-controls-test-evidence.json`.
