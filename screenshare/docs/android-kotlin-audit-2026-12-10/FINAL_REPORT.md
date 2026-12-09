# Flint Android Kotlin/Compose client - final audit report

Date: 2026-12-10. Branch `work/android-kotlin-audit-20261209` in `I:\orbi chat`.

- Audit base: `origin/integration` = `140eb934a05a80898311593ffa0c921e14f23261` (pinned; also
  `43f02f2` new Kotlin client + `140eb93` legacy login/drawer fixes).
- Last code commit: `4f28a42d4b161b3c304fc980bd90f2397181a9e1`; the APKs below were built from that
  code state. Documentation commits follow on top of it; the actual session HEAD is recorded in the
  handoff (`E:\Temp\opencode\handoff\HANDOFF-2026-12-10-android-kotlin.md`) because a report inside
  git cannot name its own commit.
- Worktree: only the untracked build output `screenshare/android/preview/target/` besides the
  audit commits. `local.properties` (SDK path) is git-ignored.

Full findings with statuses, commits and measurements: `FINDINGS_MATRIX.md`.
Environment, baselines and numbers: `BASELINE_REPORT.md`.

## Preserved previous work

The old branch `release/flint-0.2.30` (head `baefca3`, 78 unique commits over the base) was archived
before anything else and then removed locally (only that branch):

- Bundle: `I:\OrbitChat-cache\archives\flint-release-0.2.30-20261209.bundle`
  (58 212 698 bytes, SHA-256 `56ECE303F51529CFA2ABAE8D951FE7C7D542B1951FC775345C5260DA6F384162`).
- Refs inside: `refs/heads/release/flint-0.2.30`, `refs/archive/release-flint-0.2.30-20261209`
  (both `baefca3`) and `refs/archive/stash-ac98415-20261209` (`ac98415`).
- `git bundle verify` -> "records a complete history", "the bundle is okay".
- Restore check in a separate bare clone: the branch ref resolved to `baefca3`; the stash ref was
  additionally fetched from the bundle and resolved to `ac98415` ("On integration: pre-sync local
  deletions (docs/scripts) 2026-12-08").
- Restore command:
  `git fetch I:\OrbitChat-cache\archives\flint-release-0.2.30-20261209.bundle refs/heads/release/flint-0.2.30:refs/heads/release/flint-0.2.30 refs/archive/stash-ac98415-20261209:refs/archive/stash-ac98415-20261209`.
- The working stash was only read (`git stash list`, `git stash show --stat`), never applied, popped
  or dropped; `stash@{0}` is still `ac98415` with 394 deletions.
- The old audit docs and backlog stay in `screenshare/docs/android-performance-audit-2026-12-09/`
  and are marked superseded by `SUPERSEDED.md` there.

## Client architecture (Kotlin/Compose, `screenshare/android/kotlin`)

- `FlintActivity` (Compose host) -> `FlintModel` (`AndroidViewModel`, single `MutableStateFlow<FlintState>`)
  -> `FlintApp` (theme, toolbar, drawer, page routing) -> `ChatScreen`/`OtherScreens`/`ChatPages`/`Credentials`.
- Networking: `OrbitApi` (OkHttp + WebSocket events, token/refresh-cookie auth) and
  `SessionStore` (AES-GCM via AndroidKeyStore, `noBackupFilesDir`).
- Calls: the Compose client ships its own `CallSession`/`CallForegroundService` and reuses the shared
  platform RTC sources through the `sharedRtc` Gradle sync (`RealtimeBridge`, `AndroidVideoEngine`,
  `StreamAudio`, `MicrophoneGain`, `CaptureFence`, `SdkCleanup`, `CallLifecycle`, `RtcHost`), excluding
  the platform `CallSession.kt`.
- The app has no JNI dependency on `libflint_android.so` (no `external fun` in the Kotlin client), so
  it runs on x86_64 emulators with the LiveKit Java SDK only.

## Fixes delivered (all committed with evidence)

| Commit | Fix | Evidence |
|--------|-----|----------|
| `0841774` | Verified downloads atomically replace an existing file (`Files.move(REPLACE_EXISTING)`) | failing `OrbitApiTest` is green |
| `ebde73d` | Release lint no longer crashes (`NullSafeMutableLiveData` disabled); `assembleRelease` succeeds | release build + signed APK launch |
| `ca6edc6` | Shared import harness readable without procfs | shared suite 124/124 |
| `a3a954e` | Bulk row flip of GL readback (port) | `FlipRowsTest` 3/3 |
| `9b47f6e` | High-pass coefficient cache + envelope reuse (port) | audio tests 8/8 + 5/5 + 3/3 |
| `598b18a` | Realtime chat merge without rescanning history | `ChatMergeTest` 9/9; 10k: 605 -> 30 us |
| `176580e` | Local preview frame handed out once under a lock (port); remembered Material scheme; sign-out clears composer flags; corrupt session cleared | shared 124/124, `FlintUiTest#signingOutClearsAnInFlightComposerState`, `OrbitApiTest` corrupt-session case |
| `c4fbf47` | One owner for history loading (revision token), error + Retry state, accessible presence | `FlintUiTest` error/presence tests |
| `5627d5f` | In-flight send scoped to its conversation (`sending: Set<String>`) | `FlintUiTest#sendingInAnotherConversationKeepsThisComposerUsable` |
| `77511e1` | Volume sliders bounded to the engine's 0..100% | release build, UI suite |
| `4f28a42` | Login survives a failed cookie persistence | `OrbitApiTest.aFailedSessionWriteDoesNotFailTheLogin` |

## Verification (three passes)

1. Diagnosis: baselines in `BASELINE_REPORT.md` (1 failing unit test, 1 crashing release lint, 1
   non-portable shared test, chat scale equal across 100/1k/10k after warm-up correction).
2. Implementation: every fix carries a targeted test (unit or instrumentation) and the whole
   suites were re-run.
3. Independent verification: two review subagents (requirements compliance, technical review) were
   dispatched on the final diff; their reports are attached in the handoff. Final APK rebuilt from
   the final code commit and run on the AVD.

Final suites at HEAD (`4f28a42` code state):

| Suite | Result |
|-------|--------|
| Kotlin client unit (`CallSoundsTest`, `ChatMergeTest`, `OrbitApiTest`) | 19/19 PASS |
| Kotlin client instrumentation (`FlintUiTest`, `ChatScaleTest`, `MediaCopyTest`) on `emulator-5554` | 19/19 PASS (`OK (19 tests)`) |
| Shared platform unit | 124/124 PASS |
| Kotlin client `assembleRelease` | BUILD SUCCESSFUL |

## APK from the final commit

- Debug x86_64: `screenshare/android/kotlin/app/build/outputs/apk/debug/app-x86_64-debug.apk`,
  SHA-256 `8DCC8F083E19D544AF32012176D8CEE7F21DC313DAE1FD5C7537AA2069A77EBA`,
  package `dev.flint.kotlin`, versionCode 20230, versionName `0.2.30-kotlin`, native-code x86_64.
- Release x86_64, signed locally with the debug key only for the AVD (never published):
  `E:\Temp\opencode\flint-release-x86_64-signed.apk`,
  SHA-256 `192C9C44CEC0CE7A72185432302175D4BAF3A455056FD6BD52BAF2BE3591D1A9`,
  `apksigner verify` OK.
- Both variants were installed on `emulator-5554` and launched to the login screen
  (`Displayed ... +2s77ms`, no `FATAL`/`AndroidRuntime` in logcat); screenshots
  `E:\Temp\opencode\flint-launch.png`, `E:\Temp\opencode\flint-release-final.png`.

## Open items and limitations (honest scope)

- No live call was possible: the client hardcodes the production API/storage/media endpoints and
  there are no controlled test accounts; the local backend stack would additionally require
  pointing the client at it (not changed) and a LiveKit instance. Therefore the RTC paths are
  validated by code review, the shared JVM suite (124 tests) and compilation of both consumers,
  not by a two-client call. The local frame hand-out fix is IMPLEMENTED, not runtime-verified.
- The frame `ByteArray` identity hypothesis was checked: identity-based dedup exists at
  `OtherScreens.kt:231`; the producer allocates a fresh array per frame
  (`AndroidVideoEngine.kt`), and the local frame is now handed out once, so it is consistent today
  but remains coupled to that allocation contract (documented, not restructured).
- The bounded `FramePool` from the archive (`16f88f9`) was NOT ported: it needs consumer recycling
  and a real call to measure, neither available here (documented in K12).
- Frame copy cost was measured (0.37 ms per 960x540 copy) before deciding not to refactor.
- Open P2/P3 findings K13-K18 are listed with concrete plans in the matrix.
- The incoming-call background notification is a functional gap versus the old client (K16).
- simpleperf works but only with `cpu-clock` sampling on this AVD (no hardware PMU events).
