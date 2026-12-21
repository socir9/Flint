# Flint selective CI and Rust CodeQL follow-up

## Implemented

- ScreenShare Windows and Linux workspace tests now run as two parallel shards.
  The existing `Headless windows-2022` and `Headless ubuntu-24.04` jobs remain
  required aggregators and fail when either shard fails.
- ScreenShare, Android, CodeQL, Integration and Test Evidence workflows now use
  path filters. Markdown-only changes no longer start these code checks.
- CodeQL records a private evaluator profile in the step summary. It reports
  TypeInference iteration counts and the largest generated relations without
  exposing source diagnostics or SARIF findings.
- CodeQL exposes an explicit `persistent-experiment` evaluator-cache mode.
  Scheduled scans keep the default `off` mode. CodeQL owns invalidation and the
  private cache is capped at 8 GiB.
- Backend keeps its existing server, contract, infrastructure and compose path
  filter. The full pytest step now records its 20 slowest tests to support a
  later safe shard decision.

## Overlay decision

An overlay PR workflow was not enabled in this change. The repository has a
public pull request surface and a self-hosted runner. An overlay database made
from PR code would need a trusted base database and a strict hosted-runner
boundary. Running untrusted PR code on the trusted Rust host would violate the
runner policy. The CodeQL profile and weekly scope remain available for the
next safe overlay design.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {"platform":"Windows","kind":"automated","area":"client","command":"cargo +1.98.0 test --locked --offline --package screenshare --all-targets","environment":"Windows local process with the existing ScreenShare target cache","result":"PASS","source":"self-reported","artifact":"local process output in session"},
    {"platform":"Windows","kind":"automated","area":"client","command":"cargo +1.98.0 test --locked --offline --workspace --exclude screenshare --all-targets","environment":"Windows local process with the existing ScreenShare target cache","result":"PASS","source":"self-reported","artifact":"local process output in session"},
    {"platform":"Windows","kind":"automated","area":"infrastructure","command":"actionlint -config-file labels.yaml .github/workflows/*.yml","environment":"Windows local workflow validation","result":"PASS","source":"self-reported","artifact":"actionlint exit 0"},
    {"platform":"Linux","kind":"automated","area":"infrastructure","command":"actionlint -config-file labels.yaml .github/workflows/*.yml","environment":"Linux hosted execution pending in PR CI","result":"NOT RUN","source":"self-reported","artifact":"none — local actionlint ran on Windows","reason":"Hosted Linux workflow execution is supplied by the pull request checks."}
  ],
  "limitations": ["No physical Android device or emulator was used.","The Rust profile and evaluator-cache mode require a trusted full-scan comparison before claiming a speed gain.","Overlay PR analysis remains disabled because untrusted PR code must not run on the trusted self-hosted runner."]
}
```

## Local verification

- `actionlint` over all workflow files passed.
- YAML parsing over all workflow files passed.
- `cargo +1.98.0 test --locked --offline --workspace --exclude screenshare --all-targets --no-run` passed.
- `cargo +1.98.0 test --locked --offline --package screenshare --lib --no-run` passed with the existing Windows target cache.
- `cargo +1.98.0 test --locked --offline --package screenshare --all-targets` passed.
- `cargo +1.98.0 test --locked --offline --workspace --exclude screenshare --all-targets` passed.

## Acceptance criteria and remaining limitations

Hosted CI must confirm that the two shards run concurrently and that a failed shard fails the existing aggregator job. Backend pytest sharding remains disabled until database and service isolation are proven.

The evaluator-cache experiment was added but not run. It must be dispatched explicitly on trusted `main` and compared with the default-mode full scan before enabling it for scheduled runs.
