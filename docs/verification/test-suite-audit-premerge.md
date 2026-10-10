> Historical backend/shared report. Previous client references are retired;
> see [replacement integration](../NEW_CLIENT.md). No acceptance of a new client is established here.

# Native test audit premerge validation — 2026-10-09

PR [#149](https://github.com/socir9/OrbitChat/pull/149) targets integration.
Original audit2035b25 was synchronized with integration dc5c9db; tested source tree: `f3fbf572d2b25429d3e4583e970e32f91bfb7645`.
Manual conflict resolutions retain the stronger actual pin geometry/full-history oracle and both coordination records.
Read-only review found no lost upstream code; media_ui_tests.rs remains byte-identical to integration.
No production behavior was changed by this synchronization. Original worktrees and historical evidence remain.

Full Arch retry: 17 checks passed, 732.985s wall time.
Windows: seven initial checks passed; failed release compiler step was retried with one Cargo job,
then all 11 completion checks passed. Shipping release LTO/profile and test assertions were unchanged.
These are separate executions; the first complete Windows verifier remains FAIL.
Native sources were unchanged between the failed and successful runs. The added report/manifests are documentation only.
GitHub jobs did not execute because of the account Actions budget; no hosted PASS is claimed.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "native-cargo.ps1 -CommandArguments C:/Python312/python.exe scripts/verify.py --output artifacts/test-audit/windows-full-verification.json",
      "environment": "Windows, Rust 1.98/MSVC, verified GStreamer SDK, two Cargo jobs, nodebug test/dev profiles",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/test-suite-audit-premerge/windows-initial-verification.json; local premerge-windows.log",
      "reason": "First seven checks (Rust tests, fmt, Clippy, tooling) exited 0. Release rustc exited with STATUS_ACCESS_VIOLATION (Cargo 101); first failure retained."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo build --workspace --release --locked; C:\\Python312\\python.exe scripts/verify-windows-subsystem.py \"I:\\orbi chat\\.worktrees\\test-suite-audit\\.tmp\\windows-target\\release\\orbitchat.exe\" \"I:\\orbi chat\\.worktrees\\test-suite-audit\\.tmp\\windows-target\\release\\orbitchat-update.exe\"; \"I:\\orbi chat\\.worktrees\\test-suite-audit\\.tmp\\windows-target\\release\\orbitchat.exe\" --verify-ui; \"I:\\orbi chat\\.worktrees\\test-suite-audit\\.tmp\\windows-target\\release\\orbitchat.exe\" --verify-ux; \"I:\\orbi chat\\.worktrees\\test-suite-audit\\.tmp\\windows-target\\release\\orbitchat.exe\" --verify-ptt; \"I:\\orbi chat\\.worktrees\\test-suite-audit\\.tmp\\windows-target\\release\\orbitchat.exe\" --verify-fonts; \"I:\\orbi chat\\.worktrees\\test-suite-audit\\.tmp\\windows-target\\release\\orbitchat.exe\" --verify-tray; \"I:\\orbi chat\\.worktrees\\test-suite-audit\\.tmp\\windows-target\\release\\orbitchat.exe\" --verify-notifications; \"I:\\orbi chat\\.worktrees\\test-suite-audit\\.tmp\\windows-target\\release\\orbitchat.exe\" --verify-updater; \"I:\\orbi chat\\.worktrees\\test-suite-audit\\.tmp\\windows-target\\release\\orbitchat.exe\" --build-info; \"I:\\orbi chat\\.worktrees\\test-suite-audit\\.tmp\\windows-target\\release\\orbitchat.exe\" --verify-media",
      "environment": "Same Windows source/target/SDK and default release profile; CARGO_BUILD_JOBS=1, CARGO_INCREMENTAL=0, dev/test debug=0",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/test-suite-audit-premerge/windows-completion.json; local premerge-windows-completion.log",
      "reason": "Exact executable argument arrays in committed Windows completion manifest. All 11 remaining checks exited 0. Together with the seven successful initial checks this covers all 18 canonical Windows checks; not a claim that the initial full verifier passed."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker run --rm --name orbitchat-audit-premerge-20261009 --init --mount \"type=bind,source=I:\\orbi chat\\.worktrees\\test-suite-audit,target=/workspace\" --mount type=volume,source=orbitchat-rust-ci-audit-target-20261009,target=/build --mount type=volume,source=orbitchat-rust-ci-cargo-pr121-20261004,target=/cargo -w /workspace/client/native -e CARGO_HOME=/cargo -e CARGO_TARGET_DIR=/build -e CARGO_BUILD_JOBS=2 -e CARGO_INCREMENTAL=0 -e CARGO_PROFILE_DEV_DEBUG=0 -e CARGO_PROFILE_TEST_DEBUG=0 -e CC=clang -e CXX=clang++ -e DISABLE_TELEMETRY=1 orbitchat-slint-arch-audit-20261009 python scripts/verify.py --output artifacts/test-audit/premerge-linux-verification.json",
      "environment": "Owned Arch Docker image orbitchat-slint-arch-audit-20261009, default native features, two Cargo jobs",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client/native/artifacts/test-audit/premerge-linux.json; premerge-linux.log",
      "reason": "Cargo 101: actual video-frame preview timed out in media_ui_tests::preview_reports_loading_cancels_promptly_and_keeps_errors_visible. Assertions retained; no source change or timeout adjustment."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker run --rm --name orbitchat-audit-preview-repro-20261009 --init --mount \"type=bind,source=I:\\orbi chat\\.worktrees\\test-suite-audit,target=/workspace\" --mount type=volume,source=orbitchat-rust-ci-audit-target-20261009,target=/build -w /workspace/client/native -e DISABLE_TELEMETRY=1 -e GST_DEBUG=2 orbitchat-slint-arch-audit-20261009 /build/debug/deps/orbitchat-2d225801d0c59abd --exact media_ui_tests::preview_reports_loading_cancels_promptly_and_keeps_errors_visible --test-threads=1 --nocapture",
      "environment": "Same Arch image/binary, GST_DEBUG=2",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/test-audit/preview-repro.log",
      "reason": "Unchanged isolated test exited 0; targeted success did not substitute for the full retry."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker run --rm --name orbitchat-audit-premerge-retry-20261009 --init --mount \"type=bind,source=I:\\orbi chat\\.worktrees\\test-suite-audit,target=/workspace\" --mount type=volume,source=orbitchat-rust-ci-audit-target-20261009,target=/build --mount type=volume,source=orbitchat-rust-ci-cargo-pr121-20261004,target=/cargo -w /workspace/client/native -e CARGO_HOME=/cargo -e CARGO_TARGET_DIR=/build -e CARGO_BUILD_JOBS=2 -e CARGO_INCREMENTAL=0 -e CARGO_PROFILE_DEV_DEBUG=0 -e CARGO_PROFILE_TEST_DEBUG=0 -e CC=clang -e CXX=clang++ -e DISABLE_TELEMETRY=1 orbitchat-slint-arch-audit-20261009 python scripts/verify.py --output artifacts/test-audit/premerge-linux-retry-verification.json",
      "environment": "Owned Arch Docker image/volumes, two Cargo jobs; after initial Windows verifier completed",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/test-suite-audit-premerge/linux-verification.json; local premerge-linux-retry.log",
      "reason": "Full unchanged retry exited 0 in 732.985s; all 17 canonical subprocess checks exited 0. No test exclusion or assertion change."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "node --test .github/scripts/test-evidence.test.mjs .github/scripts/verify-machine-evidence.test.mjs client/native/tests/workflow-contract.test.mjs; python -m unittest discover -s client/native/scripts -p test_rust_runner.py; python -m unittest discover -s client/native/scripts -p test_tooling_runner.py; python scripts/tests/test_test_all.py",
      "environment": "Windows local Node/Python 3.12, headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Terminal process exits; 38 Node tests and 4+6+4 Python tests",
      "reason": "All commands exited 0 on the merged tree."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "docker compose --env-file .env.example -f compose.yaml -f compose.test.yaml config --quiet; docker compose --env-file .env.example -f compose.e2e.yaml config --quiet; node client/scripts/generate-contracts.mjs --check; node .github/scripts/test-evidence.mjs validate .tmp/test-audit/pr-event.json",
      "environment": "Windows Docker CLI, local Node; local copy of actual PR body",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Terminal process exits; PR #149 body read back and validated locally",
      "reason": "All commands exited 0; structure validation alone is not execution proof."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "GitHub Actions Client/Backend/Integration/Test evidence structure workflows for PR #149",
      "environment": "GitHub-hosted Windows/Linux runners; account Actions budget blocked",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "https://github.com/socir9/OrbitChat/actions/runs/37982314834; https://github.com/socir9/OrbitChat/actions/runs/37982314792; https://github.com/socir9/OrbitChat/actions/runs/37982315038; https://github.com/socir9/OrbitChat/actions/runs/37982314835",
      "reason": "GitHub reports FAILURE but jobs have no executed steps. API annotations: The job was not started because an Actions budget is preventing further use. Windows and Linux hosted jobs both unavailable; local results are not CI-produced."
    }
  ],
  "limitations": [
    "Original inventory and before/after benchmarks remain the frozen audit2035b25 snapshot; integration added independent 0.1.13 stability changes afterward.",
    "The intermittent video wait and initial Windows compiler crash were not proven fixed. Their failures and successful unchanged reruns are retained; no root-cause claim.",
    "Hosted CI execution/publication is unavailable due account Actions budget. No branch protection, Actions budget or release policy was changed.",
    "Backend source is unchanged by the upstream synchronization; original audit backend coverage evidence remains separate from this native premerge validation.",
    "Physical hardware, production/signing/updater release acceptance and numerical Rust coverage remain outside this follow-up."
  ]
}
```
