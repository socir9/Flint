> Historical backend/shared report. Previous client references are retired;
> see [replacement integration](NEW_CLIENT.md). No acceptance of a new client is established here.

# Security review

Review date: 2026-07-13. Candidate branches remain private and unmerged to `main`. Result:
**FAIL / release blocked** because container critical/high findings, MinIO/Redis legal decisions,
production Authenticode signing, and physical/manual gates remain unresolved. Flint itself is
licensed under the GNU Affero General Public License v3 (see the repository `LICENSE`).

## Verified controls

The backend suite covers Argon2id, access expiry, refresh rotation/reuse family revocation,
logout/session termination, central permissions, rate limiting, safe errors/log redaction, upload
authorization/inspection, WebSocket authentication/replay/slow-consumer paths, minimal LiveKit
grants, webhook verification, CORS, request limits, and migrations with enforced coverage. Client
automation covers strict TypeScript, formatting/lint, business-logic coverage, accessibility,
renderer workflows, Electron isolation/sandbox/IPC/navigation protections, fake-media lifecycle,
and package structure. The integration workflow now runs the real HTTP, WebSocket, MinIO upload,
refresh, logout, and two-user service flow against an isolated Compose stack.

API/test containers run as non-root. The client E2E image runs as `node` with a root-owned setuid
Chromium sandbox and passes with `no-new-privileges`, all capabilities dropped, no privileged
mode, no Docker socket, and no host display/audio/media/device mounts. Production mocks fail
closed. No vulnerability ignore or suppression rule was added in this review.

## Dependencies, secrets, and licensing

- npm and Python dependency audits remain release gates. The lockfiles and third-party notices are
  preserved; `LICENSE` and `THIRD_PARTY_NOTICES.md` are still copied into desktop packages.
- The prior redacted full-history secret review found no real credential/private key/token. This
  task did not repeat or weaken that completed scan.
- MinIO Server and `mc` are AGPL-3.0; Redis 8 has RSALv2/SSPLv1/AGPLv3 choices. The separate
  server images are downloaded by Docker, while the Apache-2.0 MinIO SDK and MIT redis-py client
  are copied into the API image. The exact technical boundaries and replacement paths are in
  `LICENSING_ARCHITECTURE.md`. Qualified legal review is still mandatory.

## Reproduced container findings

Docker Scout 1.22.0 was run with
`docker scout cves --only-severity critical,high --details --locations` against clean rebuilt
images. The pre-change result exactly reproduced the previous report:

| Image                      | Before               | Affected package and Scout layer                                                                                                                                                                                                                                                        |
| -------------------------- | -------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| API `35b52ff649c2…`        | 1 critical / 2 high  | Debian `perl-base` 5.36.0-7+deb12u3; CVE-2026-12087, CVE-2026-48959, CVE-2026-48962; base layer `sha256:b05a96227958…`; no fixed Debian version reported                                                                                                                                |
| Client E2E `36d8b2b4dbf1…` | 1 critical / 17 high | the same Perl findings in base layer `b05a962…`; Xorg 2:21.1.7-3+deb12u12 (7 highs) and NSS 2:3.87.1-1+deb12u2 (3 highs) in apt layer `e57e0cfd…`; WiX 3.10.0.2103 (3 highs) in npm layer `aaaa31ed…`; global npm sigstore 3.1.0 and picomatch 4.0.3 (1 high each) in layer `320b9cd8…` |

The client CVEs were Xorg CVE-2026-50256 through CVE-2026-50261 plus CVE-2026-50264; NSS
CVE-2026-12318, CVE-2026-6766, and CVE-2026-6772; WiX CVE-2024-24810,
CVE-2024-29187, and CVE-2024-29188; sigstore CVE-2026-48815; and picomatch
CVE-2026-33671.

## Remediation and rescans

- The API now uses digest-pinned Python 3.12.13/Alpine 3.23. The production image
  `7806c5bffe60…` scans at **0 critical / 2 high**, eliminating the Debian Perl cluster. The
  remaining Alpine `sqlite` 3.51.2-r0 findings are CVE-2026-11822 and CVE-2026-11824 in Scout
  layer `8: sha256:74feb77ce9a8…`; both report **not fixed**. OrbitChat production persistence
  uses PostgreSQL rather than SQLite, but the package is present and the findings are not waived.
- The E2E image moved to digest-pinned Node 22.23.1/Debian 13. Xorg
  2:21.1.16-1.3+deb13u3 and NSS 2:3.110-1+deb13u3 no longer match the 10 previous findings.
  Scout listed upstream Xorg 21.1.23 and WiX 3.14/3.14.1 as fixes; Debian supplies security
  backports under its own version. The image prebuilds the app, removes global npm, and runs
  Playwright directly, so the vulnerable global sigstore/picomatch copies are absent. Project
  picomatch resolves to 4.0.5. OrbitChat does not build Squirrel; its optional WiX tool directory is
  removed from the E2E image rather than executed or bundled.
- The final client E2E image `7a5d06e72af0…` scans at **1 critical / 2 high**, all Debian
  `perl-base` 5.40.1-6 in base layer `0: sha256:3edb2192497a…`: CVE-2026-12087,
  CVE-2026-48959, and CVE-2026-48962. Scout reports no fixed Debian version. The image is
  build/test-only and the E2E path does not invoke Perl, but those facts do not clear the gate.

## Remaining security release requirements

Do not release until an approved base/package removes, or an authorized risk owner formally
accepts, every remaining critical/high finding. Also require the qualified MinIO/Redis decision,
valid production Authenticode signing, production TLS/ClamAV/TURN/secret-management validation,
and completed physical/manual checks in `MANUAL_RELEASE_CHECKLIST.md`. This review is neither a
penetration test nor a legal opinion.
