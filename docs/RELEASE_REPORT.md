# OrbitChat release-candidate report

Review date: 2026-07-13

Candidate label: `0.1.0-rc.0` (evaluation label only; not published)

Tested integration implementation baseline: `0b1dbcd4c62cc28be88f18e0065d26097fcab871`

Contract: OpenAPI `0.7.0`, realtime envelope/commands `v1`

Recommendation: **BLOCK — do not merge to `main`, publish, or distribute**

## Integrated scope

- Backend M4-M6 range `429c1858d709802464034d38b9468bea3a56d4f4` through
  `851630c3bac005d5ca4184f7917d59ea50ee7003` was accepted in merge commit
  `c917eefb0314a18f12cf94fda22961355f7fdfba`. Earlier backend M1-M3 was already integrated.
- Compose synchronization is `244d2d44239c8d170cce4ef16b7b6147b2ce4808`.
- Client M0 was accepted earlier in merge commit `9bce7bee30afe1407e99305e516a477ad8c0fb8b`.
- Client M1-M5 commits `a7bdf03974486aaa8c421efdf6c0cc425130f125` through
  `b9813dca697ec4b3893ec4661e945396dff936d6` were reviewed but **not integrated**. The later
  `76d9614f0c5ef466848aed37fffc8a0d51371b24` merely merges `integration` back into the client
  branch; it does not repair its real-adapter contract.
- Semantic merge conflicts: none. No conflict regression test was required.

Migrations are `20260713_0001_initial_backend_schema.py`,
`20260713_0002_upload_inspection_metadata.py`, and
`20260713_0003_livekit_media_authorization.py`. Empty upgrade, schema check, downgrade to base,
re-upgrade, and second schema check all exited 0.

## Images and dependencies

The isolated backend run used PostgreSQL 17.10 (`postgres:17-alpine` digest
`742f40ea…`), Redis 8.8.0 (`redis:8-alpine` digest `9d317178…`), MinIO
`RELEASE.2025-04-22T22-12-26Z` digest `a1ea29fa…`, MinIO client
`RELEASE.2025-03-12T17-29-24Z` digest `470f5546…`, and LiveKit 1.13.3 digest
`483b8b7b…`. Application image IDs were backend `f16ff9e3…`, backend-test `9878d0f4…`, and
client candidate E2E `f1d84287…`; all are local linux/amd64 images and were not published.

Application versions are backend `0.1.0` on Python 3.12 and client `0.1.0` with Electron 43.1.0,
React 19.2.7, LiveKit client 2.20.1, TypeScript 6.0.3, Vite 8.1.4, Vitest 4.1.10,
Playwright 1.61.1, and electron-builder 26.15.3. Exact resolution remains in committed lockfiles.

## Executed validation

The integration coordinator executed this backend gate in isolated Compose project
`orbitchat-sync-m6-20260713`:

```text
ruff format --check --no-cache .
ruff check --no-cache .
pyright
pytest -q -W error -p no:cacheprovider --cov=orbitchat --cov-branch --cov-fail-under=90
```

Final result: format/Ruff/strict Pyright passed; pytest 188 passed, 0 failed, 0 skipped in 86.31 s;
coverage 4,730/4,730 statements and 884/884 branches (100%). Contract selection passed 5/5.
Focused backend acceptance passed 6/6: friend/DM, server/channel/invite/join, realtime
message/replay/ack, upload/cleanup, synthetic voice validation, and media-token authorization.

The initial orchestration attempt is intentionally retained: 178 passed, 10 failed, coverage
95.76%, exit 1 because the separately running API consumed outbox rows and a required MinIO alias
was missing. The environment was recreated from empty disposable volumes, corrected, and rerun;
this failure is not hidden or counted as a product pass.

Client candidate commands executed against `agent/client` passed Prettier, ESLint, TypeScript,
Vitest 82/82, renderer Playwright 5/5, and hidden Electron/Xvfb 1/1. Candidate coverage was 96.26%
statements, 88.99% branches, 96.67% functions, and 98.37% lines. These were deterministic
mock/synthetic tests, not integrated backend/client E2E. Python and npm dependency audits each
reported 0 known ecosystem vulnerabilities.

## Packaging and artifacts

No release package was built from `integration`. Preserved **unmerged client-candidate** artifacts:

- Windows NSIS: `I:\OrbitChat-client\client\release\OrbitChat-0.1.0-win-x64.exe`,
  105,741,639 bytes, SHA-256
  `67233206DC5520FE9DD347889F57E65CE97F4232465F1671DA7D0995A6ED00BE`, Authenticode
  `NotSigned`. Built on the active Windows host without launching it, not on a hosted runner or
  dedicated VM. Startup/installer smoke tests were not performed.
- Linux AppImage: `I:\OrbitChat-client\client\artifacts\linux-package-final-20260713\OrbitChat-0.1.0-linux-x86_64.AppImage`,
  128,034,681 bytes, SHA-256
  `C1F0DCCD8DB372B3A34D8D72B0519A7791C27CE76290E7243B931F5B850B0E29`.
- Linux deb: `I:\OrbitChat-client\client\artifacts\linux-package-final-20260713\OrbitChat-0.1.0-linux-amd64.deb`,
  104,612,648 bytes, SHA-256
  `2BCB0D7F29C342E63BF3D2AA229AE8D0A0165AC6668EA1DE6DC62D58216862B1`.
  Linux packages were built/inspected in Debian 12, not Ubuntu 24.04, and were not launched on a
  physical distribution.

Backend JUnit/coverage evidence is under `artifacts/backend-sync/`. The client Electron report and
source/received color-bar frames are under `artifacts/client-sync/electron-e2e/`. Candidate UI
screenshots are under `I:\OrbitChat-client\client\artifacts\screenshots\`. A preserved failure
trace is under `I:\OrbitChat-client\client\artifacts\docker-electron-m5-20260713\electron-e2e\results\`.

## Media, accessibility, and performance

Only fake/synthetic media was used. Source and received color-bar images were inspected and retained
distinguishable red/green/blue regions; neither was blank, grayscale, nor obviously channel-swapped.
No real device was tested. Linux system audio is unsupported and correctly falls back to video-only;
Windows loopback/system audio was not executed. No real two-party LiveKit track session ran.

Accessibility automation included 4/4 focused assertions plus keyboard/renderer flows and passed on
the client candidate. A real screen reader, physical media accessibility, and dedicated OS contrast
review were not performed. Bundle size is within the initial gzip budget and virtualization/lazy
loading/cleanup paths were inspected; startup, latency, FPS, and memory budgets were not measured on
reference hardware. See the dedicated media and performance reports.

## Security and release gates

Docker Scout exited 2. Backend image text output: 1 critical and 2 high package findings. Client E2E
image text output: 1 critical and 49 high package findings; SARIF reported 44 unique vulnerabilities
across 14 packages. The shared critical is `CVE-2026-12087`; Scout reported no fixed Debian Perl
version. Machine-readable results are under `artifacts/security/`. The project/license review is
incomplete. A limited value-suppressing repository/history
scan found no secret-pattern candidate files, but a dedicated Gitleaks-equivalent scan was not
available. See `docs/SECURITY_REVIEW.md`.

Required gates not passed or not executed: generated-client freshness, real REST/WebSocket contract
tests, full integration E2E, deterministic seed, real LiveKit two-client E2E, hosted Windows build
and package/startup smoke, Ubuntu build/Electron/package smoke, signatures, zero-critical/high image
scan, complete license review, real-device/manual media, reference performance, and remote CI.

## CI, PR, cleanup, and decision

The repository has no Git remote, remote branches, owner/repository identity, or `gh` CLI. PRs,
reviews, issues, and GitHub CI could not be inspected or updated through the GitHub integration.
The checked-in integration workflow still declares key gates pending. No push, PR, release, image
publication, or `main` merge occurred.

Disposable project containers, network, and volumes were removed after validation; no matching
Electron/Xvfb process or project resource remained. Development data was not touched.

Release recommendation is **BLOCK**. Resolve the real client contract and integrate it, implement
the isolated full-system runner/seed, remediate or formally accept every critical/high image finding
under policy, run the missing platform/media/accessibility/performance gates, and obtain green
remote CI before asking for final merge authorization. Authorization is still required even after
all gates become green.
