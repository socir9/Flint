## Summary

```text
manual dispatch on socir9/Flint main
  check exact ref and runner name before checkout
  prepare a private copy of the CodeQL 2.27.7 Rust query pack
  verify the type inference library and 38 unchanged query sources
  extract all Rust sources and run the experimental suite
  validate outputs and report aggregate counts in Actions
```

[Run 50472942122](https://github.com/socir9/Flint/actions/runs/50472942122) stopped after 12 of 38 queries. Type inference produced 1,058,618,233 intermediate rows for one operation in iteration 67. The trial factors the call site and candidate type out of the numbered path table, preserving the candidate check at each use. The patch targets [CodeQL's shared type inference library](https://github.com/github/codeql/blob/ddc0325ff08acb437bfaf503904ab96360fb169a/shared/typeinference/codeql/typeinference/internal/TypeInference.qll).

## Evidence

On a synthetic Rust crate, the target table dropped from 2,363,316 to 315,542 rows. The two suites returned identical CodeQL result hashes for all 38 queries. Evaluation took about 62 and 58 seconds respectively, excluding compilation. The fixture generated no alerts. A full Flint result is pending.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {"platform":"Windows","kind":"automated","area":"infrastructure","command":"actionlint.exe -config-file labels.yaml .github/workflows/rust-codeql-trial.yml","environment":"actionlint 1.7.12 with the runner's two custom labels","result":"PASS","source":"self-reported","artifact":"none","reason":"Validated manual workflow syntax."},
    {"platform":"Windows","kind":"automated","area":"infrastructure","command":"uv run --offline --with pyyaml python -B check.py","environment":"Temporary local harness, actual 2.27.7 library and trial evaluator log excerpts, simulated file inventory and SARIF","result":"PASS","source":"self-reported","artifact":"none","reason":"Checked Bash syntax, routing, patch hashes, 205 tracked files and rejection of stock plans, incomplete outputs, missing sources and unsuccessful invocations."},
    {"platform":"Linux","kind":"automated","area":"infrastructure","command":"python3 compare.py . && cmp stock.hashes lab.hashes","environment":"Prior isolated CLI 2.27.7 synthetic Cargo fixture on Linux, Rust 1.99.0, same patched library SHA256","result":"PASS","source":"self-reported","artifact":"local offline benchmark","reason":"The Cargo fixture passed with 38 matching results and 65 matching SARIF metrics. The earlier manifest-free fixture had an extraction error and the first compilation timed out at 28/38. The Cargo comparison reused those compiled plans."},
    {"platform":"Linux","kind":"automated","area":"infrastructure","command":"gh workflow run rust-codeql-trial.yml --ref main","environment":"Self-hosted GitHub Actions on trusted main","result":"NOT RUN","source":"self-reported","artifact":"none","reason":"Full trial is restricted to main after merge."}
  ],
  "limitations": ["The experiment does not establish alert coverage or a speedup for Flint. The helper is pinned to installed CodeQL 2.27.7 and the compiler log format. A cold trial includes compilation overhead."]
}
```

## Contract/coordination updates

Normal CodeQL schedules, categories and uploads remain unchanged. The trial has read-only contents access, uses the existing Rust concurrency group and a 720-minute limit, and writes its database, compilation cache and SARIF under runner temp. Only counts and a digest are recorded in the step summary. This workflow does not upload SARIF.

## Merge Danger

Reversible by reverting the trial files. A dispatch occupies the shared runner and can delay another Rust scan.

## Acceptance criteria and remaining limitations

Check that all 38 query outputs exist, every tracked Rust file is in the baseline, the factored predicate is present in the evaluator log, and local SARIF reports successful execution. Keep experimental results separate from official Code Scanning.
