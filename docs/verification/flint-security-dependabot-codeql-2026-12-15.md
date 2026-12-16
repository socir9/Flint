# Flint security hardening, Dependabot infrastructure and CodeQL optimization

Date: 2026-12-15. Scope: ZIP advisory, Dependabot configuration, tiered Rust CodeQL.
Status snapshot: 2026-12-15 14:30 UTC.

Pull requests:

- [#286](https://github.com/socir9/Flint/pull/286) - Critical ZIP security fix (`fix/zip-advisory-309`).
- [#287](https://github.com/socir9/Flint/pull/287) - Dependabot infrastructure (`chore/dependabot-infrastructure`).
- [#288](https://github.com/socir9/Flint/pull/288) - CodeQL performance and coverage (`perf/codeql-rust-tiered`).

Commits:

- [`8cb6711a`](https://github.com/socir9/Flint/commit/8cb6711abd7d1355878399de9dc7e434c9d8243b) - ZIP fix.
- [`2fc453bd`](https://github.com/socir9/Flint/commit/2fc453bd0645c7f8a47647192ba0ff591a1d627c) - Dependabot config.
- [`b9cdd899`](https://github.com/socir9/Flint/commit/b9cdd89999fd1e652e2c0cbdd10245fe064eb696) - CodeQL tiers.

## Security

| Item | Value |
| --- | --- |
| Advisory | GHSA-m665-v7pm-7grj / CVE-2026-115905 |
| Class | Dual-header parser differential ("zip cloaking"), CWE-436 / CWE-20 |
| Vulnerable range | `zip <= 9.0.4` |
| First patched | 9.0.5 |
| Previous version | 8.6.0 (direct, `update-core` and `release-tool`) and 0.6.6 (transitive build dependency) |
| New version | 9.9.0; `zip 0.6.6` removed by `webrtc-sys-build` 0.3.22 |
| MSRV | zip 9.9.0 needs 1.89; project is 1.92 |
| Alert #309 | Open; closes only after this reaches `main` and Dependabot re-scans |

Applied protections and audit result:

- `update-core` parses Windows ZIPs only through `zip::ZipArchive` (central directory) for both inventory and extraction; the vulnerable streaming reader is not used.
- Names pass `safe_path`: ASCII only, no empty/`.`/`..` components, no backslash, drive, ADS, reserved Windows names, trailing dot/space, duplicates case-insensitively.
- Extraction uses `cap-std` capability directories, no-follow opens, `create_new`, reparse-point and directory checks; no path is resolved after obtaining its capability.
- Limits: 20,000 files, 1 GiB per file, 8 GiB total, declared-size enforcement, truncated-member rejection.
- Symlinks, special files, privileged modes and encrypted entries are rejected. CRC corruption is covered by a test.
- Package bytes are hash-verified, the manifest is Ed25519-verified, and installation is a journaled directory-swap transaction with rollback and recovery that verifies both trees before touching them.
- No additional gap was found for this advisory class.

Regression tests added: dual-header archive uses the central-directory name for inventory and extraction; an unsafe central name is rejected even with a benign local header; extraction writes nothing outside the destination.

Residual risk: the dependency graph still reports 42 non-ZIP advisory entries in other crates (`rustls`, `zstd`, `serde_json`, `cookie`, `curve25519-dalek`, and others). They are outside this task; Dependabot will surface them once configured.

## Dependabot

Actual cause of the `Cargo.lock` error: no `.github/dependabot.yml` existed, and the alert points at `screenshare/update-core/Cargo.toml`, a workspace member. A Cargo workspace has exactly one lockfile, `screenshare/Cargo.lock`, at the workspace root. An update job must run where both the manifest and the lockfile are resolved. The dependency-graph SBOM already indexes `zip 8.6.0` and `zip 0.6.6`, so graph indexing is healthy.

No `update-core/Cargo.lock` was created: Cargo ignores member lockfiles and a second lockfile could diverge.

Ecosystems and workspaces detected:

| Ecosystem | Workspace roots | Manifest / lockfile |
| --- | --- | --- |
| Cargo | `/screenshare`, `/screenshare/android`, `/screenshare/android/preview`, `/screenshare/tests/flint-parity` | `Cargo.toml` + tracked `Cargo.lock` each |
| uv | `/server`, `/infra/network` | `pyproject.toml` + tracked `uv.lock` each |
| Gradle | `/` (root composite includes both Android builds) | `build.gradle`, `settings.gradle`; no lockfile used |
| GitHub Actions | `/` | workflows pinned to commit SHAs |
| Docker | `/server`, `/infra/minio`, `/screenshare/packaging` | Dockerfiles |
| Docker Compose | `/`, `/deploy` | `compose*.yaml` |

Created lockfiles: **none**. Existing lockfiles: six (four Cargo, two uv), all tracked by Git, all consistent with their manifests (`cargo metadata --locked`, `uv lock --check`). Modified files: `.github/dependabot.yml` (new) and this report set.

Configuration status: version updates are grouped for minor/patch updates; security updates remain ungrouped so critical fixes stay separate; `open-pull-requests-limit` is 3-5; labels use the existing `dependencies` and `python:uv` labels; Actions stay SHA-pinned and are updated by Dependabot.

Confirmed: the config is valid YAML and every configured directory exists. Pending: Dependabot jobs can only be observed after merge to `main`; alert #309 closure depends on the ZIP PR.

## CodeQL

Details: [`flint-codeql-rust-tiered-2026-12-15.md`](flint-codeql-rust-tiered-2026-12-15.md) and the inventory [`docs/codeql-rust-inventory.md`](../codeql-rust-inventory.md).

Runner parameters (real, from run 49525692866): ubuntu-26.04, 4 vCPU, 16 GB RAM, 4 CodeQL threads, 14,569 MB RAM budget. CodeQL CLI 2.27.7, Rust query pack 0.1.48.

Slowest stages: query evaluation (>80 min and still running when cancelled at 101.4 min total), extraction 17.3 min, database finalize ~4 min. Database: 1,009.48 MiB relations + 56.03 MiB string pool; source archive 67.70 MiB.

Slowest queries: **unknown**. Only `ExtractionWarnings` completed (29.9 s); the other 37 were still running at cancellation. They are not guessed.

Analyzed Rust files: 205 before; 187 in the weekly scan and 205 in the full scan after this change. Weekly exclusions: 18 files / 65 KB, each justified in the inventory. Critical code retained: all production crates, updater tests, backend-live, archive/download/install/store/manifest tests, and every example with real network, media, file or system behaviour.

Schedule: fast languages on PR and `main` push; Rust weekly Monday 03:17 UTC; Rust full monthly on day 1 at 04:43 UTC. Categories `/language:rust/weekly` and `/language:rust/full` keep alert origins separate so the weekly scan cannot close full-scan alerts.

Benchmark:

| Metric | Before | After | Difference |
| --- | ---: | ---: | ---: |
| Rust files | 205 | 187 weekly / 205 full | -18 (-8.8%) weekly |
| Rust source | 2,513.8 KB | 2,448.6 KB weekly | -65.2 KB (-2.6%) |
| Rust lines | 65,418 | 63,747 weekly | -1,671 (-2.6%) |
| CodeQL database | ~1,065 MiB | 916 MiB weekly | -149 MiB (-14.0%) |
| Extraction | 17.3 min | 12.5 min weekly | -4.8 min (-27.7%) |
| Analysis | >80 min, cancelled | >135 min, timed out at 150 | no completed scan |
| Peak RAM | unknown | unknown | not measured |
| Queries | 38 | 38 | 0 |
| Completed queries | 1 | 3 | +2 |
| Alerts | unknown (no SARIF) | unknown (timed out) | not measured |
| **Real speedup** | - | - | **none demonstrated; weekly scan times out** |

The Weekly run (`49589550546`) timed out after 149.6 minutes with 3/38 queries complete. The Full run (`49589554948`) is still in progress on the same commit and is not reported as complete.

Coverage impact: the full monthly scan keeps every Rust file, so nothing loses analysis permanently. Remaining options: larger runner (rejected, unavailable for a personal account), disabling specific slow queries (needs per-query data and user consent), and keeping the CodeQL CLI fresh (Dependabot).

## GitHub

Snapshot: 2026-12-15 15:20 UTC, after the PR closure pass.

| Check | PR #286 | PR #287 | PR #288 |
| --- | --- | --- | --- |
| CodeQL fast languages | success | success | success |
| Weekly/full Rust | skipped on PR (expected) | skipped on PR (expected) | skipped on PR (expected) |
| Android | success | success | success |
| ScreenShare Linux | success | success (rerun) | failure on the pre-existing checkpoint race; fix pushed, rerun pending |
| ScreenShare Windows | success | success | pending |
| Copilot threads | 0 inline; overview answered | 1: rejected as false positive, resolved | 5: all valid, fixed and resolved |
| Mergeability | mergeable; ruleset admin bypass | mergeable; ruleset admin bypass | mergeable; ruleset admin bypass |

The repeated ScreenShare failure is not random flakiness. The progress callback reports bytes received, but the resume checkpoint is persisted only every 5 seconds or 64 MiB. The test cancelled right after the callback and the next attempt correctly resumed from the last durable checkpoint, which was often 0 (observed ranges `[0, 0]` instead of `[0, 8388608]`). The fix waits for the journal's committed offset before cancelling; no assertion was weakened. The targeted test then passed 5/5 locally and ~5.8 s per run.

Copilot statistics: 6 inline threads (1 on #287, 5 on #288) and 3 overview summaries (#288 was reviewed twice). 5 threads were valid and fixed; 1 was rejected with the `dependabot-core` file-fetcher source as evidence. The #286 overview lockfile note was analyzed and answered - no package version was downgraded, `tempfile 3.27.0` only re-resolved to already-present dependency versions after removing `zip 0.6.6` - so no change was needed. No Copilot-caused error remains.

`mergeStateStatus` is `BLOCKED` for all three even with green checks. The repository ruleset lists the admin RepositoryRole as a bypass actor (`bypass_mode: always`), so the owner can merge from the UI. The agent performed no merge.

Recommended merge order: #286 first (critical security fix, all checks green), then #287 (independent Dependabot config), then #288 (CI-only, after its final CodeQL run is green).

Completed: ZIP fix and tests, updater audit, Dependabot configuration, Rust inventory and tiering, diagnostics, Copilot triage, reports.
Pending: PR #288 ScreenShare rerun, Dependabot job observation after merge, alert #309 closure, Rust runtime benchmark, weekly schedule observation.
Blockers: no technical blocker in #286; #287 and #288 need their final CI results; runtime benchmark needs a post-merge full scan.

## Execution summary

| Task | Status | Evidence | Remaining risk |
| --- | --- | --- | --- |
| ZIP fix | Done, PR #286 | `zip 9.9.0`; tests; OSV audit | Alert closure pending merge |
| Updater audit | Done | Code review of `update-core`/`update-helper`/`release-tool`; dual-header tests | No gap found; review is not a formal proof |
| Dependabot fix | Configured, PR #287 | `dependabot.yml`; lockfile checks | Job behavior pending merge |
| Required files | Done | Six tracked lockfiles; no new lockfile needed | - |
| Ecosystem configuration | Done | cargo, uv, gradle, actions, docker, docker-compose; `Dockerfile.arch` matches dependabot-core's Dockerfile regexp | - |
| Rust classification | Done | 205 tracked files; 18 exclusions | Heuristic + manual review |
| CodeQL weekly | Implemented, PR #288 | `rust-weekly.yml` | Runtime gain unmeasured |
| CodeQL monthly | Implemented, PR #288 | Full job without path config | Schedule not yet observed |
| Runner diagnostics | Implemented, PR #288 | hardware + CLI + extractor steps | - |
| CodeQL benchmark | Partial | Real "before" profile; source deltas | "After" runtime pending |
| Copilot review | Triaged | 6 threads: 5 fixed, 1 rejected with source evidence | No open Copilot thread |
| Validation | Partial | Local Rust/uv/YAML checks; #286 and #287 fully green; #288 CodeQL green, ScreenShare rerun pending | Final ScreenShare result |

Agent wall-clock: approximately 50 minutes, from ~13:41 UTC (after the 13:40 UTC merge of #285) to the 14:30 UTC snapshot. This is derived from commit timestamps, not a stopwatch: diagnosis and repository research ~15 min, implementation ~15 min, local tests ~12 min, active CI checks ~4 min, PR and report preparation ~5 min.

## Merge and verification pass (2026-12-15 16:45 UTC)

All three PRs were merged with the owner's explicit admin-bypass consent, in order:

| PR | Merge commit | Verification on main |
| --- | --- | --- |
| #286 | `e9425b8e` | CodeQL push run 49586312250: success |
| #287 | `1d95aa2f` | CodeQL push run 49587605970: success |
| #288 | `b855a966` | CodeQL push run 49589492379: in progress at snapshot |

Merge blocker: ruleset `protect` has the **Restrict updates** rule, so `mergeStateStatus` is `BLOCKED` and GitHub reports `viewerCanMergeAsAdmin=true`. Required checks, review threads and conflicts were already clean; the owner separately consented to the admin bypass. No other control was bypassed.

Dependabot alert #309: **fixed** at 16:13:30 UTC (`state=fixed`). No other open ZIP alert.

Dependabot verification after #287: every configured ecosystem ran on `main`. `cargo`, `uv`, `gradle`, `github_actions` and `docker_compose` succeeded. `docker` failed only because `screenshare/packaging/Dockerfile.arch` builds from the unpublished `orbitchat-slint-arch-audit-20261009` image. Follow-up PR #289 removes that directory.

Rust benchmark on the same commit `b855a966`:

| Scan | Run | Status at snapshot |
| --- | --- | --- |
| Rust Weekly | 49589550546 | in progress |
| Rust Full | 49589554948 | pending (serialized by the `codeql-rust` concurrency group) |

The Weekly run (`49589550546`) timed out after 149.6 minutes with 3/38 queries complete; the Full run (`49589554948`) is still in progress on the same commit. The comparison table records the confirmed Weekly metrics; no speedup is claimed and the Full scan is not reported as complete.

SARIF categories: `/language:rust/weekly` and `/language:rust/full`. Before the change there were zero open Rust code-scanning alerts (the four open alerts are Python rules), so the category split orphaned no Rust alert. Duplicate analysis origins will be checked after both scans upload.

Remaining blockers: benchmark completion, Dependabot Docker re-check after #289, and the owner's merge of #289.

## CodeQL engine profiling (local, 2026-12-15 20:47 UTC)

Local run: 16 threads / 32,768 MB, 187 Rust files, CodeQL 2.27.7, `codeql/rust-queries` 0.1.48, Windows on Ryzen 7 5800X3D (8C/16T, 64 GB). Result: **PASS**, 38/38 queries, SARIF exported, wall **115.6 min** (6,936 s).

Most expensive shared predicates (maximum iteration time observed, with the number of queries sharing the computation):

| Predicate | Time | Shared by |
| --- | ---: | ---: |
| `TypeInference::...::AssocFunctionCall.hasIncompatibleTarget/5` | 312.5 s | 26 queries |
| `TypeInference::...::NoCompatibleTarget::idOfImplOrTraitItemNode/1` (join rhs) | 209.6 s | 26 queries |
| `TypeInference::...::satisfiesConcreteTypesToIndex/4` | 177.8 s | 26 queries |
| `TypeInference::...::assocFunctionInfoNonBlanketLikeCheck/11` (shared) | 159.5 s | 26 queries |
| `PathResolution::ImplOrTraitItemNode::getTraitTy/0` (join rhs) | 148.2 s | 26 queries |
| `TypeInference::...::getNthTypeAt/5` | 139.8 s | 26 queries |

Most expensive queries by the sum of their top predicates (overlapping, so not additive): `WeakSensitiveDataHashing` 2,446 s, `HardcodedCryptographicValue` 2,264 s, `DisabledCertificateCheck` 2,248 s, `UseOfHttp` 2,174 s, `AccessInvalidPointer` 2,171 s, `UncontrolledAllocationSize` 2,171 s, `UnsafeDeserialization` 2,171 s, `CleartextTransmission` 2,157 s, `CommandInjection` 2,146 s, `CleartextLogging` 2,132 s.

Interpretation: Rust associated-function resolution in type inference is shared by 26 queries and is the biggest common computation. Each dataflow query also has its own `Stage1::fwdFlow` at roughly 270-340 s. The cost is query evaluation over shared type inference and dataflow, not extraction or file count. 16 threads completed the suite where the 4-thread GitHub job timed out at 150 min, but the CPU differs, so this is not a clean thread-scaling measurement - that is what the server matrix measures.

Resources: free space on `E:` fell from 66.2 GB to 2.8 GB (about 63 GB of query disk cache). CPU averaged 34.6% of the whole machine (max 100%). The Windows RSS sampler only saw the launcher process (10 MB), so memory use is not reported for this run.

Server (`technolutions`, 40 threads / 62 GiB): the Weekly database was created with 922.82 MiB relations + 56.03 MiB string pool and 25 min 44 s extraction.

## Cross-environment comparison (same commit `b855a966`, same 38 queries)

| Environment | Threads / RAM budget | Result | Wall time | Peak system RAM | Disk cache |
| --- | --- | --- | ---: | ---: | ---: |
| GitHub-hosted ubuntu (4 vCPU, 16 GB) | 4 / 14,568 MB | **TIMEOUT** | 150 min weekly, 180 min full | 16 GB | runner disk |
| Local Ryzen 7 5800X3D (8C/16T, 64 GB) | 16 / 32,768 MB | PASS | **115.6 min** | not sampled on Windows | ~63 GB |
| technolutions Xeon E5-2698 v4 (20C/40T, 62 GB) | 16 / 32,768 MB | PASS | ~222 min | 38.6 GB | ~81 GB |
| technolutions | 32 / 48,000 MB (cgroup 50 GB) | PASS | 200.3 min | 45.0 GB | ~80 GB |

Doubling server threads from 16 to 32 (and raising RAM from 32 to 48 GB) reduced wall time by only ~10% (222 -> 200 min). Both server configurations are still far above the 150-minute weekly timeout, and the 4-thread GitHub runs do not complete at all. The bottleneck is shared/serial query evaluation - Rust type inference (`PathResolution::ImplOrTraitItemNode::getTraitTy`, `AssocFunctionResolution` predicates shared by 26 queries) and each query's dataflow `Stage1::fwdFlow` - not CPU count or RAM. The 8-thread, 24-thread and 4-thread server configurations were not run because they cannot beat the 16-thread result: scaling upward is already only ~10%, and the 4-thread GitHub runs time out.

The fastest measured environment is the local 5800X3D at 115.6 min, not the server. Moving the analysis to `technolutions` does not solve the timeout; it only removes the load from the local machine.
