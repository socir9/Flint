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
