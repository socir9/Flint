## Summary

```diff
- Rust jobs on any dispatch ref, 360 min, automatic resource limits
+ Rust jobs on socir9/Flint main, 1440 min, 20 threads, 40960 MiB
```

Weekly keeps its reviewed exclusions. Full keeps every path. Both keep the default query suite, distinct SARIF categories and shared concurrency group. Checkout leaves no persisted Git credentials.

## Evidence

[Full scan 50382996015](https://github.com/socir9/Flint/actions/runs/50382996015) hit eight hours after 12 of 38 queries on a trial branch. Earlier 200 and 222 minute measurements used an existing weekly database and excluded extraction. The new budget leaves 8 GiB below the 48 GiB service limit. Completion time under load remains unknown.

A local simulation of the job conditions found 133 mismatches across 1,200 combinations before the change and zero after it. Git Bash accepted only the exact main ref among five tested refs. These workflow checks apply to this revision. A different workflow or an older branch can still target a repository runner.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {"platform":"Windows","kind":"automated","area":"infrastructure","command":"actionlint.exe -config-file labels.yaml .github/workflows/codeql.yml","environment":"actionlint 1.7.12 with runner labels codeql-rust and technolutions","result":"PASS","source":"self-reported","artifact":"none","reason":"Workflow parses with both custom runner labels declared."},
    {"platform":"Windows","kind":"automated","area":"infrastructure","command":"uv run --offline --with pyyaml python check.py","environment":"Local temporary PyYAML 6.0.5 harness over repository, ref, event, mode and cron","result":"PASS","source":"self-reported","artifact":"none","reason":"Both conditions matched the expected matrix. Resource inputs, categories and scope checked."},
    {"platform":"Linux","kind":"automated","area":"infrastructure","command":"gh workflow run codeql.yml --ref main -f mode=rust-full","environment":"Self-hosted GitHub Actions","result":"NOT RUN","source":"self-reported","artifact":"none","reason":"The updated job runs only after merge on trusted main."}
  ],
  "limitations": ["A successful full job and processed SARIF on the merged SHA remain to be verified."]
}
```

## Contract/coordination updates

No application contracts change.

## Merge Danger

This change is reversible. Both Rust jobs may occupy the shared runner for up to a day. Keep the main restriction if reverting the resource changes.

## Acceptance criteria and remaining limitations

Require a successful full job, completed query evaluation and a processed Code Scanning analysis for the merged SHA under `/language:rust/full`.
