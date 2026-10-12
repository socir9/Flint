# ScreenShare client ownership

Own this supplied Rust/Slint replacement client, client CI, packaging and client
coordination. Consume existing contracts and backend. Set DISABLE_TELEMETRY=1.
Use headless tests and owned synthetic media; no visible host GUIs or host capture.
Keep credentials outside Git/evidence. Preserve backend, data and historical
release artifacts. Report exact process results, Windows/Linux evidence and limits.

## Efficient task execution

- Start with the smallest useful read or measurement. If investigation grows beyond
  two minutes without a concrete result, narrow the next check instead of designing
  a broader harness. Keep user updates at least once per minute during ongoing work.
- Reuse `scripts/headless-checks.py` for checks/builds; it records process outcomes,
  timings and Cargo timing HTML. Reuse `scripts/task-report.py` for evidence tables.
  Do not recreate task-local recorders or manually transcribe command durations.
- Tests normally use the test/dev profile, without release/LTO. Use an explicit
  `--release-test-reason` only when optimized behavior is the regression under test.
  Keep release/LTO for shipped binaries; do not weaken production optimization.
- Keep a persistent target directory, toolchain, trust and flags per platform.
  Keep package/features selection stable within a task. Do not clean caches or
  preserve timestamps across changed source contents to manufacture a cache hit.
- For a narrow updater change use `-p orbitchat-update`, not the whole client.
  Build only requested/affected platforms; do not infer an Android release from a
  Linux-only defect. Independent Windows/Linux builds may run concurrently using
  different caches. Never share a cache between simultaneous uncontrolled builds.
- Run the focused regression before packaging; repeat only after relevant changes
  or an unexplained failure. Batch independent reads and transfers. Keep evidence
  with the code in one PR when practical; avoid a second PR just for generated logs.
- Start a task clock with `task-report.py start <evidence-dir>` and generate the
  report from receipts. Unmeasured time is not automatically idle time. If a Cargo
  command is slow, inspect its timing HTML before guessing about networking/LTO.
- For an unexpected rebuild of unchanged sources, inspect Cargo fingerprint
  diagnostics (`CARGO_LOG=cargo::core::compiler::fingerprint=info`). Resolve watched
  build-script paths against `CARGO_MANIFEST_DIR`; workspace-relative `file!()` is
  not a valid member-relative `rerun-if-changed` path.
