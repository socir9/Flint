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

## Linux

Reuse `screenshare/packaging/Dockerfile.arch` and existing Cargo registry/target
mounts; never update the pinned builder or rebuild Rust just to repackage.
`package-arch.py` now supports preparing regular **and** legacy-updater packages
in one invocation: input copies, license tar and common SHA-256 preparation happen
once. Variant work directories share only owned temporary files, not input/cache
hardlinks; desktop files remain isolated. makepkg still checks source hashes and
creates `.PKGINFO`; compiler, compression and signed-updater policy are unchanged.
Single-variant commands remain compatible. Hashing now streams large binaries.

```sh
# Inside the existing unprivileged Arch builder, using an already staged runtime:
python screenshare/scripts/package-arch.py --input RUNTIME --output NEW_OUTPUT --with-updater-bridge --dry-run
# Remove --dry-run to package both; --legacy-updater still selects only the bridge.
```

Do not install the generic `.tar.gz` with pacman; use the generated `.pkg.tar.zst`.
No new Linux build or release is necessary to test preparation logic. Local Arch
makepkg/zstd discovery succeeded; native end-to-end package generation was not run.

## Test Evidence

```json
{
  "version":1,
  "tests":[
    {"platform":"Windows","kind":"automated","area":"infrastructure","command":"python -m unittest test_task_workflow.WorkflowTests.test_release_test_guard_covers_direct_flags_and_toolchain test_task_workflow.WorkflowTests.test_dry_run_uses_existing_cache_without_artifacts test_task_workflow.WorkflowTests.test_target_override_cannot_bypass_cache_lock test_task_workflow.WorkflowTests.test_real_child_failure_and_repeat_do_not_overwrite_evidence test_task_workflow.WorkflowTests.test_cache_lease_prevents_overlapping_candidate_runs","environment":"Windows, Python 3; isolated fixtures, no desktop build","result":"PASS","source":"self-reported","artifact":"screenshare/scripts/test_task_workflow.py"},
    {"platform":"Windows","kind":"automated","area":"client","command":"python -m unittest discover -s screenshare/scripts -p test_package_arch.py","environment":"Windows, Python 3; isolated preparation fixtures with mocked makepkg","result":"PASS","source":"self-reported","artifact":"screenshare/scripts/test_package_arch.py"},
    {"platform":"Linux","kind":"automated","area":"infrastructure","command":"Native Linux execution of headless-checks.py / makepkg end-to-end package generation","environment":"Linux","result":"NOT RUN","source":"self-reported","artifact":"none - no Linux rebuild or production package generated","reason":"Portable preparation/cache logic checked on Windows; no expensive platform rebuild"}
  ],
  "limitations":["No new Windows executable/installer or end-to-end speed measurement. This removes repeated setup/HTML overhead, not Rust compilation or mandatory signing checks.","Hosted Actions may be budget-blocked; local PASS is not hosted CI PASS."]
}
```
