# Security review

Review date: 2026-07-13. Baseline: `0b1dbcd4c62cc28be88f18e0065d26097fcab871` plus the
unmerged client candidate through `76d9614f0c5ef466848aed37fffc8a0d51371b24` where explicitly
identified. Result: **FAIL — unresolved critical findings and incomplete cross-service client**.

## Confirmed controls

Backend tests cover Argon2 password hashing, short-lived access tokens, refresh rotation/reuse
family revocation, logout/session revocation, authorization and permission boundaries, safe error
envelopes, rate/request limits, upload state and authorization, WebSocket authorization/sequencing,
minimal LiveKit grants, webhook signature/replay handling, CORS, and log redaction. The complete
containerized suite passed 188/188 with 100% measured statement/branch coverage. This is strong test
evidence, not a production penetration test.

Client candidate source/tests assert `contextIsolation`, disabled Node integration, renderer
sandboxing, a narrow frozen preload API, sender and Zod payload validation, restrictive CSP,
blocked navigation/windows/webviews, allowlisted HTTPS external URLs, packaged remote-debugging
rejection, OS-protected refresh storage, and fake/headless test boundaries. Security tests passed
26/26. The client is unmerged and defaults to mock services.

Application images run as non-root: backend `10001:10001`, backend test `10001:10001`, and client
E2E `node`. The isolated run used no privileged container, Docker socket, host display/media
device, or development database. Compose pins dependency images by digest and uses disposable
test volumes/network.

## Blocking findings

1. **Critical — container vulnerability gate red.** Docker Scout 1.22.0 found
   `CVE-2026-12087` in Debian Perl in both `orbitchat-backend:m6` and
   `orbitchat-client-e2e:sync-m5`; Scout reported no fixed version. Backend totals were 1 critical
   and 2 high package findings. Client text output counted 1 critical and 49 high package findings;
   its SARIF export reported 44 unique vulnerabilities across 14 packages. Scout exited 2 for both
   images. Rebuild on reviewed patched/minimal bases or document an
   evidence-backed accepted mitigation; the current policy permits neither release nor exception.
2. **High — client build/E2E image contains fixable findings.** Examples from the executed Scout
   output include `sigstore` 3.0.0 (`CVE-2026-48815`, fixed in 4.1.1), a vulnerable `glob` range
   (`CVE-2025-64756`, reported fixed in 11.1.0), and Debian PAM below its reported fixed revision.
   A full remediation scan must be attached after lock/base updates.
3. **High — real client authentication/transport is undefined.** Backend upgrade-header bearer
   authentication cannot be supplied by the candidate's browser `WebSocket` constructor, while its
   in-band auth frame is rejected by the backend schema. Do not weaken WebSocket authorization to
   make the client connect; choose and threat-model a compatible transport boundary.
4. **High — release artifacts are unsigned and not built from integrated code.** The Windows NSIS
   file has Authenticode `NotSigned`; both Windows/Linux artifacts belong to `agent/client`, whose
   M1-M5 range is not integrated.
5. **Operational — malware scanning/cleanup is incomplete.** Upload validation is tested, but no
   ClamAV service/worker or scheduled cleanup worker is in the clean Compose path.

## Dependency, image, secret, and license evidence

- `pip-audit --strict --disable-pip`: 0 known vulnerabilities for the locked backend environment;
  the local project package is not a PyPI subject.
- `npm audit --audit-level=high`: 0 known vulnerabilities for the candidate lockfile.
- Those ecosystem audits do not supersede the red image scan.
- A value-suppressing current-tree and all-commit regex scan for private-key headers and common
  token/key formats returned 0 candidate files. Gitleaks, Trivy, Syft, and Grype were unavailable;
  this limited scan is not a substitute for a dedicated history scanner.
- The major dependency license review is incomplete, and the repository's own license remains
  pending. Distribution approval is blocked.
- Machine-readable image reports are preserved at
  `artifacts/security/backend-image.sarif.json` (SHA-256
  `603C4461FCDFAD8545D624F4BBEF7E65CD4E1CE34963BB22A3F30DB8B0CE5A65`) and
  `artifacts/security/client-e2e-image.sarif.json` (SHA-256
  `9885DD2EE2C0E2F707BF83A2D5171F440D9A4F1B35AD82216471B704F05ABD97`).

## Required remediation

- Resolve the transport/auth contract without reducing authentication, authorization, sequencing,
  or replay controls; generate client types and add cross-project negative tests.
- Rebase runtime/build images on reviewed patched or smaller bases, update fixable npm/OS packages,
  rerun Scout with `--exit-code`, and require zero unmitigated critical/high findings.
- Add ClamAV and cleanup operations to the isolated production-like path without privileged access.
- Run a dedicated secret-history scanner and complete license approval.
- Sign release artifacts and verify signatures/package contents on controlled runners.
