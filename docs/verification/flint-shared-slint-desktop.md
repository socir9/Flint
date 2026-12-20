## Summary

The desktop library now exports the generated Slint bindings through `screenshare::ui`. The app, 12 examples and 11 integration tests import those bindings. The two test sources included by Android preview still generate bindings for their own target.

```diff
- slint::include_modules!();
+ use screenshare::ui::*;
```

## Evidence

On the earlier 45b007c4 baseline, the paired Windows checks with warm dependencies took 178.7 s and 65.1 s. Windows CodeQL 2.27.7 overflowed its stack during dependency extraction in both versions. A limited comparison on the 205 project source files recorded before the failures counted 372,050 and 156,050 method and qualified calls. All 216,000 fewer calls were at desktop macro expansion sites. A full scan is needed to measure the impact on security analysis.

The integrated branch is based on 4f10ee79 (0.2.55, 206 Rust files). Only the imports changed in media-preview.rs and chat-hover.rs, preserving upstream changes. All 120 enabled tests across 11 headless suites passed. The optional history benchmark also passed in three separate processes.

The [first Windows CI job](https://github.com/socir9/Flint/actions/runs/50661281542/job/156324414639) passed the application tests and failed the build freshness fixture. Its fictitious executable name was rejected by the Windows resource helper. The fixture now uses the real updater build script and binary name. The assertions still require an initial build, reuse on the next build, and invalidation on a shared resource edit.

### Integrated Windows timings in seconds

| Step | Seconds | Outcome |
| --- | ---: | --- |
| integrated-ui | 176.531 | PASS |
| integrated-check | 118.098 | PASS |
| history-1000 | 2.988 | PASS |
| history-100 | 2.983 | PASS |
| history-10000 | 2.933 | PASS |

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "$env:FLINT_HISTORY_BENCH_ROWS=\"100\"\ncargo test --locked --offline --manifest-path screenshare/Cargo.toml -p screenshare --test chat-history-scale -- --ignored --exact measure_desktop_history_scale --nocapture",
      "environment": "Windows x64, Rust 1.98.0, four jobs, local headless-checks.py",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Local process receipt history-100.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "$env:FLINT_HISTORY_BENCH_ROWS=\"1000\"\ncargo test --locked --offline --manifest-path screenshare/Cargo.toml -p screenshare --test chat-history-scale -- --ignored --exact measure_desktop_history_scale --nocapture",
      "environment": "Windows x64, Rust 1.98.0, four jobs, local headless-checks.py",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Local process receipt history-1000.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "$env:FLINT_HISTORY_BENCH_ROWS=\"10000\"\ncargo test --locked --offline --manifest-path screenshare/Cargo.toml -p screenshare --test chat-history-scale -- --ignored --exact measure_desktop_history_scale --nocapture",
      "environment": "Windows x64, Rust 1.98.0, four jobs, local headless-checks.py",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Local process receipt history-10000.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo check --locked --offline --manifest-path screenshare/Cargo.toml -p screenshare --all-targets --timings",
      "environment": "Windows x64, Rust 1.98.0, four jobs, local headless-checks.py",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Local process receipt integrated-check.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --locked --offline --manifest-path screenshare/Cargo.toml -p screenshare --test ui_layout --test chat-hover --test chat-history-scale --test chat-history-scroll --test emoji-rendering --test gui_zip_ui --test audio_preferences --test settings_scroll --test android_microphone_state --test call-feedback --test thumbnail_viewport --timings",
      "environment": "Windows x64, Rust 1.98.0, four jobs, local headless-checks.py",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Local process receipt integrated-ui.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "python -m unittest discover -s screenshare/scripts -p test_task_workflow.py -k test_member_resource_source_is_fresh_until_actual_change -v",
      "environment": "Windows x64, MSVC, before fixture fix",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "https://github.com/socir9/Flint/actions/runs/50661281542/job/156324414639",
      "reason": "Reproduced Unknown desktop executable locally with the old fixture."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "python -m unittest discover -s screenshare/scripts -p test_task_workflow.py -v",
      "environment": "Windows x64, MSVC, after fixture fix",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Local workflow-after.log",
      "reason": "All nine tests passed."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "cargo +1.98.0 test --workspace --locked --manifest-path screenshare/Cargo.toml --all-targets",
      "environment": "GitHub Actions ubuntu-24.04",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none",
      "reason": "Linux validation runs in the ScreenShare pull request workflow."
    }
  ],
  "limitations": [
    "Local receipts cover Windows with synthetic fixtures. Hosted checks are reported separately by GitHub.",
    "No physical device or interactive desktop testing. The Rust CodeQL trial can run only after merge on trusted main."
  ]
}
```

## Contract/coordination updates

No changes to Slint layouts, Android sources, Cargo dependencies, backend contracts or CI configuration.

## Merge Danger

Reversible by reverting the shared imports and module together. A change to generated types now affects the desktop library and its dependents. Client CI checks Windows and Linux including packaging-related targets. This change does not publish binaries.

## Acceptance criteria and remaining limitations

Require green headless CI before merge. Run the existing full Rust workflow on trusted main afterward. Check the source baseline, extraction diagnostics, 38 query outputs and processed SARIF. Other changes between the earlier baseline and 0.2.55 and variable host load limit direct timing comparisons.
