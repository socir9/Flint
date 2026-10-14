# Local build workflow optimizations

No clean, release, publication or deployment is implicit. Keep existing target,
Cargo registry, Gradle, SDK/NDK and Docker caches; generated artifacts stay ignored.

## Windows

The existing `screenshare/scripts/headless-checks.py` already provides a cache
lease, process exit receipts and stage wall times. Do not create another runner.
It now defaults to `CARGO_TARGET_DIR` or the main checkout's `screenshare/target`,
including feature worktrees. Existing explicit `--target-dir` remains supported.
Normal runs no longer generate/copy bulky Cargo HTML; use `--cargo-timings` only
for compiler diagnosis. JSON process/wall/cache-wait evidence remains intact.

```powershell
# Inspect first, without a build or output files. Remove --dry-run to build.
python screenshare/scripts/headless-checks.py --dry-run --release --evidence-dir screenshare/artifacts/builds windows-release -- cargo build --locked --manifest-path screenshare/Cargo.toml --workspace
```

Keep production flags, public trust and toolchain stable to retain Cargo reuse.
For helper-only changes use `-p orbitchat-update`, not `--workspace`. Existing
`package-runtime.py`, `windows-authenticode-sign.ps1` and
`build-windows-installer.py` already accept built/signed inputs: packaging an
unchanged binary does not require rebuilding the application. The installer
already uses `lzma2/fast`. Signature/identity checks and updater remain unchanged.

## Test Evidence

```json
{
  "version":1,
  "tests":[
    {"platform":"Windows","kind":"automated","area":"infrastructure","command":"python -m unittest test_task_workflow.WorkflowTests.test_release_test_guard_covers_direct_flags_and_toolchain test_task_workflow.WorkflowTests.test_dry_run_uses_existing_cache_without_artifacts test_task_workflow.WorkflowTests.test_target_override_cannot_bypass_cache_lock test_task_workflow.WorkflowTests.test_real_child_failure_and_repeat_do_not_overwrite_evidence test_task_workflow.WorkflowTests.test_cache_lease_prevents_overlapping_candidate_runs","environment":"Windows, Python 3; isolated fixtures, no desktop build","result":"PASS","source":"self-reported","artifact":"screenshare/scripts/test_task_workflow.py"},
    {"platform":"Linux","kind":"automated","area":"infrastructure","command":"Native Linux execution of headless-checks.py","environment":"Linux","result":"NOT RUN","source":"self-reported","artifact":"none - no Linux build requested for this runner change","reason":"Portable command/cache logic checked on Windows; no expensive platform rebuild"}
  ],
  "limitations":["No new Windows executable/installer or end-to-end speed measurement. This removes repeated setup/HTML overhead, not Rust compilation or mandatory signing checks.","Hosted Actions may be budget-blocked; local PASS is not hosted CI PASS."]
}
```
