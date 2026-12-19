## Summary

```diff
- per-run compilation cache under RUNNER_TEMP
+ private runner-local cache under RUNNER_TOOL_CACHE, CodeQL limit 1024 MB
+ evaluator off-heap allocation 17920 MiB within the same 40960 MiB RAM budget
```

Only the manually dispatched Rust inference trial changes. The path identifies the pinned CLI, query pack and modified inference library. The runner must own the cache and its mode must be 0700. This job keeps the source database and intermediate results in runner temp. After local verification, the successful SARIF is uploaded to Code Scanning as `/language:rust/full`.

## Evidence

[Trial 50499539954](https://github.com/socir9/Flint/actions/runs/50499539954) started on the previous settings. Its JVM used a 17161 MiB maximum heap. On the existing weekly dataset, the same CodeQL CLI resolved a 20512 MiB maximum heap with the proposed split. The workflow logs the resolved settings for its actual dataset. Future dispatches can reuse matching plans. The total budget and 20 worker threads stay unchanged.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {"platform":"Windows","kind":"automated","area":"infrastructure","command":"actionlint.exe -config-file labels.yaml .github/workflows/rust-codeql-trial.yml","environment":"actionlint 1.7.12 with codeql-rust and technolutions labels","result":"PASS","source":"self-reported","artifact":"none","reason":"Checked trial workflow syntax."},
    {"platform":"Windows","kind":"automated","area":"infrastructure","command":"uv run --offline --with pyyaml python -B cachetest.py","environment":"Temporary local PyYAML and Git Bash harness","result":"PASS","source":"self-reported","artifact":"none","reason":"Failed on the old cache settings. Verified Bash syntax, trial-only diff, stable cache path, 1024 MB limit, RAM split, unchanged routing, permissions and extraction."},
    {"platform":"Linux","kind":"automated","area":"infrastructure","command":"codeql resolve ram --ram=40960 --off-heap-ram=17920 --dataset=work/db-weekly/db-rust --format=json","environment":"CodeQL CLI 2.27.7 on Ubuntu","result":"PASS","source":"self-reported","artifact":"none","reason":"Resolved -J-Xmx20512M on the historical Rust dataset. A separate one-query CLI smoke test passed both cache and memory options to the evaluator and exported local SARIF."},
    {"platform":"Linux","kind":"automated","area":"infrastructure","command":"codeql query compile --threads=2 --ram=3072 --compilation-cache=<private-copy> --compilation-cache-size=1024 --no-default-compilation-cache -vv <patched-suite>","environment":"CLI 2.27.7, host runner account, separate verified snapshot of 491 plan files","result":"PASS","source":"self-reported","artifact":"none","reason":"38 distinct cache hits and zero optimizations. The first log check assumed a different CLI message. Verbose mode verified the hits."},
    {"platform":"Linux","kind":"automated","area":"infrastructure","command":"gh workflow run rust-codeql-trial.yml --ref main","environment":"Self-hosted GitHub Actions runner 52","result":"NOT RUN","source":"self-reported","artifact":"none","reason":"The workflow change must merge before the optimized SARIF upload is dispatched."}
  ],
  "limitations": ["Completion time and memory pressure on the next full run remain unmeasured. This trial uses an advanced CLI memory setting. More JVM heap leaves less evaluator memory outside the heap."]
}
```

## Contract/coordination updates

Regular Code Scanning jobs, host resource caps, priority and timeout remain unchanged. The trial upload uses `security-events: write` and the `/language:rust/full` category. Default Setup remains configured without Rust.

## Merge Danger

Reversible by restoring the previous trial step. Disk use can differ from the compilation cache budget due to directory and filesystem overhead. No production service restart is needed.

## Acceptance criteria and remaining limitations

The next trial must validate all 38 query outputs and the experimental predicate, then produce a successful Code Scanning SARIF processing result. Check actual cache hits and compare memory pressure, evaluation time and extraction coverage against the previous trial. The trial currently reports five Rust extraction-error files, so coverage must be reviewed after upload.
