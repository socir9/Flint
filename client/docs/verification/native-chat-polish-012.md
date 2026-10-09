# Native chat polish0.1.12 — source Test Evidence

Grouped message action hit areas no longer overlap. The color emoji picker has601
searchable categorized entries. Live message search shows excerpt/author/scope/time,
uses a cancellable background job, and reveals a target within retained history.
The full512-message boundary is covered. Empty ordinary attachments match the new
unscanned/unrestricted backend policy. Incoming calls loop the supplied12.288-second
recording, and messages use a finite faded480ms chime, controlled independently of
message/call actors.

Windows: **290 passed/8 ignored**.
Arch/Linux: **275 passed/8 ignored**.
Both strict Clippy, formatting, package-version checks, actual offscreen UI/UX and
theme contracts exited0. Backend: **338 passed,97.80% combined coverage**, with
0-byte and105906193-byte authenticated runtime roundtrips and no scanner.

The [machine process inventory](native-chat-polish-012-results.json) binds the exact
same native source bytes on both platforms. No hosted CI or physical media claim.
All source tests ran before commit in the isolated feat/native-chat-polish-012
checkout based on46d5b69616b6aa7ad9652df86d046c9fac796632.

Independent review found two Important issues: eviction of a newly revealed older
target at capacity, and blocking automatic HTTP search. Both had actual failing
regressions, then4passing controller regressions after correction. Root reviewed
the follow-up code. Fresh image inspection confirms readable preview metadata,
color emoji and neighboring timeline rows. First full platform attempts failed on
an uninitialized height diagnostic; the full reruns above include its fix.

Other preserved RED attempts cover the original dot geometry, sliced history,
discarded/stale search replies, placeholder emoji, empty files, oscillator samples,
ring lifecycle and stale-session audio. The intermediate inline-video emoji closure
was reproduced and corrected. Acquisition404s were corrected to the pinned Noto2D
artwork path; no runtime download is needed.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo fmt --all -- --check",
      "environment": "Native Windows; offscreen Slint; synthetic GStreamer",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-chat-polish-012/windows/check-00.log; windows/results.json",
      "reason": "Actual exit0"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --workspace --locked",
      "environment": "Native Windows; offscreen Slint; synthetic GStreamer",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-chat-polish-012/windows/check-01.log; windows/results.json",
      "reason": "Actual exit0; {'passed': 290, 'failed': 0, 'ignored': 8}"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo clippy --workspace --all-targets --all-features --locked -- -D warnings",
      "environment": "Native Windows; offscreen Slint; synthetic GStreamer",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-chat-polish-012/windows/check-02.log; windows/results.json",
      "reason": "Actual exit0"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "C:\\Users\\scr\\AppData\\Local\\Programs\\Python\\Python310\\python.exe scripts/test_package_version.py",
      "environment": "Native Windows; offscreen Slint; synthetic GStreamer",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-chat-polish-012/windows/check-03.log; windows/results.json",
      "reason": "Actual exit0"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo run --locked --bin orbitchat -- --verify-ui",
      "environment": "Native Windows; offscreen Slint; synthetic GStreamer",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-chat-polish-012/windows/check-04.log; windows/results.json",
      "reason": "Actual exit0"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo run --locked --bin orbitchat -- --verify-ux",
      "environment": "Native Windows; offscreen Slint; synthetic GStreamer",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-chat-polish-012/windows/check-05.log; windows/results.json",
      "reason": "Actual exit0"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "node --test tests/theme-contract.test.mjs",
      "environment": "Native Windows; offscreen Slint; synthetic GStreamer",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-chat-polish-012/windows/check-06.log; windows/results.json",
      "reason": "Actual exit0"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --workspace --locked",
      "environment": "Native Windows; offscreen Slint; synthetic GStreamer",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/native-chat-polish-012/windows-first-failure/results.json; windows-first-failure/check-01.log",
      "reason": "First candidate: search result height diagnostic was uninitialized at creation; initialized it, retained snapshot proof and reran the complete matrix successfully"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --workspace --locked",
      "environment": "Native Windows; offscreen Slint; synthetic GStreamer",
      "result": "SKIPPED",
      "source": "self-reported",
      "artifact": "artifacts/native-chat-polish-012/windows/check-01.log",
      "reason": "media::pipeline::playback_tests::reported_mp4_decodes_pcm_frames_and_clock_with_one_play_pause \u2014 requires ORBITCHAT_REAL_MEDIA_FILE; local private fixture, never uploaded"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --workspace --locked",
      "environment": "Native Windows; offscreen Slint; synthetic GStreamer",
      "result": "SKIPPED",
      "source": "self-reported",
      "artifact": "artifacts/native-chat-polish-012/windows/check-01.log",
      "reason": "media::rtc::media_session_tests::owned_livekit_native_pcm_gate_and_failed_device_switch_stay_closed \u2014 requires an explicitly owned loopback LiveKit fixture; no physical devices"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --workspace --locked",
      "environment": "Native Windows; offscreen Slint; synthetic GStreamer",
      "result": "SKIPPED",
      "source": "self-reported",
      "artifact": "artifacts/native-chat-polish-012/windows/check-01.log",
      "reason": "media::video::media_session_tests::owned_livekit_selected_codecs_encode_and_decode_real_frames \u2014 requires an explicitly owned loopback LiveKit fixture; no physical devices"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --workspace --locked",
      "environment": "Native Windows; offscreen Slint; synthetic GStreamer",
      "result": "SKIPPED",
      "source": "self-reported",
      "artifact": "artifacts/native-chat-polish-012/windows/check-01.log",
      "reason": "media_presentation::media_session_tests::owned_livekit_rejoin_preserves_manual_mute_and_camera_failure_discards_old_frames \u2014 requires an explicitly owned loopback LiveKit fixture; no physical devices"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --workspace --locked",
      "environment": "Native Windows; offscreen Slint; synthetic GStreamer",
      "result": "SKIPPED",
      "source": "self-reported",
      "artifact": "artifacts/native-chat-polish-012/windows/check-01.log",
      "reason": "media_ui_tests::responsiveness::reported_mp4_runs_through_verified_http_slint_and_native_controls \u2014 requires ORBITCHAT_REAL_MEDIA_FILE; local private fixture, never uploaded"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --workspace --locked",
      "environment": "Native Windows; offscreen Slint; synthetic GStreamer",
      "result": "SKIPPED",
      "source": "self-reported",
      "artifact": "artifacts/native-chat-polish-012/windows/check-01.log",
      "reason": "real_private_package_requires_current_and_prior_certificate_rosters \u2014 Requires an actual private signed PE and exact public Root/TrustedPublisher certificates"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --workspace --locked",
      "environment": "Native Windows; offscreen Slint; synthetic GStreamer",
      "result": "SKIPPED",
      "source": "self-reported",
      "artifact": "artifacts/native-chat-polish-012/windows/check-01.log",
      "reason": "real_private_self_signed_fixture_requires_exact_policy_and_digest \u2014 Requires an actual private signed PE and exact public Root/TrustedPublisher certificates"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --workspace --locked",
      "environment": "Native Windows; offscreen Slint; synthetic GStreamer",
      "result": "SKIPPED",
      "source": "self-reported",
      "artifact": "artifacts/native-chat-polish-012/windows/check-01.log",
      "reason": "real_private_self_signed_fixture_without_explicit_store_trust_is_rejected \u2014 Requires removal of the owned certificate from Root or TrustedPublisher before execution"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo fmt --all -- --check",
      "environment": "Arch Linux Docker; offscreen Slint; synthetic GStreamer",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-chat-polish-012/linux/check-00.log; linux/results.json",
      "reason": "Actual exit0"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --workspace --locked",
      "environment": "Arch Linux Docker; offscreen Slint; synthetic GStreamer",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-chat-polish-012/linux/check-01.log; linux/results.json",
      "reason": "Actual exit0; {'passed': 275, 'failed': 0, 'ignored': 8}"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo clippy --workspace --all-targets --all-features --locked -- -D warnings",
      "environment": "Arch Linux Docker; offscreen Slint; synthetic GStreamer",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-chat-polish-012/linux/check-02.log; linux/results.json",
      "reason": "Actual exit0"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "/usr/sbin/python scripts/test_package_version.py",
      "environment": "Arch Linux Docker; offscreen Slint; synthetic GStreamer",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-chat-polish-012/linux/check-03.log; linux/results.json",
      "reason": "Actual exit0"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo run --locked --bin orbitchat -- --verify-ui",
      "environment": "Arch Linux Docker; offscreen Slint; synthetic GStreamer",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-chat-polish-012/linux/check-04.log; linux/results.json",
      "reason": "Actual exit0"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo run --locked --bin orbitchat -- --verify-ux",
      "environment": "Arch Linux Docker; offscreen Slint; synthetic GStreamer",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-chat-polish-012/linux/check-05.log; linux/results.json",
      "reason": "Actual exit0"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "node --test tests/theme-contract.test.mjs",
      "environment": "Arch Linux Docker; offscreen Slint; synthetic GStreamer",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-chat-polish-012/linux/check-06.log; linux/results.json",
      "reason": "Actual exit0"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --workspace --locked",
      "environment": "Arch Linux Docker; offscreen Slint; synthetic GStreamer",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/native-chat-polish-012/linux-first-failure/results.json; linux-first-failure/check-01.log",
      "reason": "First candidate: search result height diagnostic was uninitialized at creation; initialized it, retained snapshot proof and reran the complete matrix successfully"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --workspace --locked",
      "environment": "Arch Linux Docker; offscreen Slint; synthetic GStreamer",
      "result": "SKIPPED",
      "source": "self-reported",
      "artifact": "artifacts/native-chat-polish-012/linux/check-01.log",
      "reason": "media::pipeline::playback_tests::reported_mp4_decodes_pcm_frames_and_clock_with_one_play_pause \u2014 requires ORBITCHAT_REAL_MEDIA_FILE; local private fixture, never uploaded"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --workspace --locked",
      "environment": "Arch Linux Docker; offscreen Slint; synthetic GStreamer",
      "result": "SKIPPED",
      "source": "self-reported",
      "artifact": "artifacts/native-chat-polish-012/linux/check-01.log",
      "reason": "media::rtc::media_session_tests::owned_livekit_native_pcm_gate_and_failed_device_switch_stay_closed \u2014 requires an explicitly owned loopback LiveKit fixture; no physical devices"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --workspace --locked",
      "environment": "Arch Linux Docker; offscreen Slint; synthetic GStreamer",
      "result": "SKIPPED",
      "source": "self-reported",
      "artifact": "artifacts/native-chat-polish-012/linux/check-01.log",
      "reason": "media::video::media_session_tests::owned_livekit_selected_codecs_encode_and_decode_real_frames \u2014 requires an explicitly owned loopback LiveKit fixture; no physical devices"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --workspace --locked",
      "environment": "Arch Linux Docker; offscreen Slint; synthetic GStreamer",
      "result": "SKIPPED",
      "source": "self-reported",
      "artifact": "artifacts/native-chat-polish-012/linux/check-01.log",
      "reason": "network::vault::tests::isolated_secret_service_roundtrip \u2014 requires an owned isolated session bus and unlocked fixture keyring"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --workspace --locked",
      "environment": "Arch Linux Docker; offscreen Slint; synthetic GStreamer",
      "result": "SKIPPED",
      "source": "self-reported",
      "artifact": "artifacts/native-chat-polish-012/linux/check-01.log",
      "reason": "media_presentation::media_session_tests::owned_livekit_rejoin_preserves_manual_mute_and_camera_failure_discards_old_frames \u2014 requires an explicitly owned loopback LiveKit fixture; no physical devices"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --workspace --locked",
      "environment": "Arch Linux Docker; offscreen Slint; synthetic GStreamer",
      "result": "SKIPPED",
      "source": "self-reported",
      "artifact": "artifacts/native-chat-polish-012/linux/check-01.log",
      "reason": "media_ui_tests::responsiveness::reported_mp4_runs_through_verified_http_slint_and_native_controls \u2014 requires ORBITCHAT_REAL_MEDIA_FILE; local private fixture, never uploaded"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --workspace --locked",
      "environment": "Arch Linux Docker; offscreen Slint; synthetic GStreamer",
      "result": "SKIPPED",
      "source": "self-reported",
      "artifact": "artifacts/native-chat-polish-012/linux/check-01.log",
      "reason": "process::tests::real_user_restart_discards_root_home_and_privileged_environment \u2014 Requires a fresh owned Docker guest with ORBITCHAT_ISOLATED_UPDATER=1"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --workspace --locked",
      "environment": "Arch Linux Docker; offscreen Slint; synthetic GStreamer",
      "result": "SKIPPED",
      "source": "self-reported",
      "artifact": "artifacts/native-chat-polish-012/linux/check-01.log",
      "reason": "actual_pacman_install_start_rollback_interruption_and_uninstall \u2014 Requires a fresh owned Arch Docker container with ORBITCHAT_ISOLATED_UPDATER=1"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --lib application::tests::polish012 --locked -- --nocapture",
      "environment": "Arch Linux Docker; offscreen Slint; synthetic GStreamer",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/native-chat-polish-012/reviewer-fixes-red.log",
      "reason": "Expected RED: full512-row buffer evicted an older target and slow HTTP blocked the actor;2failed/1passed"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --lib application::tests::polish012 --locked -- --nocapture",
      "environment": "Arch Linux Docker; offscreen Slint; synthetic GStreamer",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-chat-polish-012/reviewer-fixes-green.log",
      "reason": "Exit0;4passed;512-row pin, pagination/drafts, context guards, delayed HTTP responsiveness and cancellation"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "node .github/scripts/test-evidence.mjs run client/native/artifacts/polish-012/asset-verification.json -- python \"I:\\orbi chat\\.tmp\\chat-polish-012\\verify-assets.py\"",
      "environment": "Native Windows; offscreen Slint; synthetic GStreamer",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-chat-polish-012/asset-verification.json; verify-assets.py",
      "reason": "Exit0;601 SVG hashes/no external resources, original MP4 hash unchanged, converted WAV equals bundled bytes and589824 PCM frames"
    },
    {
      "platform": "Linux",
      "kind": "manual",
      "area": "visual",
      "command": "Render offscreen UI tests and inspect emoji-catalog.png, search-preview.png and history-reveal.png",
      "environment": "Arch Linux Docker; offscreen Slint; synthetic GStreamer",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-chat-polish-012/linux/ui",
      "reason": "Manual image inspection: colored emoji, visible author/conversation/date below excerpt, full neighboring messages and target highlight"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "python -m pytest -q -W error -p no:cacheprovider tests/unit/test_upload_no_scanner.py",
      "environment": "Pre-change current-source mount; Linux Docker from Windows",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "server/docs/verification/upload-policy-012.md \u2192 artifacts/upload-policy-012/red.log",
      "reason": "Expected red baseline: 8 failures; unchanged focused command subsequently passed 8/8 in green.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "python -m pytest -q -W error -p no:cacheprovider tests/unit/test_upload_no_scanner.py -k empty",
      "environment": "Before empty-file schema/migration change; Linux Docker",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "server/docs/verification/upload-policy-012.md \u2192 artifacts/upload-policy-012/empty-red.log",
      "reason": "Expected size=0 validation refusal before implementation"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "python -m pytest -q -W error -p no:cacheprovider -m 'not integration'",
      "environment": "Initial current-source sweep; contracts mount absent",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "server/docs/verification/upload-policy-012.md \u2192 artifacts/upload-policy-012/unit-initial.log",
      "reason": "16 failed, 178 passed; six missing contract mounts and ten former scanner/type expectations; all covered in final full rerun"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "C:\\Python312\\python.exe server/scripts/check_upload_policy.py setup migration --label setup",
      "environment": "Docker setup; one-shot initializer included in Compose --wait",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "server/docs/verification/upload-policy-012.md \u2192 artifacts/upload-policy-012/setup-setup.json; setup-setup.log",
      "reason": "Compose returned 1 after initializer exited 0; separated initializer from long-running dependency health wait and reran successfully"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "ruff check --no-cache .",
      "environment": "Initial verification-helper lint; Linux Docker network none",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "server/docs/verification/upload-policy-012.md \u2192 Retained tool output 4c5066",
      "reason": "One RUF005 list concatenation style issue in check_upload_policy.py; fixed and final lint exited 0"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "python -m pytest -q -W error -p no:cacheprovider --junitxml=/artifacts/candidate-b-full-junit.xml --cov=orbitchat --cov-branch --cov-report=term-missing:skip-covered --cov-report=json:/artifacts/candidate-b-coverage.json --cov-fail-under=90",
      "environment": "Owned integration project; incorrect cached-source OpenAPI export",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "server/docs/verification/upload-policy-012.md \u2192 artifacts/upload-policy-012/candidate-b-full.json; candidate-b-full.log",
      "reason": "335 passed, 1 contract parity failure; fixed by regenerating from explicit mounted source"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "python -m pytest -q -W error -p no:cacheprovider --junitxml=/artifacts/final-full-junit.xml --cov=orbitchat --cov-branch --cov-report=term-missing:skip-covered --cov-report=json:/artifacts/final-coverage.json --cov-fail-under=90",
      "environment": "Current source; owned Docker integration project; Python 3.12.13",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "server/docs/verification/upload-policy-012.md \u2192 artifacts/upload-policy-012/final-full.json; final-full.log; final-full-junit.xml; final-coverage.json; final-source.json",
      "reason": "Exit 0; 338 passed, 0 failed/errors/skipped; 97.80% combined coverage"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "ruff format --check --no-cache .",
      "environment": "Current mounted server source; Docker network none",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "server/docs/verification/upload-policy-012.md \u2192 artifacts/upload-policy-012/final-format.json",
      "reason": "Exit 0; 161 files already formatted"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "ruff check --no-cache .",
      "environment": "Current mounted server source; Docker network none",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "server/docs/verification/upload-policy-012.md \u2192 artifacts/upload-policy-012/final-lint.json",
      "reason": "Exit 0"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "pyright",
      "environment": "Current mounted server source; Docker network none",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "server/docs/verification/upload-policy-012.md \u2192 artifacts/upload-policy-012/final-types.json",
      "reason": "Exit 0; 0 errors, warnings or informations"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "alembic check",
      "environment": "Current source; owned PostgreSQL at 20261009_0013",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "server/docs/verification/upload-policy-012.md \u2192 artifacts/upload-policy-012/final-migration-check.json",
      "reason": "Exit 0; no new upgrade operations; actual upgrade/downgrade data preservation tested in the full suite"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "docker build --label org.opencontainers.image.version=0.1.12 -f server/Dockerfile -t orbitchat-backend:012-candidate server",
      "environment": "Windows Docker CLI building Linux amd64 runtime",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "server/docs/verification/upload-policy-012.md \u2192 artifacts/upload-policy-012/runtime-build.log",
      "reason": "Exit 0; runtime source readback matched all 87 Python files"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "python scripts/probe_upload_policy.py",
      "environment": "Actual new image; UID10001; read-only root; 512 MiB; isolated Docker network; disabled scanner; legacy caps 1 byte",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "server/docs/verification/upload-policy-012.md \u2192 artifacts/upload-policy-012/runtime-probe.json; runtime-probe.log; runtime-readback.json; runtime-inspect.json",
      "reason": "Exit 0; 0-byte and 105906193-byte HTTP roundtrips, recipient hashes, no-scanner readiness and outsider refusal"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "backend",
      "command": "python -m pytest -q -W error -p no:cacheprovider",
      "environment": "Native Windows Python backend",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "server/docs/verification/upload-policy-012.md \u2192 none",
      "reason": "Backend execution uses Linux containers per project policy"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --no-default-features --features media --lib media::pipeline::playback_tests::notification_produces_finite_nonzero_pcm_without_physical_output -- --exact",
      "environment": "Arch Docker; original oscillator",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/native-chat-polish-012/audio/notification-red.log",
      "reason": "Expected RED, exit101: original4320 frames vs expected23040"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --no-default-features --features media --lib media::sounds::tests",
      "environment": "Arch Docker; inert lifecycle core before implementation",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/native-chat-polish-012/audio/lifecycle-red.log",
      "reason": "Expected RED, exit101: four behavioral cases failed"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --no-default-features --features media --lib media::sounds::tests",
      "environment": "Arch Docker; intermediate shared Slint change",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/native-chat-polish-012/audio/lifecycle-green.log",
      "reason": "Exit101 before Rust tests: ListView could not contain root's search Timer; root moved Timer beside the ListView"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --no-default-features --features media --lib media::sounds::tests",
      "environment": "Arch Docker; final audio implementation",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-chat-polish-012/audio/lifecycle-green-v2.log",
      "reason": "Exit0;5 passed,0 failed/ignored; lifecycle, dedup, cancellation, coalescing and actual synthetic epoch/logout checks"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --no-default-features --features media --lib media::pipeline::playback_tests::notification",
      "environment": "Arch Docker; appsink/fakesink only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-chat-polish-012/audio/notification-green.log",
      "reason": "Exit0;2 passed; finite23040-frame PCM, bounded peak, attack/release/no click and synthetic routing"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --no-default-features --features media --lib incoming_call",
      "environment": "Arch Docker; appsink/fakesink only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-chat-polish-012/audio/incoming-call-green.log",
      "reason": "Exit0;2 passed; entire supplied WAV and actual EOS replay without physical devices"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --no-default-features --features media --bin orbitchat ringtone::tests",
      "environment": "Arch Docker; incorrect binary feature selection",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/native-chat-polish-012/audio/ringtone-ui-green.log",
      "reason": "Exit101: binary test_window/ringtone and SVG loader require desktop feature; repeated with desktop,media"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --no-default-features --features desktop,media --bin orbitchat ringtone::tests",
      "environment": "Arch Docker; isolated offscreen Slint child and synthetic output",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-chat-polish-012/audio/ringtone-ui-green-v2.log",
      "reason": "Exit0;1 test and isolated child passed; actual callback, dedup, immediate dismissal/DND/logout state and shutdown within1second"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --no-default-features --features desktop,media --bin orbitchat ringtone::tests",
      "environment": "Arch Docker; added stale-session callback regression before correction",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/native-chat-polish-012/audio/ringtone-epoch-red.log",
      "reason": "Expected RED, exit101: API invalidation plus a volume callback incorrectly changed the stale UI snapshot from epoch0 to1"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --no-default-features --features desktop,media --bin orbitchat ringtone::tests",
      "environment": "Arch Docker; final epoch-preserving controller, offscreen Slint and synthetic output",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-chat-polish-012/audio/ringtone-epoch-green.log",
      "reason": "Exit0;1 test and isolated child passed, including preserving the stale UI epoch and refusing reauthentication after an unrelated callback"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "python scripts/audit-dependencies.py --output artifacts/polish-012/dependency-audit",
      "environment": "Arch Linux Docker; offscreen Slint; synthetic GStreamer",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/native-chat-polish-012/dependency-audit.log",
      "reason": "First invocation lacked git in the builder image; provided the existing supported ORBITCHAT_SOURCE_SHA context and reran without installing or bypassing the auditors"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "python scripts/audit-dependencies.py --output artifacts/polish-012/dependency-audit",
      "environment": "Arch Docker; ORBITCHAT_SOURCE_SHA=46d5b69616b6aa7ad9652df86d046c9fac796632; actual modified lockfile hash recorded",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-chat-polish-012/dependency-audit/manifest.json; dependency-audit-final.log",
      "reason": "Exit0; unfiltered RustSec and both retained npm lock audits passed; informational warnings retained; actual lock hashes recorded"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "GitHub Actions",
      "environment": "Native Windows; offscreen Slint; synthetic GStreamer",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Hosted CI deliberately not used per operator; local process receipts are not CI evidence"
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "integration",
      "command": "Physical speakers/headphones, camera/microphone, visible desktop and external peer",
      "environment": "Native Windows; offscreen Slint; synthetic GStreamer",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Project requires headless synthetic tests; no subjective listening or physical-device acceptance"
    }
  ],
  "limitations": [
    "Local process receipts and source SHA-256 inventory bind the tested pre-commit candidate; clean integration release and production receipts are separate delivery artifacts.",
    "All meaningful failed attempts are retained. Early compile failures included an invalid nested ListView Timer, a Scope Debug assertion, insufficient Docker guest memory with parallel builds, and a media-only binary feature selection; corrected code and serial builds passed.",
    "The picker has601 representative categorized emoji, not every Unicode variant. SVG source/provenance and Apache/Unicode notices ship with packages.",
    "No physical audio was played or judged. Synthetic PCM/EOS and lifecycle tests validate data and control flow.",
    "No GitHub CI was used. Native Windows backend execution is NOT RUN; backend tests execute in Linux containers.",
    "Ordinary attachments have no application byte/type/quota ceiling; physical storage, protocol, available resources and signed64-bit metadata remain finite. Avatar and recorded-voice validation remains.",
    "This source report does not claim deployment, packaging/signature acceptance or a successful installed update; the release delivery report records those separately."
  ]
}
```
