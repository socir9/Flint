# Issue 167 — current client and backend repair

The audit referenced the retired TypeScript client at 402ccfb. This work starts
from integration b55a71f and repairs the equivalent supported Rust/Slint paths.

| Audit | Current-code handling |
| --- | --- |
| 01: media address | Development API on loopback:8000 now selects Compose LiveKit :7880. Explicit custom WSS origins remain validated and configured through ORBITCHAT_MEDIA_URL. |
| 02: excessive grants | Rust API already sends the caller's exact sources. Added HTTP-request and real-backend positive/negative regressions for microphone-only and listen-only grants; camera/stream permissions remain enforced. |
| 03: call_busy after room finishes | Accepted calls use generation-specific opaque room names. room_finished ends the matching DirectCall under the signaling lock and publishes the structured terminal call event. Replayed/delayed old-room events do not end a newer invitation. Legacy rooms are bounded to grants issued after acceptance. |
| 04: incoming notifications | Incoming invitations are deduplicated, consent-bound and exposed through Accept/Decline. Desktop notifications use Windows toasts or notify-send, with a persisted setting; Arch packages depend on libnotify. Remote acceptance never starts local capture without consent. |
| 05: settings hangup | The native controller already survives page navigation. Headless and phone-fixture regression exercise incoming acceptance, navigation into Settings, return and explicit hangup. |
| 06: screen-audio receive | Native WebRTC subscribes independent audio publications. Receiver-only connections retain platform playout, and screen/voice mute routing follows the publication source independently of sender microphone state. Listener connections cannot start a microphone from receive-only controls. |

The connected-phone check additionally exposed system-bar overlap on Android 17.
The UI now consumes viewport-relative status/navigation/keyboard/cutout insets,
including left/right in landscape, without applying already-consumed resize twice.
This follows Android's [edge-to-edge inset guidance](https://developer.android.com/develop/ui/views/layout/edge-to-edge)
and [WindowMetrics bounds](https://developer.android.com/reference/android/view/WindowMetrics#getBounds()).

## Contract/coordination

No database migration or permission weakening. The room name is already opaque;
new accepted-call names append the invitation UUID within the existing 96-byte
column. Legacy room parsing remains supported. Structured call.state_changed
uses the existing call envelope. Backend and client coordination describe this.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -File screenshare/android/scripts/build-native.ps1 -Sdk I:/ACLib/.tools/sdk -TargetDirectory \"I:/orbi chat/.codex/updater-server-task/target-android\"",
      "environment": "Windows host; Rust/Slint or Android ARM64 cross-build; no host devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/issue-167/android-build.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -File screenshare/android/scripts/build-native.ps1 -Sdk I:/ACLib/.tools/sdk -TargetDirectory \"I:/orbi chat/.codex/updater-server-task/target-android\"",
      "environment": "Windows host; Rust/Slint or Android ARM64 cross-build; no host devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/issue-167/android-final-source.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker build --tag orbitchat-issue167-backend:local --file server/Dockerfile.test server",
      "environment": "Isolated Linux Docker with PostgreSQL/Redis; launched from Windows",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/issue-167/backend-image.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker run --rm --network orbitchat-issue167 --mount \"type=bind,src=I:/orbi chat/.codex/worktrees/issue-167/server,dst=/work,readonly\" --mount \"type=bind,src=I:/orbi chat/.codex/issue-167/evidence,dst=/artifacts\" --workdir /work --env PYTHONPATH=/work/src:/work --env ORBITCHAT_RUN_INTEGRATION=1 --env ORBITCHAT_ENVIRONMENT=test --env ORBITCHAT_DATABASE_URL=postgresql+asyncpg://test:<synthetic-db-password>@postgres:5432/orbitchat_test --env ORBITCHAT_REDIS_URL=redis://redis:6379/0 --env ORBITCHAT_LIVEKIT_API_KEY=devkey --env ORBITCHAT_LIVEKIT_API_SECRET=<synthetic-signing-secret> orbitchat-issue167-backend:local python -m pytest -q -p no:cacheprovider tests/integration/test_issue167.py tests/unit/test_media_unit.py::test_room_and_participant_names_are_deterministic_and_strict --junitxml=/artifacts/backend-issue167.xml",
      "environment": "Isolated Linux Docker with PostgreSQL/Redis; launched from Windows",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/issue-167/backend-issue167.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker run --rm --network orbitchat-issue167 --env ORBITCHAT_DATABASE_URL=postgresql+asyncpg://test:<synthetic-db-password>@postgres:5432/orbitchat_test --env ORBITCHAT_ENVIRONMENT=test orbitchat-issue167-backend:local alembic upgrade head",
      "environment": "Isolated Linux Docker with PostgreSQL/Redis; launched from Windows",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/issue-167/backend-migrate.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker run --rm --network none --env PYTHONPYCACHEPREFIX=/tmp/pycache --mount \"type=bind,src=I:/orbi chat/.codex/worktrees/issue-167/server,dst=/work,readonly\" --workdir /work orbitchat-issue167-backend:local sh -c \"ruff check --no-cache src/orbitchat/media/service.py src/orbitchat/media/rooms.py tests/integration/test_issue167.py && python -m compileall -q /work/src/orbitchat/media\"",
      "environment": "Isolated Linux Docker with PostgreSQL/Redis; launched from Windows",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/issue-167/backend-static-check.json",
      "reason": "Import ordering and line length of newly added tests; formatted, final Ruff/Pyright passed."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker run --rm --network none --env PYTHONPYCACHEPREFIX=/tmp/pycache --mount \"type=bind,src=I:/orbi chat/.codex/worktrees/issue-167/server,dst=/work,readonly\" --workdir /work orbitchat-issue167-backend:local sh -c \"ruff check --no-cache src/orbitchat/media/service.py src/orbitchat/media/rooms.py tests/integration/test_issue167.py tests/unit/test_media_unit.py && python -m compileall -q /work/src/orbitchat/media /work/tests/integration/test_issue167.py && pyright src/orbitchat/media/service.py src/orbitchat/media/rooms.py\"",
      "environment": "Isolated Linux Docker with PostgreSQL/Redis; launched from Windows",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/issue-167/backend-static-final.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker run --rm --network none --mount \"type=bind,src=I:/orbi chat/.codex/worktrees/issue-167/server,dst=/work,readonly\" --workdir /work orbitchat-issue167-backend:local sh -c \"ruff check src/orbitchat/media/service.py src/orbitchat/media/rooms.py tests/integration/test_issue167.py && python -m compileall -q -b /work/src/orbitchat/media\"",
      "environment": "Isolated Linux Docker with PostgreSQL/Redis; launched from Windows",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/issue-167/backend-static.json",
      "reason": "Ruff attempted to create its cache in the read-only bind mount; rerun with no cache."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --offline --locked --manifest-path screenshare/Cargo.toml --features synthetic-media-tests --lib --bin screenshare issue167 -- --nocapture --test-threads=1",
      "environment": "Windows host; Rust/Slint or Android ARM64 cross-build; no host devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/issue-167/client-issue167.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --offline --locked --manifest-path screenshare/Cargo.toml --features synthetic-media-tests --bin screenshare issue167_incoming_notification_preferences_and_settings_keep_call_alive -- --nocapture --test-threads=1",
      "environment": "Windows host; Rust/Slint or Android ARM64 cross-build; no host devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/issue-167/client-phone-ui-fixed.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --offline --locked --manifest-path screenshare/Cargo.toml --features synthetic-media-tests --bin screenshare issue167_incoming_notification_preferences_and_settings_keep_call_alive -- --nocapture --test-threads=1",
      "environment": "Windows host; Rust/Slint or Android ARM64 cross-build; no host devices",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/issue-167/client-phone-ui-fixture.json",
      "reason": "Enhanced phone fixture exposed that invitation events were not forwarded to the demo adapter; fixed and the same Accept/Decline scenario passed."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --no-run --offline --locked --manifest-path screenshare/Cargo.toml --features synthetic-media-tests --lib --bin screenshare",
      "environment": "Windows host; Rust/Slint or Android ARM64 cross-build; no host devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/issue-167/client-regressions-compile-final.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --no-run --offline --locked --manifest-path screenshare/Cargo.toml --features synthetic-media-tests --lib --bin screenshare",
      "environment": "Windows host; Rust/Slint or Android ARM64 cross-build; no host devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/issue-167/client-regressions-compile-guard.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --no-run --offline --locked --manifest-path screenshare/Cargo.toml --features synthetic-media-tests --lib --bin screenshare",
      "environment": "Windows host; Rust/Slint or Android ARM64 cross-build; no host devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/issue-167/client-regressions-compile.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "powershell.exe -NoProfile -Command \"& C:/Users/scr/.gradle/wrapper/dists/gradle-8.11.1-bin/bpt9gzteqjrbo1mjrsomdt32c/gradle-8.11.1/bin/gradle.bat -p screenshare/android/platform assembleUiPreview --offline --no-daemon\"",
      "environment": "Windows host; Rust/Slint or Android ARM64 cross-build; no host devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/issue-167/phone-preview-apk.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "powershell.exe -NoProfile -Command \"& C:/Users/scr/.gradle/wrapper/dists/gradle-8.11.1-bin/bpt9gzteqjrbo1mjrsomdt32c/gradle-8.11.1/bin/gradle.bat -p screenshare/android/platform assembleUiPreview --offline --no-daemon\"",
      "environment": "Windows host; Rust/Slint or Android ARM64 cross-build; no host devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/issue-167/phone-preview-insets-apk.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -File screenshare/android/scripts/build-native.ps1 -Sdk I:/ACLib/.tools/sdk -TargetDirectory \"I:/orbi chat/.codex/updater-server-task/target-android\" -UiPreview",
      "environment": "Windows host; Rust/Slint or Android ARM64 cross-build; no host devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/issue-167/phone-preview-insets-native.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -File screenshare/android/scripts/build-native.ps1 -Sdk I:/ACLib/.tools/sdk -TargetDirectory \"I:/orbi chat/.codex/updater-server-task/target-android\" -UiPreview",
      "environment": "Windows host; Rust/Slint or Android ARM64 cross-build; no host devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/issue-167/phone-preview-native-fixed.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -File screenshare/android/scripts/build-native.ps1 -Sdk I:/ACLib/.tools/sdk -TargetDirectory \"I:/orbi chat/.codex/updater-server-task/target-android\" -UiPreview",
      "environment": "Windows host; Rust/Slint or Android ARM64 cross-build; no host devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/issue-167/phone-preview-native.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo build --offline --locked --release --manifest-path screenshare/Cargo.toml --bin screenshare",
      "environment": "Windows host; Rust/Slint or Android ARM64 cross-build; no host devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/issue-167/windows-build-final.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo build --offline --locked --release --manifest-path screenshare/Cargo.toml --bin screenshare",
      "environment": "Windows host; Rust/Slint or Android ARM64 cross-build; no host devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/issue-167/windows-build-fixed.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo build --offline --locked --release --manifest-path screenshare/Cargo.toml --bin screenshare",
      "environment": "Windows host; Rust/Slint or Android ARM64 cross-build; no host devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/issue-167/windows-build-guard.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo build --offline --locked --release --manifest-path screenshare/Cargo.toml --bin screenshare",
      "environment": "Windows host; Rust/Slint or Android ARM64 cross-build; no host devices",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/issue-167/windows-build.json",
      "reason": "Initial added event variants were missing from one exhaustive backend adapter match; fixed before successful builds."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo build --offline --locked --release --manifest-path screenshare/Cargo.toml --bin screenshare",
      "environment": "Windows host; Rust/Slint or Android ARM64 cross-build; no host devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/issue-167/windows-final-source.json"
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "client",
      "command": "Native Linux graphical client / system notification / real media exchange",
      "environment": "NOT RUN",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none \u2014 outside authorized scope",
      "reason": "Only issue-specific headless client and Docker backend regressions were authorized; no Linux desktop was used."
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "client",
      "command": "Native OS toast and two-client microphone/system-audio acceptance",
      "environment": "NOT RUN",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none \u2014 outside authorized scope",
      "reason": "No host microphone, camera, screen capture, notifications or audio output were accessed."
    },
    {
      "platform": "Other",
      "kind": "automated",
      "area": "client",
      "command": "Full suites and hosted CI",
      "environment": "NOT RUN",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none \u2014 outside authorized scope",
      "reason": "The owner authorized only regressions for issue 167 and the connected phone UI check."
    },
    {
      "platform": "Other",
      "kind": "manual",
      "area": "visual",
      "command": "1. adb -s <connected-phone> install -r app-uiPreview.apk; verify package dev.flint.preview and removed INTERNET/RECORD_AUDIO/CAMERA/POST_NOTIFICATIONS permissions. 2. am force-stop dev.flint.preview; am start -W -n dev.flint.preview/dev.flint.FlintActivity. 3. Inspect incoming-fixed.png; tap Accept at (1020,1800), wait 3 s, inspect call-fixed.png (00:01). 4. Open navigation at (108,230), select Settings at (420,1265); inspect settings-fixed.png and In call control. 5. settings put system user_rotation 1; inspect landscape-fixed.png; tap In call at (2900,220), inspect return-call-landscape.png (00:45). 6. Restore user_rotation 0; tap Hang up at (1210,2208), inspect explicit-hangup.png. 7. Relaunch fixture, tap Decline at (430,1800); inspect declined-fixed.png. 8. Focus composer at (640,2880), inspect keyboard-fixed.png: composer above IME. 9. KEYCODE_BACK, force-stop and uninstall only dev.flint.preview; verify original rotation settings 0/0 and dev.flint remains versionCode20204/version0.2.4.",
      "environment": "Physical Samsung SM-S938B, Android 17, separate dev.flint.preview synthetic fixture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "screenshare/docs/evidence/issue-167/phone-review.json"
    }
  ],
  "limitations": [
    "Issue 167 audited retired TypeScript commit 402ccfb. Current base is integration b55a71f and uses Rust/Slint; client/README.md explicitly forbids restoring the retired client.",
    "Five scoped native-client regressions and three backend cases passed; the enhanced Accept/Decline phone fixture was rerun separately after its correction.",
    "Phone calls are synthetic demo state, not LiveKit transport. No real microphone, camera, system audio or OS notifications were exercised.",
    "The existing API already accepts explicit microphone-only/listen-only sources; the current native product has no voice-channel view. No new voice-channel product UI was added.",
    "Native WebRTC receives separate screen audio. This change adds receive-only device lifetime and zero-volume mute routing; fractional per-track attenuation remains outside this fix.",
    "No production backend deployment, signed updater activation or user-profile migration was performed.",
    "Tracked logs normalize trailing whitespace and redact only synthetic credential values/device serial; originals remain in the task-local evidence folder."
  ]
}
```
