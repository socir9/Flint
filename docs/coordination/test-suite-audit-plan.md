# Native test suite audit plan

Starting source: `origin/integration` at `1c256583f3c42f19f41f18e06b89e10ae3aae307`.
Original checkout: `fix/stabilization-99-103` at `95a7abc2184f12f6413f8bedc932282295208bba`,
7 unique commits / 108 integration-only commits, with user modifications preserved.
Work branch: `chore/native-test-suite-audit`, isolated in `.worktrees/test-suite-audit`.

The supplied task is the implementation specification. Scope includes shared,
backend and client testing infrastructure; production behavior, release policy,
branch protection, active fixtures and historical evidence are preserved.

1. Inventory tracked tests, workflow/script/Compose edges, assertion quality,
   ignored/platform gates and deferred Rust parity. Preserve per-case identifiers
   and distinguish source definitions from parametrized collected cases.
2. Measure existing feasible runners with process exits and monotonic durations.
   Use a new owned Docker fixture and build directory, never another task's target.
   Label unavailable counters/platforms and cold versus warm/cache conditions.
3. Fix stale local runners; require fail-fast subprocess propagation. Add failing
   runner regressions before implementation. Consolidate safe native tooling
   tests without automatically invoking credential-dependent release acceptance.
4. Remove only remaining confirmed inactive Electron infrastructure. Current
   integration already retired the application/test dependency tree; retain
   migration manifests, original images and evidence. Record coverage mapping.
5. Remove redundant contract invocations and repeated provisioning where proven;
   retain independent platform, installed-package and release acceptance. Optimize
   fixture/build caching only where isolation and test behavior can be maintained.
6. Repeat comparable benchmarks; execute affected native/backend/tooling tests,
   contracts, migrations, format/type/lint and Compose/workflow checks as feasible.
7. Produce inventory, execution graph, before/after data, top-20 slowest measured
   tests, exact deletion/change lists and structured Test Evidence. Obtain a fresh
   branch review, fix material findings, and commit with a Test-Evidence trailer.

## Known starting findings

- `scripts/test-all.*` still invoke the deleted `renderer-test` Compose service.
- Backend workflow executes contract tests before the full pytest run includes
  them again. OpenAPI export/diff remains independent validation.
- Native verifier launches selected Python tests individually and omits several
  portable updater/installer/publication regressions. Credential tests must stay
  explicit; one existing installer test invokes a stored signing certificate.
- Arch and Integration both run native real-service acceptance. Independent
  workflow/release gates are not automatically dispensable.
- Rust quantitative coverage is explicitly NOT MEASURED (#125); source counts
  and headless assertions cannot establish the historical 85% branch target.
