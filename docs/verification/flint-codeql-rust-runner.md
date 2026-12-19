## Summary

```diff
- Weekly Rust job     1440 min
- Full Rust job       1440 min
+ Weekly Rust job      360 min
+ Full Rust job        720 min
```

These limits bound how long each scan can occupy the shared runner. Both retain 20 threads, 40960 MiB, the existing query suite, the main branch checks and the shared concurrency group. The weekly exclusions and unrestricted full scan keep their separate SARIF categories.

## Evidence

[PR #313](https://github.com/socir9/Flint/pull/313) allowed a day for each scan. The new limits apply to future jobs. [Full run 50472942122](https://github.com/socir9/Flint/actions/runs/50472942122) started on the previous workflow. The earlier eight-hour trial ended at 12/38 queries, so full completion within twelve hours is still unproven.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {"platform":"Windows","kind":"automated","area":"infrastructure","command":"actionlint.exe -config-file labels.yaml .github/workflows/codeql.yml","environment":"actionlint 1.7.12 with runner labels codeql-rust and technolutions","result":"PASS","source":"self-reported","artifact":"none","reason":"Validated the updated workflow syntax."},
    {"platform":"Windows","kind":"automated","area":"infrastructure","command":"uv run --offline --with pyyaml python timeouts.py 360 720","environment":"Local temporary PyYAML 6.0.5 harness","result":"PASS","source":"self-reported","artifact":"none","reason":"The original 1440-minute settings failed the check. The new workflow matches cd4ee30f except for both timeouts. All 1200 simulated condition cases matched."},
    {"platform":"Linux","kind":"automated","area":"infrastructure","command":"gh workflow run codeql.yml --ref main -f mode=rust-full","environment":"Self-hosted GitHub Actions","result":"NOT RUN","source":"self-reported","artifact":"none","reason":"The active full scan started before this change. A duplicate scan would occupy the shared runner."}
  ],
  "limitations": ["Actual scan durations and SARIF processing under the shorter limits remain unverified."]
}
```

## Contract/coordination updates

No application contracts change.

## Merge Danger

The timeouts are reversible. A scan that reaches its limit may finish without publishing SARIF.

## Acceptance criteria and remaining limitations

Weekly and full Rust jobs use 360 and 720 minutes respectively. Fast scans retain their 45-minute budget.
