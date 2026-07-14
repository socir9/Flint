# Integration coordination

Bootstrap: integration branch initialized 2026-07-13. Backend and client branches/worktrees are created after the bootstrap commit. Integrator alone merges reviewed agent milestones into `integration`; no direct `main` merge.

## 2026-07-13 — Backend M0–M1 synchronization checkpoint

- Integrated backend commits through `f3fd8f1961d4c0fcff40ced219cc4f036bdb3aa3` (M0 foundation and M1 authentication/users) in merge commit `1867503`.
- No client milestone was merged. `agent/client` has only its architecture/contract-request commit; its M0 report remains **In progress** with no executed-test ledger.
- No merge conflicts occurred. The backend touched only its owned `server/**`, contracts, and backend coordination documentation. The client commit touched only client-owned documentation and the designated contract-request file.

### Integration configuration

- Commit `ffb2247` corrects `minio-init`: it now runs the intended shell script under `/bin/sh -ec` and creates the `orbitchat` bucket during a clean Compose start. It has no host mounts, Docker socket access, devices, privilege escalation, or added network permissions.
- M1 requires no new migration beyond `20260713_0001_initial_backend_schema.py`; `alembic upgrade head` and `alembic check` succeeded against fresh PostgreSQL 17.

### Executed verification

- Started an isolated Compose project named `orbitchat-sync-m1` with PostgreSQL, Redis, MinIO, MinIO initialization, and LiveKit. All long-running services were healthy; `minio-init` exited `0` and created the bucket.
- Built the backend test image from the exact committed tree `f3fd8f1` (not the backend worktree, which has uncommitted M2 work).
- Executed inside that isolated network: `alembic upgrade head`; then `ruff format --check . && ruff check . && pyright && pytest -q --cov=orbitchat --cov-branch --cov-report=term-missing`.
- Result: formatting clean, Ruff 0 errors, Pyright 0 errors/warnings, pytest **59 passed / 0 failed**, coverage **94%** (1,333 statements; 55 missed; 114 branches; 22 partial). Contract and realtime-schema validation are included in the 59 tests.
- Executed `pip-audit`: no known vulnerabilities; only the local non-PyPI package was skipped.

### Review outcome and follow-up

- Reviewed both committed ranges for destructive Git commands, force pushes, hooks, secrets/credential access, untrusted package sources, lifecycle scripts, global installs, host mounts, Docker socket mounts, privileged containers, and media-device mounts. No prohibited addition was found.
- The repository has no configured Git remote, no local `main` branch, and no GitHub PR/CI state available to inspect; no branch modified `main`.
- Uncommitted work remains in both agent worktrees and was deliberately excluded from this checkpoint. Neither worktree was switched or modified.
- Remaining contract requests: CR-002 through CR-009. M1 covers the authentication/session portion of CR-001 and portions of profile lookup/search; client real-adapter work remains pending.

### Synchronization commands

Run only after committing or stashing each agent's own work:

```powershell
git -C I:\OrbitChat-backend merge integration
git -C I:\OrbitChat-client merge integration
```

## 2026-07-13 — Backend M2 synchronization checkpoint

- Integrated backend M2 through `d4efb990f7c755574996755e6b9e87d26d2fa94b` in merge commit `d56fac2`.
- M2 adds relationships, direct-conversation creation, communities, roles, channels, invites, the centralized permission evaluator, transactional outbox records, the generated OpenAPI 0.3 contract, and the expanded realtime event registry. No migration was added; the reviewed initial migration remains current.
- No merge conflicts occurred. Review of the committed M2 range found no destructive Git commands, credential access, hooks, global installs, unexpected package sources, host/device mounts, Docker socket mounts, or privileged containers.
- Rebuilt and tested the exact M2 commit in isolated Compose project `orbitchat-sync-m2` (PostgreSQL, Redis, MinIO with successful initialization, and LiveKit). `alembic upgrade head`, `ruff format --check .`, `ruff check .`, `pyright`, and `pytest -q --cov=orbitchat --cov-branch --cov-report=term-missing` passed: **75 passed / 0 failed**, **92%** coverage (2,472 statements; 131 missed; 340 branches; 75 partial). `pip-audit` reported no known vulnerabilities, excluding only the local non-PyPI package.
- Client M0 was not merged. Its declared Electron E2E requires a container with `--cap-add=SYS_ADMIN`; this additional capability has not been approved for this integration checkpoint. The client agent must commit or stash its current work, merge this updated `integration`, and provide an E2E path that avoids the extra capability or receives explicit security approval.

Current synchronization commands after each agent saves its own work:

```powershell
git -C I:\OrbitChat-backend merge integration
git -C I:\OrbitChat-client merge integration
```

## 2026-07-13 — Backend M3 and client M0 candidate checkpoint (blocked)

- Integrated backend commits `2a54217c5f4079d55cbb352934565018397bef2d` and
  `6a499937a66d6cf41e225b7389f3b0fa6d3952a4` in merge commit `3432245`.
- Integrated client commits `4546541506155cd1650841914e37ac7836c1c87d`,
  `019b426264fb16fae324aadbad4d54e4a5ebbd40`, and
  `f10b69fa8171b5049991e2b3603a073662a3b92e` in merge commit `9bce7be`.
- No merge conflicts occurred. The client worktree had uncommitted post-M0 work and was neither
  switched nor modified; validation used a tar-streamed image built from committed `agent/client`.
- This is not yet a stable synchronization point because an intermittent backend database-connection
  lifecycle defect made two targeted pytest invocations exit `1`. Do not call this checkpoint green
  or push it as a successful checkpoint until the backend agent fixes the leak and the acceptance
  selection plus full suite pass without an unchecked-connection warning.

### Contracts, migrations, and dependency state

- OpenAPI is version `0.4.0` and adds channel/direct message list/create, message get/edit/delete,
  reactions, and channel/direct read-state operations. Create documents `201` and exact-idempotency
  replay `200`, required `Idempotency-Key`, cursor pagination, tombstones, and the common error
  envelope.
- Realtime envelope version remains `1`; sequence `0` is reserved for ephemeral/control frames and
  positive sequences are durable per-user cursors. Canonical `client-command.schema.json` and
  `error.schema.json` were added. Durable message/reaction/read-state events and connection,
  presence, and typing control events are now implemented.
- Client M0 consumes no HTTP or WebSocket endpoint and contains no OpenAPI generator, so client type
  generation is not applicable to this milestone. CR-001 through CR-009 remain recorded requests;
  backend M1-M3 cover parts of CR-001-CR-004 and CR-007-CR-009, but naming/shape differences must be
  reconciled before the real client adapter relies on them. CR-005 uploads and CR-006 media remain
  unimplemented milestones.
- No migration was added. Fresh PostgreSQL passed `alembic upgrade head`, `alembic check`, downgrade
  to base, re-upgrade, and a second check with migration `20260713_0001`.
- `server/uv.lock` and root Compose files did not change. Client M0 adds its exact
  `client/package-lock.json`.

### Executed validation

- Isolated Compose project: `orbitchat-sync-m3-20260713`. PostgreSQL, Redis, MinIO, and LiveKit were
  healthy; `minio-init` exited `0` and created `orbitchat`. Logs were inspected. Teardown removed all
  project containers, orphans, networks, and temporary volumes.
- Backend image `orbitchat-backend-test:sync-m3` was built from the clean backend head. The complete
  command `ruff format --check . && ruff check . && pyright && pytest -q -W error
  --cov=orbitchat --cov-branch --cov-report=term-missing --cov-fail-under=90` passed twice: formatting
  clean, Ruff 0 errors, Pyright 0 errors/warnings, pytest **91 passed / 0 failed**, coverage **92.60%**
  (3,398 statements, 167 missed; 550 branches, 109 partial).
- A targeted contract/message/realtime run first reported **14 passed / 0 assertion failures / 1
  teardown error** and exited `1`: SQLAlchemy warned that garbage collection was terminating a
  non-checked-in asyncpg connection. The surrounding two realtime tests then passed **2/2**.
- The milestone acceptance selection covering friend request/accept and DM authorization, server
  channel/invite/join, direct messaging authorization, and WebSocket message replay/reconnect passed
  all four assertions, but its first run still exited `1` at pytest unconfigure with the same leaked
  connection. A `PYTHONTRACEMALLOC=20` rerun passed **4/4** and exited `0`, confirming intermittent
  lifecycle behavior rather than resolving it.
- Client image `orbitchat-client-e2e:sync-m0` was built from committed client M0. With all Linux
  capabilities dropped and `no-new-privileges`: format, ESLint, TypeScript, and Vitest coverage
  passed **33/33** with **100% measured** statements/branches/functions/lines; renderer Playwright
  passed **2/2**; hidden Electron under Xvfb passed **1/1** without `SYS_ADMIN` or host display/media
  mounts.
- `pip-audit`, production-only `npm audit --audit-level=high`, and full-tree npm audit each reported
  **0 known vulnerabilities**. The local non-PyPI backend package was the only pip-audit skip.
- Test image artifacts retained in the local Docker cache: backend
  `sha256:df3d2934ff4e895b5034c3e753b9dc0583669e787fe33ce3de1c2379b5b8bd03`; client
  `sha256:94c8f5ed7aae337fe83c2f0b2b154d2bb35393b0ac9bfefbdee37a1e6bda90cf`. No failure screenshot,
  trace, or video was produced by these runs.

### CI, PRs, and next synchronization

- The repository still has no configured Git remote, and `gh` is not installed. Although a GitHub
  connector is available, there is no owner/repository identity to query; backend/client draft PRs,
  remote branches, and CI checks could not be inspected or updated. Nothing was pushed.
- Required local client checks are green. Backend full-suite checks are green, but the intermittent
  teardown error makes the integration acceptance check red and blocks checkpoint acceptance.
- After the backend agent fixes and commits the connection lifecycle defect, rerun both the complete
  backend gate and the four-flow acceptance selection with `-W error`. Only after both exit `0`
  consistently should agents synchronize. Each agent must first commit or stash its own work, then:

```powershell
git -C I:\OrbitChat-backend merge integration
git -C I:\OrbitChat-client merge integration
```

## 2026-07-13 — Backend M4–M6 checkpoint accepted; client M1–M5 synchronization blocked

Backend M4–M6 and its coverage follow-ups were merged into `integration` by merge commit
`c917eefb0314a18f12cf94fda22961355f7fdfba`. The integrated backend range is
`429c1858d709802464034d38b9468bea3a56d4f4` through
`851630c3bac005d5ca4184f7917d59ea50ee7003`; it includes uploads/voice messages, scoped LiveKit
authorization, security/retention/CI hardening, client-contract reconciliation, and the final
coverage suite. No merge conflict occurred. Compose synchronization is commit
`244d2d44239c8d170cce4ef16b7b6147b2ce4808`.

Client commits `a7bdf03974486aaa8c421efdf6c0cc425130f125` through
`b9813dca697ec4b3893ec4661e945396dff936d6` were reviewed and validated but were **not merged**.
Their deterministic mock milestone is green, but the real contract boundary is not. This is not a
jointly stable synchronization point and must not be presented as one.

### Contracts, migrations, and conflict review

- OpenAPI is now `0.7.0`. It adds the complete upload lifecycle, ordered message attachments and
  verified voice metadata, scoped media-token issuance, the LiveKit webhook, `413` request limits,
  and invitation `429`/`503` behavior. The version-1 realtime envelope and its 30 event names are
  unchanged from M3.
- Migrations `20260713_0002_upload_inspection_metadata.py` and
  `20260713_0003_livekit_media_authorization.py` were added after the existing initial migration.
  Empty upgrade, schema check, downgrade to base, re-upgrade, and a second schema check all exited
  0.
- Semantic merge conflicts: none. Review preserved server authorization, upload quarantine and
  scanning controls, minimum LiveKit grants, WebSocket sequence handling, Electron isolation, and
  deterministic fake-media boundaries.
- Remaining blocking drift: `client/src/renderer/services/realtime/RealtimeClient.ts` sends an
  in-band `{type:"auth",token,cursor}` frame, `{type:"ping"}`, `{type:"resume"}`, generic typing
  frames, and `{type:"ack"}`. The accepted backend requires an HTTP `Authorization: Bearer` header,
  `?after=N`, and schema-validated `{op:"ack"|"heartbeat"|"presence.update"|"typing.start"|
  "typing.stop"}` commands. The browser WebSocket constructor used by that client cannot attach
  the required bearer header. The client implementation is currently test-only and not wired into
  default services, but it cannot be promoted to a real adapter until the transport/authentication
  choice is reconciled and contract-tested.
- The client `generated/contract.ts` remains a hand-written permissive subset rather than generated
  OpenAPI 0.7/realtime types. Authentication identity/email fields, outgoing-request cancellation,
  upload target/checksum mapping, media request/response mapping, event payload shapes, close-code
  handling, and resync behavior therefore still need an explicit real-adapter compatibility gate.
  Backend CR-005 and CR-006 capability now exists; the stale client-side “open” wording is not a
  backend implementation gap.

### Docker synchronization and executed validation

- Isolated project: `orbitchat-sync-m6-20260713`, using an internal network and disposable
  PostgreSQL/MinIO volumes. PostgreSQL 17.10, Redis 8.8.0, MinIO, and LiveKit 1.13.3 became
  healthy; MinIO initialization and the migration job exited 0, and API readiness returned 200.
  No host display/audio/media/device or Docker-socket mount was used.
- Shared Compose now pins the tested LiveKit digest, uses a matching long development/test secret,
  waits for real health/completion conditions, provides explicit migration and API configuration,
  and gives the isolated test fixture its required `minio` service alias. Development and test
  Compose both passed `docker compose config --quiet`.
- Initial full-suite command: `ruff format --check --no-cache . && ruff check --no-cache . &&
  pyright && pytest -q -W error -p no:cacheprovider --cov=orbitchat --cov-branch
  --cov-report=term-missing:skip-covered --cov-report=json:/artifacts/full-suite-coverage.json
  --cov-fail-under=90`. It exited 1 with **178 passed / 10 failed** and 95.76% combined coverage
  because the separately running API consumed outbox rows and the test fixture's hard-coded
  `minio:9000` alias was absent. Those were integration-orchestration defects, not ignored product
  failures. Artifacts were retained under `artifacts/backend-sync/first-run-failed-*`.
- After recreating the project from empty volumes, verifying the MinIO alias, health-smoking and
  then stopping the isolated API, the exact complete gate passed: format clean; Ruff 0; Pyright 0
  errors/0 warnings/0 information; pytest **188 passed / 0 failed / 0 skipped** in 86.31 seconds;
  **100.00% statements and branches** (4,730 statements, 884 branches).
- Contract selection `pytest -q -W error -p no:cacheprovider tests/contract` passed **5/5**.
  Milestone acceptance selection passed **6/6**, covering friend request/accept and DM creation,
  server/channel/invite/join, message realtime replay/ack/reconnect behavior, authenticated upload
  and cleanup, synthetic voice-message validation, and authorized voice-channel token issuance.
  Test data was created deterministically through the API fixtures; no reusable development
  database or static production-like seed was used.
- Locked backend `pip-audit --strict --disable-pip` and client `npm audit --audit-level=high` each
  passed with 0 known vulnerabilities. One preliminary backend audit invocation exited 1 because
  the internal test network intentionally has no external DNS; it produced no vulnerability
  result and was rerun successfully in a separate short-lived audit container.
- The client candidate image `orbitchat-client-e2e:sync-m5` passed Prettier, ESLint, TypeScript,
  Vitest **82/82**, renderer Playwright **5/5**, and hidden Electron/Xvfb **1/1** with all Linux
  capabilities dropped and `no-new-privileges`. Coverage was 96.26% statements, 88.99% branches,
  96.67% functions, and 98.37% lines. Only deterministic media/color bars were used; both saved
  color-bar frames were inspected.
- Final logs were inspected. Teardown removed all project containers, its network, and both
  temporary volumes; zero matching resources remain.

### Artifacts, CI, and next synchronization

- Backend JUnit/coverage: `artifacts/backend-sync/full-suite-junit.xml`,
  `full-suite-coverage.json`, `contract-junit.xml`, and `acceptance-junit.xml`; the failed first run
  is preserved beside them.
- Client Electron report and deterministic media frames:
  `artifacts/client-sync/electron-e2e/`.
- The repository still has no Git remote, remote branches, owner/repository identity, or installed
  `gh` CLI. The GitHub connector therefore had no repository to query. Backend/client draft PRs and
  remote required checks could not be inspected or updated, and nothing was pushed.
- Before either agent synchronizes, it must keep its worktree clean or commit/stash its own work.
  Backend can consume the accepted Compose/documentation checkpoint. Client should consume it and
  reconcile the real contract boundary before requesting another merge:

```powershell
git -C I:\OrbitChat-backend merge integration
git -C I:\OrbitChat-client merge integration
```

Do not merge the current client M1–M5 range into `integration` until a real adapter generated from
OpenAPI 0.7/realtime v1 passes cross-project contract tests, including the WebSocket authentication
and command protocol above. Nothing was merged or pushed to `main`.

## 2026-07-13 — Final release-candidate review blocked

The final review retained implementation baseline
`0b1dbcd4c62cc28be88f18e0065d26097fcab871`. No implementation branch was merged: backend already
matched the accepted baseline, while client M1–M5 remained contract-incompatible and mock-first.
Both agent worktrees were clean and had merged the latest `integration` without rewriting history.

Additional release inspection confirmed that the default client services remain deterministic, the
generated contract is hand-written, the integration workflow/clean Compose lack full-system seed
and Electron gates, and no remote/PR/CI identity exists. Docker Scout then failed both reviewed
images: backend text output had 1 critical/2 high package findings and client text output had 1
critical/49 high package findings (the SARIF export reported 44 unique client vulnerabilities).
The shared critical was `CVE-2026-12087`; Scout reported no fixed version. The candidate
Windows installer was also confirmed unsigned. No release package belongs to integrated client
code.

Required release documentation was added in `docs/RELEASE_REPORT.md`,
`docs/KNOWN_LIMITATIONS.md`, `docs/MANUAL_MEDIA_TESTS.md`, `docs/SECURITY_REVIEW.md`, and
`docs/PERFORMANCE_REPORT.md`. The release recommendation is **blocked**. No push, PR, publication,
or `main` merge occurred.

## Final client/server synchronization checkpoint (2026-07-13)

Client M1-M5 was merged into `integration` by `ed88f32284de0fa1c01e92700aff80f061cb4d50`
without textual conflicts. The real-service, generated-contract, realtime-v1, upload, packaging,
deployment, and regression-test checkpoint is `169786b`. Canonical OpenAPI remains 0.7.0,
realtime remains v1, and migrations remain 0001-0003.

Final local gates: backend 189/189 with 100% statements/branches; client Vitest 88/88 with 94.24%
statements and 85.08% branches; renderer 5/5; hidden Electron 1/1; hardened container Electron 1/1;
real production renderer/API/WebSocket/upload/logout 1/1 after API restart. Exact commands,
artifacts, package hashes, preliminary failures, security blockers, and platform limits are in
`docs/RELEASE_REPORT.md`.

Agent synchronization commands (merge; never force-rebase a shared branch):

```text
git -C "I:\OrbitChat-backend" merge integration
git -C "I:\OrbitChat-client" merge integration
```

Do not run either command in a worktree with uncommitted changes. No external worktree was
automatically switched or modified, and no remote push or `main` merge occurred.

## 2026-07-14 — post-audit remediation checkpoint

A read-only audit dated 2026-07-13 (reference points: `main` at `9de3f6a`, `integration` at
`6d3c364`) identified four immediate remediation items. This checkpoint addresses them on a task
branch targeting `integration`; `main` was not modified.

- **Divergence:** `main` and `integration` had diverged from merge-base `eb91018`; the only
  main-side commits missing from `integration` were merge `9de3f6a` and `8addfa9` (fix(ci): expose
  MinIO test network alias in `.github/workflows/backend.yml`). `origin/main` was merged into the
  task branch without conflicts, so the backend CI MinIO container keeps the stable `minio`
  network alias required by the test fixture, alongside the existing `postgres`, `redis`, and
  `livekit` aliases. No duplicate or conflicting alias exists; after this branch merges,
  `integration` contains both histories and `main` is unchanged.
- **Floating action tags:** every `@v4` reference in `.github/workflows/client.yml` and
  `.github/workflows/integration.yml` is now pinned to a full commit SHA with a version comment
  (`actions/checkout@34e11487…` v4.3.1, `actions/setup-node@49933ea5…` v4.4.0,
  `actions/upload-artifact@ea165f8d…` v4.6.2), each resolved and verified against the official
  `actions/*` repositories. `backend.yml` was already SHA-pinned. No floating `@vN`/`@main`
  reference remains in any workflow.
- **Demo credentials:** the production login screen no longer pre-fills `ada`/`orbit-demo` or
  advertises them; tests supply the deterministic mock credentials explicitly.
- **Stale documentation:** superseding notes were added to `docs/coordination/client.md`,
  `docs/coordination/backend.md`, and `docs/coordination/client-contract-requests.md` covering the
  mock-default, WebSocket-incompatibility, open-contract-request, and LiveKit v1.9.10 statements.

Executed validation for this checkpoint (all exited 0): client `npm run format:check`,
`npm run lint`, `npm run typecheck`, `npm run test:unit` (50/50), `npm run test:component` (8/8),
`npm run test:a11y` (4/4), `npm run test:security` (26/26), `npm run test:e2e:renderer` (5/5), and
YAML parsing of all three workflows. No push to `integration` or `main`, no merge, no force push,
and no release/publication occurred.
