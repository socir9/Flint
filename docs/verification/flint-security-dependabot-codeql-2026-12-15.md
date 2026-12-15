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

Analyzed Rust files: 207 before (205 in `screenshare` plus 2 generated fixture files); 183 in the weekly scan and 207 in the full scan after this change. Weekly exclusions: 22 files / 87 KB plus the `artifacts` tree, each justified in the inventory. Critical code retained: all production crates, updater tests, backend-live, archive/download/install/store/manifest tests, and every example with real network, media, file or system behaviour.

Schedule: fast languages on PR and `main` push; Rust weekly Monday 03:17 UTC; Rust full monthly on day 1 at 04:43 UTC. Categories `/language:rust/weekly` and `/language:rust/full` keep alert origins separate so the weekly scan cannot close full-scan alerts.

Benchmark:

| Metric | Before | After | Difference |
| --- | ---: | ---: | ---: |
| Rust files | 207 | 183 weekly / 207 full | -24 (-11.6%) weekly |
| Rust source | 2,515.1 KB | 2,427.0 KB weekly | -88.1 KB (-3.5%) |
| Rust lines | 65,449 | 63,186 weekly | -2,263 (-3.5%) |
| CodeQL database | ~1,065 MiB | pending | not measured |
| Extraction | 17.3 min | pending | not measured |
| Analysis | >80 min, cancelled | pending | not measured |
| Peak RAM | unknown | pending | not measured |
| Queries | 38 | 38 | 0 |
| Alerts | unknown (no SARIF) | pending | not measured |
| **Real speedup** | - | - | **not measured** |

Coverage impact: the full monthly scan keeps every Rust file, so nothing loses analysis permanently. Remaining options: larger runner (rejected, unavailable for a personal account), disabling specific slow queries (needs per-query data and user consent), and keeping the CodeQL CLI fresh (Dependabot).

## GitHub

| Check | PR #286 | PR #287 | PR #288 |
| --- | --- | --- | --- |
| CodeQL fast languages | success | success | java-kotlin in progress; others success |
| Weekly/full Rust | skipped on PR (expected) | skipped on PR (expected) | skipped on PR (expected) |
| Android | success | success | in progress |
| ScreenShare Linux | success | failure: one unrelated test (`private_download_restart_uses_range_and_rejects_corruption`); rerun pending | in progress |
| ScreenShare Windows | in progress | in progress | in progress |
| CodeQL check | success | success | neutral (java-kotlin pending) |

Completed: ZIP fix and tests, updater audit, Dependabot configuration, Rust inventory and tiering, diagnostics, reports.
Pending: Dependabot job observation after merge, alert #309 closure, Rust runtime benchmark, weekly schedule observation, two in-progress CI jobs.
Blockers: none technical; the runtime benchmark needs a post-merge full scan, and the Dependabot verification needs the config on `main`.

## Execution summary

| Task | Status | Evidence | Remaining risk |
| --- | --- | --- | --- |
| ZIP fix | Done, PR #286 | `zip 9.9.0`; tests; OSV audit | Alert closure pending merge |
| Updater audit | Done | Code review of `update-core`/`update-helper`/`release-tool`; dual-header tests | No gap found; review is not a formal proof |
| Dependabot fix | Configured, PR #287 | `dependabot.yml`; lockfile checks | Job behavior pending merge |
| Required files | Done | Six tracked lockfiles; no new lockfile needed | - |
| Ecosystem configuration | Done | cargo, uv, gradle, actions, docker, docker-compose | Dockerfile.arch indexing unverified |
| Rust classification | Done | 205 files; 22 exclusions | Heuristic + manual review |
| CodeQL weekly | Implemented, PR #288 | `rust-weekly.yml` | Runtime gain unmeasured |
| CodeQL monthly | Implemented, PR #288 | Full job without path config | Schedule not yet observed |
| Runner diagnostics | Implemented, PR #288 | hardware + CLI + extractor steps | - |
| CodeQL benchmark | Partial | Real "before" profile; source deltas | "After" runtime pending |
| Validation | Partial | Local Rust/uv/YAML checks; CI in progress | Windows CI and PR #287 rerun pending |

Agent wall-clock: approximately 50 minutes, from ~13:41 UTC (after the 13:40 UTC merge of #285) to the 14:30 UTC snapshot. This is derived from commit timestamps, not a stopwatch: diagnosis and repository research ~15 min, implementation ~15 min, local tests ~12 min, active CI checks ~4 min, PR and report preparation ~5 min.
