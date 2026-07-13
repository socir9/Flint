# Security review

Review date: 2026-07-13. Source checkpoint: `169786b`. Result: **FAIL** because critical/high image
findings remain and the project has no declared distribution license.

## Verified controls

The 189-test backend suite covers Argon2id, access expiry, refresh rotation/reuse family revocation,
logout/session termination, central permissions, rate limiting, safe errors/log redaction, upload
authorization/inspection, WebSocket authentication/replay/slow-consumer paths, minimal LiveKit
grants, webhook verification, CORS, request limits, and migrations. It passed with 100% statements
and branches. The Electron suite asserts context isolation, disabled Node integration, sandboxing,
narrow validated preload/IPC, CSP, navigation/window blocking, safe external URLs, OS-protected
refresh storage, and no release remote debugging.

The API and test containers run as non-root; the fresh client test image runs as `node` and passed
with `no-new-privileges`, all capabilities dropped, no privileged mode, no Docker socket, and no
host media/display mounts. Production mocks fail closed. Compose storage/API secrets are supplied
only through environment variables.

## Dependency and secret evidence

- `npm audit --omit=dev --audit-level=high` and full `npm audit --audit-level=high`: 0 findings.
- `pip-audit --progress-spinner off --skip-editable`: 0 known dependency findings; only the local
  non-PyPI `orbitchat-server` package was skipped.
- Gitleaks latest scanned 41 commits and the current tree with redaction. It reported 4 history
  candidates in OpenAPI examples/export code and 21 tree candidates in the same generated examples
  plus ignored packaged test fixtures. Review found only synthetic example/test values and no
  private-key/cloud-key markers. Reports are `artifacts/security/gitleaks-*.json`.
- Node production dependencies: MIT 22, Apache-2.0 4, dual Apache/BSD 1, ISC 1, 0BSD 1, BSD-3 1;
  only OrbitChat itself is `UNLICENSED`. Python dependencies have recognized permissive/MPL/PSF
  metadata; only local `orbitchat-server` is `UNKNOWN`. A project license must be chosen by its
  owners before distribution.

## Container findings

Docker Scout 1.22.0 SARIF is preserved at `artifacts/backend-sync/final-commit-api-scout.sarif` and
`artifacts/client-security/final-e2e-scout.sarif`.

Production API (`python:3.12.13-slim-bookworm`) has 1 critical and 2 high findings, all essential
Debian `perl-base` 5.36.0-7+deb12u3 with no fixed version reported: `CVE-2026-12087` (critical),
`CVE-2026-48959`, and `CVE-2026-48962`. `perl-base` is Essential/required, so removing it from this
base is not a safe remediation. Runtime reachability from OrbitChat was not demonstrated, but the
release policy allows no unexplained/unaccepted critical.

The fresh build/test-only client image, upgraded and pinned to Node 22.23.1 digest
`53ada149…18bf`, dropped from 44 to 18 findings: 1 critical and 17 high across six packages. The
critical and two Perl highs are the same no-fix Debian findings. Other highs are NSS
(`CVE-2026-12318`, `-6766`, `-6772`, no fix), Xorg server (`CVE-2026-50256` through `-50261` and
`-50264`, no fix), build-only WiX 3.10 (`CVE-2024-24810`, `-29187`, `-29188`, fixes available),
picomatch 4.0.3 (`CVE-2026-33671`, 4.0.4 fixed), and sigstore 3.1.0 (`CVE-2026-48815`, 4.1.1
fixed). This image is not shipped to desktop users, but it is part of the release pipeline and the
high findings remain unresolved.

## Release requirements

Do not release until a reviewed base removes or an authorized risk owner formally accepts every
critical/high finding, fixable build dependencies are upgraded, Scout is rerun, the project license
is declared, Windows artifacts are Authenticode-signed, and production TLS/ClamAV/TURN/secret
management is validated. The present review is not a penetration test.
