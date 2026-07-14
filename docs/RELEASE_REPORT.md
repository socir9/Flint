# OrbitChat 0.1.0-rc.0 release report

> This file preserves the original RC baseline evidence. The later private-repository release
> stabilization supersedes its container, signing, CI, licensing, and manual-gate status; see
> `SECURITY_REVIEW.md`, `LICENSING_ARCHITECTURE.md`, `KNOWN_LIMITATIONS.md`, and
> `MANUAL_RELEASE_CHECKLIST.md`. Historical hashes and “no remote” statements below describe the
> earlier checkpoint only.

Review date: 2026-07-13. Integrated source checkpoint: `169786b`. Contract: OpenAPI `0.7.0`,
realtime `v1`. Recommendation: **BLOCK — do not merge to `main` or distribute**.

## Git integration

Canonical branch/repository: `integration` at `I:\orbi chat`. It started at `c5c73f7`; client M1-M5
was merged without conflicts as `ed88f32`, and real-service/contract/packaging hardening was committed
as `169786b`. Backend merge is `c917eef`; client M0 merge is `9bce7be`.

Backend feature milestones: M0 `57fa3de`, M1 `6e999b2`, M2 `e0d086a`, M3 `2a54217`, M4
`429c185`, M5 `7ca815c`, M6 `c1356e3`, followed by complete-coverage/security fixes through
`851630c`. Client: M0 `019b426`; M1-M5 implementation `a7bdf03`, verification `a347c3a`,
performance `8d1b078`, handoff/reconciliation `4fdb3b1` and `b9813dc`. No conflict was resolved by
choosing one side; the merge had no textual conflicts. The external linked worktrees remain present
and untouched.

## Contract and runtime changes

The hand-written client subset was removed. Exact `openapi-typescript@7.13.0` plus a deterministic
realtime generator produces committed types and `contracts:check` detects drift. Two consecutive
generation runs and freshness check exited 0 with no source diff.

Browser realtime now authenticates with `orbitchat.v1` and `orbitchat.token.<JWT>` subprotocols,
uses `?after=<sequence>`, correlated `op` commands, validated events/errors, deduplication, replay,
token expiry, and reconnect. Backend negative tests cover missing/invalid auth, unsupported version,
malformed/non-object JSON, unknown commands, invalid request IDs, and unauthorized commands.
Production client composition defaults to real HTTP/WebSocket/LiveKit/upload services; production
mocks throw instead of silently falling back.

Migrations `0001 initial`, `0002 upload inspection`, and `0003 LiveKit authorization` applied from
empty PostgreSQL. `alembic upgrade head` was rerun twice successfully. API restart reached healthy
in 6.45 s and retained data before the post-restart E2E created new isolated accounts.
The final root `docker compose up --build --wait` also passed from fresh pinned service images on
loopback port 18001; `/health/ready` returned `ready`, then all disposable resources were removed.

## Exact test results

- Backend isolated Compose:
  `ruff format --check . && ruff check . && pyright && pytest -q -W error -p no:cacheprovider --cov=orbitchat --cov-branch --cov-report=term-missing:skip-covered --cov-fail-under=100`.
  Format 120 files, Ruff pass, Pyright 0 errors/warnings/information, pytest **189 passed, 0 failed,
  0 skipped in 89.86 s**, 4,756/4,756 statements and 890/890 branches (**100%**). PostgreSQL,
  Redis, MinIO/init, LiveKit, and migration services were fresh; disposable resources were removed.
  JUnit/coverage: `artifacts/backend-sync/final-junit.xml` and `final-coverage.json`.
- Client `npm run test:release`: contract freshness, Prettier, ESLint, TypeScript passed; Vitest
  **14 files, 88 passed, 0 failed in 11.25 s**; statements 94.24%, branches 85.08%, functions
  95.20%, lines 96.71%.
- Focused selections: backend contracts **5 passed in 3.51 s**; client accessibility **4 passed in
  3.78 s**; Electron security **26 passed in 1.88 s**.
- `npm run test:e2e:renderer`: **5 passed, 0 failed in 6.8 s**.
- Safe hidden host `npm run test:e2e:electron`: **1 passed, 0 failed in 33.7 s**.
- Fresh hardened Node 22.23.1 container Electron: **1 passed, 0 failed in 30.8 s**.
- Post-restart real renderer `npm run test:e2e:integration`: **1 passed, 0 failed in 7.3 s**.
  It used real register/login/refresh, friendship, direct conversation/message, WebSocket v1,
  direct-to-MinIO PNG upload/completion, attachment verification, and logout.

One preliminary backend run failed 1/189 because a new assertion expected an absent error request
ID while the schema requires a server-generated ID. The test semantics were corrected and the
complete suite rerun. The client gate first exposed 84.97% branch coverage; a production
mock-selector regression test restored the unchanged 85% threshold. Neither failure is hidden.

## Packaging

- Windows NSIS: `I:\orbi chat\dist\windows\OrbitChat-Setup-0.1.0-rc.0.exe`, 106,235,374 bytes,
  SHA-256 `738D3655FF13A8A98AB3A4AB40840980AAF1A1797D31CE9F246B1F3BE4CE6CA1`, Authenticode
  `NotSigned`. Silent install, hidden packaged startup (input-idle in 0.98 s), and silent uninstall
  passed on Windows 11 Pro. SmartScreen/visible shortcuts were not tested.
- Linux deb: `I:\orbi chat\dist\linux\orbitchat_0.1.0-rc.0_amd64.deb`, 105,165,372 bytes,
  SHA-256 `8F7EF2D9974C62A7FA539474FD5FB4891E8F46A872A98BE6A4052AE5DB50BD5B`.
  Ubuntu 24.04 container metadata, dependencies, desktop entry, icon, install, uninstall, and
  reinstall passed. The app stayed alive for the 20 s Xvfb smoke only with `--no-sandbox` because
  Docker Desktop denied Chromium nested namespaces; a normal sandboxed VM launch did not pass.
  Package `chrome-sandbox` is root-owned mode 4755.

No artifact, image, release, branch, PR, or commit was published or pushed.

## Security, media, accessibility, performance, and CI

The tested stack used API image `abf70ba3…`, PostgreSQL 17 Alpine, Redis 8 Alpine, MinIO
`RELEASE.2025-04-22T22-12-26Z`, and digest-pinned LiveKit 1.13.3. The final commit was then rebuilt
without cache as `orbitchat-api:0.1.0-rc.0` image `19bcc2e7…`, non-root `10001:10001`; its rescan
remained 1 critical/2 high. The final test image is `cdf8ec13…` on pinned Node 22.23.1. npm/pip
audits reported 0 known ecosystem findings and Gitleaks candidates were reviewed synthetic
examples. Docker Scout remains red; the client build image has 1 critical/17 high.
`CVE-2026-12087` is in essential Debian Perl with no fix reported. OrbitChat is now explicitly
proprietary, but MinIO/Redis third-party distribution obligations remain unresolved. See
`SECURITY_REVIEW.md` and `../THIRD_PARTY_NOTICES.md`.

Accessibility automation, keyboard, focus, reduced-motion, and security flows passed. No real
screen reader/high-contrast/manual 200% review ran. Only fake/synthetic media was used; no host
camera, microphone, screen, audio, or real two-party LiveKit track was accessed. Linux system audio
is unsupported; Windows system audio is unverified. Actual measurements and omissions are in
`PERFORMANCE_REPORT.md`.

There is no configured Git remote, PR, or remote CI evidence. Required hosted Windows/Linux,
signing, zero-critical/high image, third-party license approval, real-device, manual accessibility,
and reference performance gates remain incomplete. Final merge authorization is required after
resolution; no merge tool was used.

Release decision: **BLOCKED — NOT READY TO MERGE INTO MAIN**.
