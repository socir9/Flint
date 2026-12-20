## Summary

Run both Rust schedules and manual scans through the existing V1 job on trusted main. Keep the 38 query sources, separate upload categories, private SARIF backup and 1 GiB plan cache. Set a 120-minute job timeout and retain up to 15 GiB of private Cargo build products between scans.

Share generated preview bindings, load test modules by path, isolate cancellation waits and allow extraction of the parity harness without its external archive. That build refuses all comparisons. Restore indexed attachment actions and measure Android row visibility in the same coordinates as the viewport.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "cargo test --locked --offline --manifest-path screenshare/android/preview/Cargo.toml --test attachment_rows --timings",
      "environment": "Windows headless at f4e8bd15",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "Local receipt baseline-rows.json",
      "reason": "Before changes only the primary file click reached the panel."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "cargo test --locked --offline --manifest-path screenshare/android/preview/Cargo.toml --test thumbnail_viewport --timings -- --test-threads=1",
      "environment": "Windows headless at f4e8bd15",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "Local receipt baseline-viewport.json",
      "reason": "Before changes no visible preview was requested for 100 Android messages."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "cargo test --locked --offline --manifest-path screenshare/android/preview/Cargo.toml --test thumbnail_viewport --timings -- --test-threads=1",
      "environment": "Windows headless with the candidate viewport fix in an isolated source copy",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Local receipt geometry-probe.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --offline --manifest-path screenshare/Cargo.toml -p screenshare --lib --timings -- selection_wait_stops room_event_wait_exits pending_input_discovery cancelled_initialization_cancel cancelled_initialization_cannot cancelled_publication_drops capture_requires_a_complete",
      "environment": "Windows headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Local receipt media-waits.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo check --locked --offline --manifest-path screenshare/tests/flint-parity/Cargo.toml --timings",
      "environment": "Windows headless with FLINT_CODEQL_EXTRACT=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Local receipt parity-types.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "cargo test --locked --offline --manifest-path screenshare/android/preview/Cargo.toml --all-targets --no-fail-fast --timings",
      "environment": "Windows headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Local receipt preview-final.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "cargo test --locked --offline --manifest-path screenshare/android/preview/Cargo.toml --all-targets --no-fail-fast --timings",
      "environment": "Windows headless",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "Local receipt preview-forwarding.json",
      "reason": "The 10-file test passed. The viewport test still reproduced missing thumbnails."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "cargo test --locked --offline --manifest-path screenshare/android/preview/Cargo.toml --all-targets --timings",
      "environment": "Windows headless",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "Local receipt preview-tests.json",
      "reason": "First preview run reproduced the missing indexed download callback."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "cargo test --locked --offline --manifest-path screenshare/Cargo.toml -p screenshare --test call-feedback --test thumbnail_viewport --timings",
      "environment": "Windows headless",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Local receipt shared-desktop.json"
    },
    {
      "command": "actionlint -config-file labels.yaml .github/workflows/codeql.yml .github/workflows/rust-codeql-trial.yml",
      "environment": "Windows with the custom runner labels",
      "artifact": "Local workflow check, exit 0",
      "platform": "Windows",
      "area": "infrastructure",
      "kind": "automated",
      "source": "self-reported",
      "result": "PASS"
    },
    {
      "command": "python -B .github/codeql/test_rust_trial.py",
      "environment": "Windows with the new library tracked",
      "artifact": "Local scope test, exit 0. Five POSIX tests skipped.",
      "platform": "Windows",
      "area": "infrastructure",
      "kind": "automated",
      "source": "self-reported",
      "result": "PASS"
    },
    {
      "command": "codeql database create db-preview-before --language=rust --build-mode=none --source-root=. --threads=4 --ram=8000",
      "environment": "Windows CodeQL 2.27.7, Rust 1.99.0, screenshare/android/preview at f4e8bd15",
      "artifact": "Local extract-preview-before.json",
      "platform": "Windows",
      "area": "infrastructure",
      "kind": "automated",
      "source": "self-reported",
      "result": "PASS"
    },
    {
      "command": "codeql database create db-preview-cold --language=rust --build-mode=none --source-root=. --threads=4 --ram=8000",
      "environment": "Windows CodeQL 2.27.7, Rust 1.99.0, screenshare/android/preview after sharing bindings",
      "artifact": "Local extract-preview-cold.json",
      "platform": "Windows",
      "area": "infrastructure",
      "kind": "automated",
      "source": "self-reported",
      "result": "PASS"
    },
    {
      "command": "codeql database create db-preview-warm --language=rust --build-mode=none --source-root=. --threads=4 --ram=8000",
      "environment": "Windows CodeQL 2.27.7, Rust 1.99.0, same preview with retained target",
      "artifact": "Local extract-preview-warm.json",
      "platform": "Windows",
      "area": "infrastructure",
      "kind": "automated",
      "source": "self-reported",
      "result": "PASS"
    },
    {
      "command": "codeql database create db-parity-types --language=rust --build-mode=none --source-root=. --threads=4 --ram=8000",
      "environment": "Windows CodeQL 2.27.7, Rust 1.99.0, screenshare/tests/flint-parity with FLINT_CODEQL_EXTRACT=1",
      "artifact": "Local extract-parity-types.json",
      "platform": "Windows",
      "area": "infrastructure",
      "kind": "automated",
      "source": "self-reported",
      "result": "PASS"
    },
    {
      "command": "codeql database create db-weekly --language=rust --build-mode=none --source-root=. --threads=4 --ram=8000 --codescanning-config=../weekly.yml",
      "environment": "Windows CodeQL 2.27.7, Rust 1.99.0, two-file scope fixture",
      "artifact": "Local extract-weekly.json",
      "platform": "Windows",
      "area": "infrastructure",
      "kind": "automated",
      "source": "self-reported",
      "result": "PASS"
    },
    {
      "command": "gh workflow run rust-codeql-trial.yml --ref main -f mode=full",
      "environment": "Trusted Linux CodeQL host",
      "artifact": "None before merge",
      "platform": "Linux",
      "area": "infrastructure",
      "kind": "automated",
      "source": "self-reported",
      "result": "NOT RUN",
      "reason": "The self-hosted job can only process trusted main."
    }
  ],
  "limitations": [
    "Headless tests use synthetic data. No phone, host capture, reference archive comparison or production service was exercised.",
    "Local database creation alone does not establish full Linux extraction, query completion or Code Scanning publication. Hosted PR checks are separate."
  ]
}
```

## Contract/coordination updates

Run **Rust CodeQL V1** with `full` or `weekly`. The older fast workflow still runs on PRs and main pushes. Dispatch both workflows separately to run all languages manually. The Monday 03:17 UTC scan retains the 18 reviewed exclusions. The monthly scan on day 1 at 04:43 UTC has no path exclusions.

## Acceptance criteria and remaining limitations

Local preview database creation took 433 s cold and 369 s warm. Manifest loading fell from 70.3 s to 4.8 s. The two test include warnings and six missing output directory warnings did not recur in the focused extractions. Verify both Tokio sites and SARIF processing on the merged commit. The first server scan populates its own Cargo cache.
