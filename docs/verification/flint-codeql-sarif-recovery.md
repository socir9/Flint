## Summary

```text
trusted main on the dedicated Rust runner
  check private recovery storage and test it with synthetic files
  extract and evaluate the existing 38-query suite
  validate outputs and save a private, checksum-verified SARIF copy
  submit /language:rust/full and wait for GitHub processing
```

[Run 50547590727](https://github.com/socir9/Flint/actions/runs/50547590727/job/155969186611) completed analysis but GitHub rejected the results because default setup was enabled. GitHub [requires default setup to be disabled](https://docs.github.com/en/code-security/reference/code-scanning/sarif-files/troubleshoot-sarif-uploads/default-setup-enabled) for externally generated CodeQL SARIF. The repository has returned to advanced setup. The original advanced workflow handles Actions, C/C++, Python, Java/Kotlin and scheduled Rust jobs.

## Evidence

Previously, runner cleanup removed the only report after a processing failure. Now the manual trial retains the original SARIF before the upload action runs. A failed upload still fails the job. No source database, credentials or public artifact are retained by the recovery step.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {"platform":"Windows","kind":"automated","area":"infrastructure","command":"actionlint.exe -config-file labels.yaml .github/workflows/rust-codeql-trial.yml .github/workflows/codeql.yml","environment":"actionlint 1.7.12 with the two custom labels","result":"PASS","source":"self-reported","artifact":"none","reason":"Both workflow files passed validation."},
    {"platform":"Windows","kind":"automated","area":"infrastructure","command":"uv run --offline --with pyyaml python -B recovercheck.py","environment":"Temporary local PyYAML and Git Bash harness with fixture outputs and mocked persistence","result":"PASS","source":"self-reported","artifact":"none","reason":"Verified main-only routing, permissions, pack hashes, failed output rejection, cache and RAM settings, archive before upload and explicit processing wait."},
    {"platform":"Linux","kind":"automated","area":"infrastructure","command":"python3 -B test_rust_trial.py -v","environment":"Ubuntu, unprivileged temporary directory with synthetic reports","result":"PASS","source":"self-reported","artifact":"none","reason":"Four tests passed for file contents, permissions, retry identity, no overwrite, unsafe paths and digest mismatch."},
    {"platform":"Linux","kind":"automated","area":"infrastructure","command":"gh workflow run rust-codeql-trial.yml --ref main","environment":"Runner 52","result":"NOT RUN","source":"self-reported","artifact":"none","reason":"Dispatch requires the merged workflow on trusted main."}
  ],
  "limitations": ["The previous run reported five extraction-error files. These changes do not modify extraction or guarantee a successful Rust upload."]
}
```

## Contract/coordination updates

Recovery files are local to the runner under `$RUNNER_TOOL_CACHE/flint-rust-sarif/<run>-<attempt>-<sha>.sarif`. The directory requires mode 0700 and the runner account as owner. Each file is created privately and published without replacing an earlier copy. A process using the same account can access the files. Keep this runner restricted to trusted jobs. Retention is manual.

## Merge Danger

Reverting the trial changes removes future recovery copies from the workflow. Existing copies remain on the host. Enabling default setup again would block custom CodeQL uploads.

## Acceptance criteria and remaining limitations

Verify a successful upload step and a processed CodeQL analysis on the correct main SHA and Rust category. A local validation pass alone cannot confirm publication. Review extraction warnings separately.
