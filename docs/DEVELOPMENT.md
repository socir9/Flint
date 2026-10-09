# Development and test commands

Rust/Slint is the canonical client. Set `DISABLE_TELEMETRY=1`. Automated tests
use headless rendering, synthetic media and owned services; no host peripherals.

## Backend and native quality

From the repository root run `pwsh -NoProfile -File scripts/test-all.ps1` on
Windows or `sh scripts/test-all.sh` on Linux. Each invocation selects a fresh
Compose project, propagates failures, runs full backend pytest with the 90%
branch-aware coverage gate, then `native-quality` from `compose.e2e.yaml`.
Backend services are stopped afterward. Volumes and historical evidence remain.

Cargo registry/target caches have dedicated names. Targets are partitioned by
compile-input content, compiler/native SDK identity and build profile; dirty or
different worktrees cannot reuse another source's binaries based on timestamps.
The native cache wrapper serializes complete verification and binary probes,
so another invocation cannot replace its candidate. Databases, node installs and
evidence volumes remain per invocation. Cargo validates inputs on every run.

These entry points run source quality, not installed-package acceptance. If
Docker address pools are exhausted, do not prune unrelated networks. Use an
explicitly checked unused private subnet for the specific owned fixture.

For a focused backend run:

```sh
docker compose -p orbitchat-owned-backend-check -f compose.test.yaml --profile test run --build --rm backend-test \
  pytest -q -W error --durations=20 --cov=orbitchat --cov-branch --cov-fail-under=90
```

Select a fresh project name. Do not run an API publisher against pytest's database:
outbox/maintenance tests deliberately inspect unpublished events. Per-test table
truncation and Redis cleanup remain required; shared-state xdist is not approved.

## Native platforms

See [platform testing](../client/PLATFORM_TESTING.md) for Windows source/UI,
portable package and real API/WebSocket/media verification, and Arch native
installation, rendering, dependency and removal acceptance.

`client/native/scripts/verify.py` is invoked through the Windows SDK wrapper or
the controlled Arch image. It runs Rust tests, strict Clippy, tooling regressions,
release compilation and actual headless Slint probes. Rust test compilation and
all-target Clippy cover the default configuration; a preceding duplicate Cargo
check is unnecessary. Optional feature-matrix lint remains a separate option.

`run-rust-tests.py` consumes Cargo's actual test artifacts without test-name
filters. Native UI binary fixtures use one worker; independent library and
integration suites use two. All targets run once and doctests remain required.
This preserves assertions while avoiding competing Slint/GStreamer UI fixtures.

Python tooling uses `python scripts/run-tooling-tests.py` from `client/native`.
Every `test_*.py` module is classified. The runner records durations and exit-derived
statuses, including import, subtest and fixture errors, and resets cwd/environment/
argv and script-origin modules between suites. Credential-dependent installer
signing stays explicitly invoked. Linux manifest refresh exercises actual flock/
CAS in the owned guest without nested Docker. No broad discovery acquires signing
credentials or performs platform installation.

## Contracts and evidence

```sh
npm ci --prefix client --ignore-scripts --no-audit --no-fund
npm run contracts:install --prefix client
node client/scripts/generate-contracts.mjs --check
node --test .github/scripts/test-evidence.test.mjs .github/scripts/verify-machine-evidence.test.mjs
```

Backend CI independently exports/compares OpenAPI, then runs all pytest tests,
including contracts, once with coverage. Static network tests run with the same
locked test image and no network. Windows/Arch and installed/source checks remain
distinct. Arch service acceptance and the independent Integration gate are retained.

Inventory, measured performance, failures and unexecuted checks are in
[the audit](verification/test-suite-audit.md). Counts are not Rust branch coverage,
hardware acceptance or authenticated hosted CI evidence.
