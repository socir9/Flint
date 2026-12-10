# Flint Android Kotlin/Compose audit - findings matrix

> Streszczenie po polsku: pełna macierz ustaleń nowego klienta Kotlin/Compose wraz z portami
> poprzednich poprawek i statusami (VERIFIED / IMPLEMENTED / MEASURED / OPEN). Raport końcowy po
> polsku: `FINAL_REPORT.md`; środowisko i pomiary: `BASELINE_REPORT.md`.

Date: 2026-12-10. Base: `origin/integration` = `140eb93` (pinned). Working branch:
`work/android-kotlin-audit-20261209`. New client: `screenshare/android/kotlin` (applicationId
`dev.flint.kotlin`), shared RTC: `screenshare/android/platform/app/src/main/java/dev/flint`.

Environment: AVD `Flint_DeepDebug_API36_Root`, serial `emulator-5554`, API 36 x86_64 userdebug,
root confirmed with `adb root` (`uid=0(root) ... context=u:r:su:s0`), GPU `swiftshader_indirect`,
`simpleperf` and `perfetto` present in `/system/bin`.

Statuses: VERIFIED (criterion + commit + evidence), IMPLEMENTED (not fully validated),
MEASURED (number recorded, no change needed), OPEN (not addressed), NEEDS-DEVICE.

## New-client findings

| # | Pri | Symptom | Evidence | Cause / hypothesis | Scope | Status |
|---|-----|---------|----------|--------------------|-------|--------|
| K1 | P1 | Re-saving a downloaded attachment failed with `Cannot save attachment` (JVM/Windows; `File.renameTo` does not replace an existing destination) | `OrbitApiTest.downloadChecksIntegrityBeforeReplacingFile` failed at `OrbitApi.kt:353` before the change | Non-atomic replace | Media save | **VERIFIED** `0841774`; test now passes |
| K2 | P1 | `:app:assembleRelease` failed: lint crashed with `IncompatibleClassChangeError` in `NonNullableMutableLiveDataDetector` while analysing `AttachmentMenu.kt` | `lintVitalAnalyzeRelease` stack trace | AGP 8.7.3 lint + Kotlin 2.2 UAST incompatibility in one detector | Build | **VERIFIED** `ebde73d`; `assembleRelease` BUILD SUCCESSFUL; only that detector is disabled |
| K3 | P3 | Shared `ImportStoreTest.regression` failed on Windows: reads Linux-only `/proc/self/status` | `NoSuchFileException` at `ImportStoreTest.java:37` | Diagnostic line, not an assertion | Shared test | **VERIFIED** `ca6edc6`; shared suite 124/124 |
| K4 | P2 | Realtime event merge rescanned, re-hashed and deep-compared the whole history per event | benchmark below | `filter` + `distinctBy` + `!=` over n messages | Chat sync | **VERIFIED** `598b18a`; `ChatMergeTest` 9/9; 10k: 605 -> 30 us append, 446 -> 4 us unchanged |
| K5 | P2 | Material `ColorScheme` rebuilt on every state emission (not `remember`ed), invalidating every theme reader | `FlintApp.kt:59` before | No remember | Whole UI | **IMPLEMENTED** `176580e`; scheme now remembered by `(light, accent)` |
| K6 | P2 | After signing out during a send/import, the next session could stay with `sending`/`importing` stuck true (read-only composer) | `signOut()` reset omitted the flags while `epoch++` made the job's `finally` skip | Epoch-guarded reset without clearing | Composer | **VERIFIED** `176580e`; `FlintUiTest#signingOutClearsAnInFlightComposerState` on emulator |
| K7 | P2 | Composer in conversation B was read-only while a send ran in conversation A | single global `sending` boolean | Global flag | Composer | **VERIFIED** `5627d5f`; `sending: Set<String>` + `FlintUiTest#sendingInAnotherConversationKeepsThisComposerUsable` (18-test suite) |
| K8 | P3 | A corrupt/undecryptable stored session made every launch fail with a generic notice | `SessionStore.read` throws; nothing clears the file | Unrecoverable state never dropped | Session restore | **VERIFIED** `176580e`; `OrbitApiTest.aCorruptStoredSessionIsDiscardedInsteadOfFailingEveryLaunch` |
| K9 | P3 | A cancelled history request could clear the spinner of a newer one; a failed first page showed the empty-chat greeting with no retry | `select()` finally guarded only by conversation id | No request token, no error state | Chat history | **VERIFIED** `c4fbf47`; `historyRevision` + `historyError` + Retry; `FlintUiTest#failedHistoryShowsAnErrorWithRetryInsteadOfTheGreeting` |
| K10 | P3 | Presence dot was colour-only for accessibility | `Avatar` drew an unlabelled dot | Missing semantics | A11y | **VERIFIED** `c4fbf47`; `FlintUiTest#presenceIsExposedToAccessibility` |
| K11 | P2 | Claim: the 960x540 frame copy on the UI thread is a P2 | `FramePreview` tick runs on the main looper | 2 MB copy per frame | Call preview | **MEASURED / downgraded**: `MediaCopyTest` = 0.37 ms per copy on this AVD (debug), ~1.5% of the UI thread at 40 fps; not worth a risky refactor without a real call |
| K12 | P2 | Fresh 2 MB `ByteArray` per emitted frame (up to 60 fps) | `AndroidVideoEngine.kt` `GpuFrames.renderLatest` | GC churn | Video receive | **VERIFIED** `50250eb` - bounded `FramePool` + consumer recycling; GC events per 20 s in the two-client video call: 14 -> 0 (`FramePoolTest` 3/3) |
| K13 | P3 | Media files opened in the viewer stayed in `cacheDir/media/<owner>` forever; orphaned draft imports survived process death | `FlintModel.open/closeMedia`, `stage` | No explicit cache lifecycle | Storage | **VERIFIED** `b8428c1` - file deleted on close/sign out/clear (guarded by a pending-save counter), staged imports cleared on start; `FlintUiTest#orphanedImportFilesAreClearedOnStart` |
| K14 | P3 | Shared media grid issued one `GET messages/{id}` per visible cell with no cache, sharing the 2-permit preview semaphore | `ChatPages.kt` `produceState`, `FlintModel.sharedAttachments` | No memoisation | Shared media | **VERIFIED** `b8428c1` + `ba3117b` - bounded LRU keyed by message id and a separate 2-permit semaphore |
| K15 | P3 | Messages older than the newest page keep stale edited/deleted content after cross-device changes | `synchronize()` window merge | No per-id reconciliation | Chat sync | **ACCEPTED (documented)** - the realtime socket delivers only event type strings, so the client cannot know which older message changed; plan: per-id payloads, then reconcile. `mergeLatestPage` keeps the existing window semantics |
| K16 | P3 | Incoming call while the app is in the background was cleared from the UI and had no notification | `setForeground(false)` cleared `incoming` | Missing incoming-call notification | Calls | **VERIFIED** `67515c3` - invitation survives backgrounding, `IncomingCallNotifier` with Answer/Decline, cancelled on answer/decline/expiry/foreground; `FlintUiTest#aRingingCallInTheBackgroundPostsAndClearsItsNotification` |
| K17 | P3 | Touch targets below 48 dp (attach 32 dp, send/mic 39 dp); login error text is not a live region | `ChatScreen.kt`, `Credentials.kt` | Design | A11y | **VERIFIED** `b8428c1` - 48 dp targets with unchanged visuals, polite live regions; `FlintUiTest#composerControlsOfferAccessibleTouchTargets` |
| K18 | P2 | `importing` was a global flag (a file import in A blocked the composer in B) | same family as K7 | Global flag | Composer | **VERIFIED** `69112bd` - `importing: String` (conversation id) + `importingHere`; `FlintUiTest#importingInAnotherConversationKeepsThisComposerUsable` |
| K19 | P3 | Volume sliders allowed 150% but the engine clamps input to 100% (`MicrophoneGain.percent`) and remote volume to 0..1 | `OtherScreens.kt` Volume, `RealtimeBridge.rtcVolumes` | UI range wider than engine | Settings | **VERIFIED** `77511e1` - slider 0..100, stored values displayed clamped |
| K20 | P3 | With "Remember me" on, a keystore failure while persisting the refresh cookie failed an otherwise successful login | `OrbitApi.newAccess` wrote before setting `access` | Persistence treated as fatal | Login | **VERIFIED** `4f28a42`; `OrbitApiTest.aFailedSessionWriteDoesNotFailTheLogin` |

## Shared-module ports (from the archived 0.2.30 branch)

The archive ref `refs/archive/release-flint-0.2.30-20261209` (`baefca3`) is preserved in
`I:\OrbitChat-cache\archives\flint-release-0.2.30-20261209.bundle`. Classification of its 78 unique
commits: 0 apply to the Compose client, 5 apply to the shared platform RTC module, 57 are Slint-only,
16 already solved on the new base.

| # | Pri | Port | Commit | Status |
|---|-----|------|--------|--------|
| S1 | P2 | Bulk row flip of the GL readback (`FlipRows.kt` + test) | `a3a954e` | **VERIFIED** - `FlipRowsTest` 3/3, shared suite 124/124 |
| S2 | P2 | High-pass coefficient cache + envelope reuse | `9b47f6e` | **VERIFIED** - `AudioProcessingSettingsTest` 8/8, `MicrophoneGainTest`, `MixedMicrophoneProcessingTest` |
| S3 | P2 | Local preview frame handed out once under a lock | `176580e` | **IMPLEMENTED** - compiles in both consumers, shared suite green; needs a real call to observe `localVideoFrames` |
| S4 | P2 | Bounded `FramePool` + consumer recycling | not ported | **OPEN** - see K12 |

## Scale scenarios (emulator, debug build)

`ChatScaleTest` (one cold process per scenario, `emulator-5554`, swiftshader):

| Messages | First frame | Scroll to oldest | Scroll back | 10 keystrokes at oldest | 10 keystrokes at bottom |
|----------|-------------|------------------|-------------|------------------------|------------------------|
| 100 | 1449 ms | 425 ms | 151 ms | 2391 ms | 1564 ms |
| 1000 | 1488 ms | 427 ms | 158 ms | 2361 ms | 1582 ms |
| 10000 | 1449 ms | 411 ms | 157 ms | 2392 ms | 1531 ms |

Interpretation: the history size does not change the cost (all values within noise). An earlier run
that measured 10k first suggested a 1.5 s vs 0.25 s regression; isolating one process per scenario
and a warm-process repeat (`set_content` 1260 -> 271 ms after warm-up) showed it was process
warm-up, not O(n) in the client. These are debug-build emulator numbers, not release FPS.

## RTC / media / concurrency review (independent subagent, reconciled 2026-12-10)

Full frame path (remote): `RealtimeBridge.onFrame` -> `GpuFrames.offer` (retain/latest) ->
`renderLatest` (GL draw + `glReadPixels` + flip + `emit`) -> `AtomicReference frame` ->
`frame()` (`getAndSet(null)`) -> `FramePreview` (Bitmap copy). Local: `localFrame` + counter pair
under `localFrameLock` -> `localFrame()` handed out once.

| # | Pri | Finding | Evidence | Status |
|---|-----|---------|----------|--------|
| F1 | P1 | Answering invitation B while call A is connected orphaned A's room/mic/FGS; controls targeted B and failed | `FlintModel.answer`/`join` guard `current.connected`, `discardCall` owner check | **VERIFIED FIX** `c1f51c3` - A is discarded and ended before B connects |
| F2 | P2 | Outgoing call started while an invitation rang: double ring/dialog | `startCall` did not touch `incoming` | **VERIFIED FIX** `c1f51c3` - invitation hidden and declined |
| F6 | P2 | `FramePreview` polled forever while the window was invisible; a tick during transient invisibility never re-posted | `OtherScreens.kt` tick guard | **VERIFIED FIX** `106a382` - `isShown` guard + window/visibility restart |
| F7 | P2 | Any permission result (camera 74, notifications 76) resolved the pending microphone wait | `FlintActivity.onRequestPermissionsResult` ignored the code | **VERIFIED FIX** `c1f51c3` - only code 75 |
| F8 | P2 | Bridge error from the volume slider threw out of a Compose callback | `FlintModel.setVolume` called `bridge` outside `action` | **VERIFIED FIX** `106a382` - guarded `action(report=false)` |
| F4/K12 | P2 | 2 MB `ByteArray` allocated per emitted remote frame (~130 MB/s at 60 fps) | `AndroidVideoEngine.renderLatest` | **VERIFIED FIX** `50250eb` - pool + recycling measured in a real two-client call: GC 14 -> 0 per 20 s |
| F5 | P2 | Identity-based newness (`pixels !== previous`) is correct only while buffers are never reused | `OtherScreens.kt` | **VERIFIED FIX** `50250eb` - identity check removed; both preview sources hand each buffer out exactly once |
| F9 | P2 | Full LiveKit teardown runs synchronously on Main under the bridge monitor | `RealtimeBridge.close/releaseResources` | **VERIFIED FIX** `67515c3` - release chain on a daemon worker; call-end main-thread block 34/47/49/35 ms -> **2 ms** (worker 43 ms), 4 cycles on emulator-5554 |
| F10 | P3 | Codec enumeration/encoder factory creation on Main | `rtcCodecs`, `encoderCodecs` | **VERIFIED FIX** `ba3117b` - decoder codec list cached per process (one EGL/factory creation instead of one per join); encoder-factory creation at video start stays a smaller follow-up |
| F11 | P3 | "Fullscreen" only hid the overlay | `CallScreen` | **VERIFIED FIX** `54cd59d` - hoisted flag hides the toolbar and drives immersive system bars; `FlintUiTest#fullscreenHidesTheToolbarUntilItIsLeft` |
| F12 | P3 | A stale frame can be published after close | `RealtimeBridge.close` clears after workers can emit | **OPEN** |
| F13 | P3 | GPU objects leak when the cleanup post is rejected | `AndroidVideoEngine.close` | **ACCEPTED (documented)** - the current tradeoff is already regression-tested (`rejectedCleanupHandlerStillQuitsAndRecordsUncertainGpuRelease`: threads quit, root released, failure marked uncertain); never releasing root would leak the EGL context for the process lifetime |
| F14 | P3 | Invitation expiry was not tracked locally | `CallInvite` had no `expires_at` | **VERIFIED FIX** `06ed61a` - expires_at parsed, stale invites filtered and the dialog dropped at its deadline (`CallInviteTest` 2/2) |
| F15 | P3 | FGS notification starts as "Microphone muted" | `CallForegroundService` | **ACCEPTED (documented)** - the call starts muted by design, so the initial text is accurate and is updated on the first microphone change |
| F16 | P3 | Back on the call screen ended the call while Home kept it | `FlintApp` BackHandler | **VERIFIED FIX** `06ed61a` - Back is consumed during a call (`FlintUiTest#backKeepsAConnectedCallInsteadOfFinishingTheActivity`) |
| F17 | P3 | Dead input-route integration; `stopMicrophoneTest` no-op | `CallSession.audioRoute`, `FlintActivity` | **DECISION (deferred feature)** - the shared engine supports input selection but the Compose client has no device-picker design; plan: a Settings section listing `AudioManager` input devices and calling `audioRoute`. Not a regression of the audit scope |
| F18 | P3 | 5 s FGS acknowledgement timeout ends the call | `CallSession.requireForeground` | **ACCEPTED (documented)** - a call cannot legally capture audio without a foreground service, so ending it is safer than retrying invisibly; codified by `CallSessionTest#foregroundAckIsRequiredAndTimeoutIsExactlyFiveSeconds` and `SdkTeardownTest#timeoutRetainsOriginalCancellationAfterRoomReleaseFailure`. A retry-once-before-ending variant remains a possible follow-up |
| F19 | P3 | Capturer can be released while its audio callback is in flight (hypothesis) | `StreamAudio` | **IMPLEMENTED** `261819e` - callback registers in an `AtomicInteger` (with a closed re-check) and the cleanup drains it with a 1 s bound before `releaseAudioResources()`; no mutex, so no deadlock. Shared suite 128/128 including the latch-based regression `theCapturerIsNotReleasedWhileItsCallbackRuns` (blocked capturer callback, close on another thread, release asserted to wait). |
| F20 | P3 | Render thread read `CallSession.ownership` 60x/s | `isRtcPreviewVisible` | **VERIFIED FIX** `66b4b83` - @Volatile activity reference read without the lock (a cached boolean was rejected: the value tracks live lifecycle/model state); instrumentation 31/31 on emulator-5556 |

Ruled out by the review (with reasons): missing mediaProjection FGS (LiveKit AAR provides it),
wrong colour order/flip/stride, `VideoFrame` leaks on normal paths, lock-order deadlocks,
`ConcurrentModificationException` on `remoteSound`, `AtomicReference` ABA today, suspend calls
under a JVM monitor, identity checks hidden in `derivedStateOf`, frames dropped by the identity
check today.

## Two-client call scenario on the local stack (2026-12-10, later round)

Local compose stack (Postgres/Redis/MinIO/LiveKit/API) with controlled accounts and a debug build
pointed at it (`-PflintLocalStack=true`; production origins stay the default). Two AVD instances
(emulator-5554 = A, emulator-5556 = B). Evidence: `E:\Temp\opencode\evidence\two-client-call.md`.

| # | Pri | Criterion | Result | Status |
|---|-----|-----------|--------|--------|
| C1 | P1 | Login against a real backend works | Both clients signed in and reached Home | **VERIFIED** |
| C2 | P1 | A chat message reaches the server and the peer | "Hello world from A" stored and read back as B | **VERIFIED** |
| C3 | P1 | Two clients connect a real call | Both "Connected"; LiveKit logged UDP ICE for both and MICROPHONE tracks published | **VERIFIED** |
| C4 | P1 | Reconnect during a call | Airplane mode 12 s -> "Connecting…", restore -> "Connected", call alive | **VERIFIED** (emulator) |
| C5 | P1 | Close the call | End call -> both clients Home, server record "ended" | **VERIFIED** |
| C6 | P1 | Answer a second invitation during an active call (F1 fix) | A answered C -> B's call ended (B Home, server "ended"), A connected to C | **VERIFIED** at runtime |
| C7 | P2 | Video frames reach the peer | Screen share refused: "No confirmed common codec. Select H.264 or update the receiver." (no hardware H.264 encoder on the AVD); camera did not start | **NEEDS-DEVICE** (emulator limitation, documented) |
| C8 | P3 | Audible audio | Not checkable without a human listener; publication and ICE verified instead | **NOT VERIFIED** |

## Video path end to end (2026-12-10, later round)

The screen-share refusal was a codec-capability bug, not an emulator dead end (fixed in
`50250eb`, together with the frame pool):

- `nativeEncoderCodecs` listed codecs from a hardware-only factory while the publish path
  uses `DefaultVideoEncoderFactory` (hardware preferred, software fallback).
- The codec choice only tried `h264`. This AVD has no H.264 encoder at all (hardware or
  software: WebRTC's software factory offers VP8/VP9), so the client now tries
  `h264 -> vp8 -> vp9` and picks the first codec supported by the sender and every receiver.

Result on the two-client call (A shares the screen, B receives), verified by pixel analysis of
B's screenshot because the call window captures appear dark: A logged
`encoder codec=VP8`, B logged `decoder codec=VP8 implementation=VideoDecoderFallback`, and the
preview area of B went from all-black (max channel value 23) to bright content (max 255) once
the shared app was in the foreground. The full path
`GpuFrames -> ByteArray -> FramePreview -> Bitmap` is therefore exercised with real frames.

Frame pool measurement in the same call (screen share of an animating stopwatch, 20 s window,
B's logcat): before `50250eb` 14 GC events with 2 MB large-object-space churn and 1.5-6.3 ms
pauses; after, 0 GC events, with the video still displayed.

## K15 end-to-end verification (2026-12-10, after 3dd3f8f)

On emulator-5554 (A, flint_test_a) in the A-B conversation: scrolled to the top, tapped
"Load earlier messages" (older page loaded, `k15 seed 009`/`008` visible), then edited
`k15 seed 008` from a second REST session as flint_test_b (`PATCH /messages/{id}` -> 200).

UI after the realtime event: `k15 E2E EDITED` visible, `k15 seed 008` gone, neighbour
`k15 seed 009` still visible (no scroll jump). Before the fix the same procedure left the old
text on screen (reproduced earlier by the K15 subagent). The fix reconciles the loaded row by
the `message_id` from the event payload.

## Audio automated check - environment-limited (2026-12-10)

Researched with evidence, not executed. What is verified today: JVM audio tests
(MicrophoneGainTest, AudioProcessingSettingsTest, MixedMicrophoneProcessingTest,
StreamAudioDisposalTest including the new drain test), LiveKit publication of MICROPHONE tracks
in the two-client call, and ICE connectivity. The emulator gRPC `injectAudio` is accepted but
delivers silence on this build; the host-microphone path delivers real audio but is not
deterministic. The recommended objective check - two-client screen-audio with an in-app tone and
FFT analysis of the receiver playout captured via gRPC `streamAudio` - needs an in-app tone
trigger and a gRPC client, which were not built in this session.

Minimal manual test and acceptance criteria:
1. Two clients (A, B) in a call on the local stack; A unmutes and speaks, B listens.
   PASS: B hears A; muting A silences it; B hears A after a reconnect.
2. Screen-audio: A shares the screen with "Capture device audio" while a tone/music plays on A.
   PASS: B hears the tone; `rtcState.screenAudioNonzero` grows on B.
3. Objective variant (when tooling exists): capture B playout with gRPC `streamAudio`, FFT must
   show the dominant tone peak (e.g. 1 kHz) - proves transmission, not subjective quality.

Limits: emulator speaker is virtual, the gRPC tap reads digital output, and speech quality,
echo or AGC behaviour still need a human.

## Slint consumer - native x86_64 build plan (not attempted to completion)

The ARM-translation run was attempted and panicked in the `jni` crate (see
`E:\Temp\opencode\evidence\slint-consumer-run.md`). The native x86_64 path is possible in
principle but was not completed in this session:
1. `rustup target add x86_64-linux-android` (target absent today; rustup can fetch it).
2. Install Android NDK 27.2.12479018 into `E:\Android\SDK` (no NDK, no cmdline-tools/sdkmanager
   present; the repo script `scripts/build-native.ps1` expects `$SDK/ndk/27.2.12479018`).
3. `CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER=<ndk>/toolchains/llvm/prebuilt/windows-x86_64/bin/x86_64-linux-android28-clang.cmd`,
   `ANDROID_NDK`, `ANDROID_JAR`; then `cargo build --offline --locked --target x86_64-linux-android --release --lib`
   in `screenshare/android`.
4. Copy the `.so` to `platform/app/src/main/jniLibs/x86_64/`, widen `abiFilters`, rebuild the APK.

Why not done: step 3 builds Skia from source through `skia-bindings` for the new target
(`i-slint-renderer-skia`), which is a multi-hour build even on strong hardware, and this session had
already run out of budget. Acceptance: the Slint UI renders on the x86_64 emulator and a call
from its UI reaches the local SFU.

## Audio FFT check - exact implementation plan (not executed)

Preconditions verified: the receiver playout can be captured objectively with the emulator gRPC
`streamAudio` (a `tinyplay` tone was captured with a clear ~436 Hz peak), and the screen-audio
path already exposes `rtcState.screenAudioFrames/screenAudioNonzero` on the receiver.
What is missing is a deterministic tone inside the sender app:
1. Add a debug-only tone trigger (e.g. an intent extra `dev.flint.TONE_HZ=1000` handled in
   FlintActivity) that plays a 1 kHz `AudioTrack` loop (USAGE_MEDIA) while the call is up.
2. On the sender: share the screen with "Capture device audio" (Settings toggle).
3. On the receiver: poll `rtcState` for `screenAudioNonzero` growth.
4. On the host: capture the receiver playout with the gRPC `streamAudio` client (token in
   `%LOCALAPPDATA%\Temp\avd\running\pid_<qemu>.ini`), then FFT the WAV.
Acceptance: dominant peak at the tone frequency (SNR clearly above the noise floor) AND
`screenAudioNonzero` strictly increasing on the receiver. This proves transmission, not
subjective quality.

## Slint consumer - now RUNNING natively on x86_64 (2026-12-10)

The NDK r27c was installed manually, the x86_64-linux-android Rust target added and
`libflint_android.so` built for x86_64 (3m13s), copied to `jniLibs/x86_64`, and `abiFilters`
widened to `arm64-v8a, x86_64`. The signed release APK was installed on emulator-5556 and
`dev.flint/.FlintActivity` runs natively: process alive, no crash, window focused, UI renders
(evidence: `E:\Temp\opencode\evidence\slint-native-x86_64.md`, screenshot `slint-native.png`).
This supersedes the ARM-translation jni panic for the x86_64 case. The 58 MB prebuilt `.so` is a
build output and is not committed; rebuilding it needs the NDK setup above.

## FFT audio check - EXECUTED (2026-12-10)

Two clients (A = emulator-5554, B = emulator-5556) in a call on the local stack, A sharing
the screen with "Capture device audio" enabled (confirmed in shared_prefs), 1 kHz tone looped
from the debug trigger (`--ei dev.flint.TONE 1000`, AudioTrack USAGE_MEDIA started).
B playout captured through the emulator gRPC `streamAudio` client
(`E:\Temp\opencode\emu-grpc-probe\capture_output.py`, token from `running/pid_24988.ini`,
port 8556) and analysed with a Goertzel spectrum (`E:\Temp\opencode\fft\analyze.py`).

| Run | Frames | RMS | Dominant peak | Magnitude at 1 kHz |
|-----|--------|-----|---------------|--------------------|
| Tone + screen share | 384 479 | 670.0 | **1000 Hz** | 457.8 |
| Control: sharing stopped, tone still local on A | 383 039 | 0.0 | none | 0.0 |

The control excludes a local source or a false positive: with the same tone still playing on
A but no screen-audio transmission, B''s playout is silent. Raw WAV files and the spectrum CSV
are kept next to the analysis script. This proves audio transmission objectively; subjective
audibility and speech quality still need a human.

## Physical device validation - baseline (2026-12-10)

Samsung SM-S938B (`R3CY403Z6EP`), Android 17 (SDK 37), arm64-v8a, Adreno, ~11.4 GB RAM,
120 Hz display modes. The installed pre-existing app was the Slint client (`dev.flint`); the
Kotlin/Compose client (`dev.flint.kotlin`) was built from HEAD and installed alongside it.

| Metric | Value |
|--------|-------|
| Cold start (`am start -W`) | 264 ms (WaitTime 265 ms) |
| Warm start | resumed, 0 ms (WaitTime 3 ms) |
| TOTAL PSS / RSS | 162 MB / 283 MB |
| Java heap / native heap | 14.2 MB / 11.2 MB |

Evidence: `E:\Temp\opencode\evidence\phone-baseline.md`. Emulator comparison: emulator numbers
exist for first composition in the Compose harness (1450-1550 ms cold, process warm-up bound) but
no `am start -W` figures, so the phone is the first real startup baseline.

## Physical device - chat scale (2026-12-10)

`ChatScaleTest` on the phone (Android 17, after bumping espresso-core to 3.7.0, which fixed
`NoSuchMethodException: InputManager.getInstance`):

| Messages | First frame | Scroll to oldest | Scroll back | 10 keystrokes at oldest | at bottom |
|----------|-------------|------------------|-------------|------------------------|-----------|
| 100 | 120 ms | 106 ms | 107 ms | 1554 ms | 1355 ms |
| 1000 | 105 ms | 98 ms | 91 ms | 1529 ms | 1312 ms |
| 10000 | 280 ms | 162 ms | 83 ms | 1595 ms | 1463 ms |

Same conclusion as the emulator: no history-size dependent cost. Evidence:
`E:\Temp\opencode\evidence\phone-chat-scale.md`.

## Physical camera - verified (2026-12-10)

Diagnosis: the codec gate required a non-empty receiver list, so camera capture in a room
without a media peer was rejected before `setCameraEnabled` (no HAL client, no encoder).
Fix `8b6ccce` treats an empty room as no codec constraint; regression
`MediaIsolationTest#cameraStartsWhenNoRemoteParticipantHasJoinedYet` is red without it and green
with it (shared 129/129).

On the phone after the fix: control "Turn camera off", Camera HAL client `dev.flint.kotlin`
(Camera ID 1), and `encoder codec=H264 implementation=HardwareVideoEncoder` - the real hardware
encoder. Only the default (back) camera could be exercised: the client has no front/back switch.
Evidence: `E:\Temp\opencode\evidence\phone-camera.md`.

## Realtime recovery - verified on the physical phone (2026-12-10)

Symptom reported: client B (emulator) did not show an incoming invitation. Server evidence: the
WebSocket endpoint was accepted and the phone client receives events (FlintEvents log shows
connection.ready, friend.*, conversation.created, message.created and call.state_changed with
increasing sequence). The phone client then received a REST-initiated invitation from
flint_test_b: the dialog appeared, Answer led to "Connected", End returned to Home and the server
record moved to "ended". So the delivery/accept/end cycle works on a real client; B's failure was
not reproduced (that emulator instance had also stopped accepting text input, so it is treated as
an instance defect, to be rechecked on a fresh emulator, not as a server bug).

Added a compact `FlintEvents` debug log of each realtime event type and sequence to make future
delivery problems diagnosable from logcat.

## Realtime recovery - root cause (2026-12-10)

The missing invitation on the emulator was NOT a realtime defect. With the FlintEvents sync
diagnostic: `sync user=01a25d61-6555-... ringing=<call>/caller=01a25d61-6555-... handled=false
expired=false incoming=null`. The emulator client was signed in as the SAME account (flint_test_a)
that was placing the call, and a client correctly ignores its own outgoing call. The WebSocket
was accepted, events were delivered, and the phone client completed an invite/answer/end cycle.

Action for the two-participant test: sign the emulator out and in as flint_test_b. The
FlintEvents diagnostics (event type/sequence and the sync decision) stay as debug-level logs.

## PASS 1 closed through real clients (2026-12-10)

After signing the emulator client in as flint_test_b (the earlier failure was that client
running as the caller's own account):
- Invitation delivered in B's UI (dialog "flint_test_a / Voice or video call / Decline / Answer").
- Decline tapped at the dialog's exact bounds -> server record state "declined".
- On the phone: Answer -> "Connected" -> End -> server "ended".
- WebSocket traced: handshake accepted, events delivered with increasing sequence (FlintEvents).
A previous ambiguous tap was proven to have hit Answer (record "accepted") and was ended before
the successful Decline run.

## PASS 2 - two-participant media on the phone (2026-12-10)

Phone A (SM-S938B) and emulator B in the same call, both "Connected" in the UI.
A turned its camera on: A logged `encoder codec=H264 implementation=HardwareVideoEncoder`
(real Snapdragon encoder) and B logged `decoder codec=H264 implementation=VideoDecoderFallback`,
i.e. the camera video was published by A and received/decoded by B.

## PASS 2 - two-way media (2026-12-10, continuation)

In the same phone A / emulator B call:
- Reverse video: B turned its camera on, A logged `decoder codec=VP8` (B encodes software VP8,
  A the hardware phone decodes it).
- Audio: both participants unmuted; the LiveKit SFU logged MICROPHONE audio tracks from both
  identities (A ...6555..., B ...65a4...) plus B's CAMERA video track.
So audio and video are published by both sides and decoded by the peer.

## PASS 2 - screen share with device audio (2026-12-10)

On the phone (A) in a call with emulator B: screen share started (consent "Dalej" -> app picker -> "Aparat"), and the LiveKit SFU logged BOTH tracks from A:
`video SCREEN_SHARE` and `audio SCREEN_SHARE_AUDIO`.
The receiver-side FFT capture is still pending: the emulator gRPC token file (`running/pid_*.ini`)
was not present when the capture was attempted, so `capture_output.py` could not authenticate.
Next: restart the emulator with `-grpc-use-token false` (or read the token while fresh), replay
the tone and capture B's playout for the FFT with a no-tone control.

## Review of 580145b (camera switch) - findings to address

The independent review found no P0/P1 but two P2s:
1. Device-id mapping is not portable: `switchCamera` flips hard-coded "0"/"1", while the initial camera is chosen by `CameraPosition.FRONT` and camera ids differ per device (and Camera1 uses names like "Camera 0, Facing back"). The first tap can be a visible no-op or never reach the front camera. Fix: toggle `CameraPosition.FRONT/BACK` (or enumerate cameras) instead of hard-coded ids.
2. A failed or superseded `rtcVideo` can leave the capture fence in "requested", so the UI shows the camera as active while nothing captures; `captureGeneration` is model-local and not seeded from `rtcState`.
Also P3: the UI test only asserts that the control renders and is clickable (the click's coroutine fails with "Wait for the media connection"), and there is no test for the `device` payload or generation ordering.

Status: camera switching is IMPLEMENTED but NOT VERIFIED on a device; the mapping fix above is required before it can be called correct.
