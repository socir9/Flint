# Dependency review and refresh — 2026-09-08

Starting and remotely rechecked integration commit:
`7d50ff91734494c8e0bfcb8a43f06c9fd1969537`. The worktree was clean, and `git fetch origin`
confirmed HEAD equalled origin/integration. No old Dependabot branch was merged.

## Dependency results

| Dependency | Resolved before this task | Resolved after | Ownership | Result |
| --- | --- | --- | --- | --- |
| js-yaml | Client 4.3.2; contract generator 4.3.1 | 4.3.2 in both | Direct client dev dependency; transitive generator dependency | Generator patched; newer client version preserved |
| brace-expansion | 1.1.18, 2.1.4, 5.0.9 | unchanged | Transitive minimatch/glob/build/lint tooling | Already current in each compatible major |
| undici | 6.28.1, 7.29.1 | unchanged | Transitive node-gyp and jsdom | Already newer than PR target |
| tar | 7.5.22 | unchanged | Transitive app-builder-lib and node-gyp | Already at PR target/current compatible release |
| aiohttp | 3.14.3 | unchanged | Transitive livekit-api (`aiohttp>=3.9.0`) | Already at PR target/latest PyPI release |

Registry checks on 2026-09-08 found these to be the newest stable releases in the
respective existing npm major lines; PyPI's latest aiohttp was 3.14.3. No unrelated
major/minor upgrade, dependency promotion, or downgrade was introduced.

The generator uses openapi-typescript 7.13.0 -> @redocly/openapi-core 1.34.19 ->
exact js-yaml 4.3.1. The newest compatible Redocly 1.x still has that exact pin.
`npm update js-yaml --package-lock-only --ignore-scripts --no-audit --no-fund --prefix
client/scripts/contract-generator` therefore made no change. A parent-scoped override
for Redocly's js-yaml selects 4.3.2 without introducing a new direct dependency.
`npm install --package-lock-only --ignore-scripts --no-audit --no-fund --prefix
client/scripts/contract-generator` generated the lock change: only js-yaml's version,
registry URL and integrity changed. No integrity value was manually edited.

The main client package.json/package-lock.json and server pyproject.toml/uv.lock
remain byte-for-byte unchanged. They already supersede all five old PRs.

## Files changed and license metadata

- client/scripts/contract-generator/package.json: narrowly scoped override.
- client/scripts/contract-generator/package-lock.json: npm-generated patch resolution.
- THIRD_PARTY_NOTICES.md: corrected only the five reviewed dependency families.
- This evidence report.

No checked-in notices generator was found. The existing documented inventory method
is lockfile metadata plus installed Python distribution metadata. The refreshed rows
were mechanically derived using that method: MIT for js-yaml/brace-expansion/undici,
BlueOak-1.0.0 for tar, and installed aiohttp 3.14.3's `License-Expression` of
`Apache-2.0 AND MIT`. Other dated inventory entries/totals are explicitly left within
their historical scope. The generator's js-yaml MIT license is also acknowledged.
The local extraction script and inputs are under ignored artifacts; no license was invented.

## Security and compatibility

Newly applied here: [js-yaml 4.3.2](https://github.com/nodeca/js-yaml/blob/4.3.2/CHANGELOG.md)
counts empty merge mappings toward its work limit and caps merge sequence length at
100, limiting pathological YAML CPU consumption. This can reject unusually large
merge sequences; the repository's actual contract generation/check passed unchanged.
No CVE identifier is claimed for this new patch. npm audit reported zero advisories
even before the generator patch; the upstream security changelog motivates it.

Already present on integration before this task:

- js-yaml 4.3.1's ordered-map duplicate-check complexity fix, plus the client 4.3.2 fix.
- brace-expansion's bounded expansion-length fix for
  [GHSA-mh99-v99m-4gvg / CVE-2026-14257](https://github.com/juliangruber/brace-expansion/security/advisories/GHSA-mh99-v99m-4gvg).
  The installed 1.1.18/2.1.4/5.0.9 versions exceed the patched-version floors.
- [Undici 6.28.0](https://github.com/nodejs/undici/releases/tag/v6.28.0) hardens body
  content-type, partial-response framing and cookie attributes; retained
  [6.28.1](https://github.com/nodejs/undici/releases/tag/v6.28.1) and
  [7.29.1](https://github.com/nodejs/undici/releases/tag/v7.29.1) also contain newer
  WebSocket/decompression/retry fixes. These are inherited fixes, not newly fixed CVEs
  attributed to this commit.
- tar 7.5.21 prevents [unbounded listing recursion](https://github.com/isaacs/node-tar/commit/631ae59121bf8fc8a22bbae35f074cb9b789cd4a);
  7.5.22 also accepts a falsy transform. No unverified CVE/path-traversal claim is made.
- [aiohttp 3.14.3](https://github.com/aio-libs/aiohttp/releases/tag/v3.14.3) removes all
  copies of sensitive headers on cross-origin redirects and fixes C-parser error
  construction. Upstream labels these bug fixes; no CVE is inferred.

Remaining known advisories: **0** in the full client npm audit, **0** in the separate
generator audit, **0** in the Python locked pip-audit (102 SBOM components). This is
the result of those audits, not a claim that all future vulnerabilities are absent.
No `npm audit fix --force`, unrelated major upgrade or application refactor was used.

## Packaging

| Format | Executed result |
| --- | --- |
| Windows NSIS | NOT RUN; unchanged target/output configuration and Windows package-contract tests inspected/passed, no Windows binary/lifecycle claim |
| Linux AppImage | PASS actual build and package-output verification; install/start lifecycle NOT RUN in this task |
| Linux deb | PASS actual build and package-output verification; install/remove lifecycle NOT RUN in this task |
| Arch pacman | PASS actual build, strict metadata/checksum, install/query/files, installed native Wayland input/security/resize/close, explicit X11 and removal/cleanup |

Additional Electron build/hidden secure startup and deterministic native-adapter E2E:
PASS, one test, using the repository's 1920x1080x24 Xvfb configuration. No host GUI,
camera, microphone, display or audio devices were accessed.

## Dependabot PR dispositions

All were OPEN, targeted main, and changed only the lockfile listed below when read.
They were rechecked after local verification. Each is eligible for the user-authorized
closure after this commit; the versions already exist in the remote integration base,
so cleanup does not depend on pushing this local generator follow-up.

| PR | Original request | Changed file | Disposition |
| --- | --- | --- | --- |
| #20 | tar 7.5.20 -> 7.5.22 | client/package-lock.json | SUPERSEDED |
| #22 | undici 6.27.0 -> 6.28.0 | client/package-lock.json | SUPERSEDED |
| #23 | brace-expansion 1.1.16 -> 1.1.18 | client/package-lock.json | SUPERSEDED |
| #24 | aiohttp 3.14.1 -> 3.14.3 | server/uv.lock | SUPERSEDED |
| #26 | js-yaml 4.3.0 -> 4.3.1 | client/package-lock.json | SUPERSEDED |

## Test Evidence

Commands below ran inside the named disposable containers from their project cwd,
unless otherwise stated. Client: existing client/Dockerfile.arch, Node 22.23.1,
npm 10.9.8, Arch userspace. Server: existing server/Dockerfile.test, Python 3.12.13,
uv 0.11.8, Alpine 3.23. Docker Engine 29.7.2 ran on the Windows orchestration host.
All PASS results derive from commands actually run with exit 0; this Markdown is
self-reported local evidence, not a CI attestation. No CI was triggered/no push made.
Artifacts: `artifacts/dependency-review-20260908/` (ignored) contains client logs,
Python SBOM, package binaries and sanitized Arch runtime summaries.

```json
{
  "version": 1,
  "tests": [
    {"platform":"Linux","kind":"automated","area":"client","command":"npm ci --no-audit --no-fund","environment":"orbitchat-deps-client-check, Node 22.23.1, clean dependency install","result":"PASS","source":"self-reported","artifact":"artifacts/dependency-review-20260908/client/install.log"},
    {"platform":"Linux","kind":"automated","area":"client","command":"npm run contracts:install","environment":"orbitchat-deps-client-check","result":"PASS","source":"self-reported","artifact":"artifacts/dependency-review-20260908/client/contracts-install.log"},
    {"platform":"Linux","kind":"automated","area":"client","command":"npm run contracts:check","environment":"orbitchat-deps-client-check with repository contracts copied in","result":"PASS","source":"self-reported","artifact":"artifacts/dependency-review-20260908/client/contracts-check.log"},
    {"platform":"Linux","kind":"automated","area":"client","command":"npm run format:check","environment":"orbitchat-deps-client-check","result":"PASS","source":"self-reported","artifact":"artifacts/dependency-review-20260908/client/format.log"},
    {"platform":"Linux","kind":"automated","area":"client","command":"npm run lint","environment":"orbitchat-deps-client-check","result":"PASS","source":"self-reported","artifact":"artifacts/dependency-review-20260908/client/lint.log"},
    {"platform":"Linux","kind":"automated","area":"client","command":"npm run typecheck","environment":"orbitchat-deps-client-check","result":"PASS","source":"self-reported","artifact":"artifacts/dependency-review-20260908/client/typecheck.log"},
    {"platform":"Linux","kind":"automated","area":"client","command":"npm run test:unit","environment":"orbitchat-deps-client-check","result":"PASS","source":"self-reported","artifact":"artifacts/dependency-review-20260908/client/unit.log; 102 tests"},
    {"platform":"Linux","kind":"automated","area":"client","command":"npm run test:component","environment":"orbitchat-deps-client-check","result":"PASS","source":"self-reported","artifact":"artifacts/dependency-review-20260908/client/component.log; 24 tests"},
    {"platform":"Linux","kind":"automated","area":"client","command":"npm run test:security","environment":"orbitchat-deps-client-check","result":"PASS","source":"self-reported","artifact":"artifacts/dependency-review-20260908/client/security.log; 26 tests"},
    {"platform":"Linux","kind":"automated","area":"client","command":"npm run test:packaging","environment":"orbitchat-deps-client-check with repository workflow fixtures","result":"PASS","source":"self-reported","artifact":"artifacts/dependency-review-20260908/client/packaging.log; 8 tests"},
    {"platform":"Linux","kind":"automated","area":"client","command":"npm audit --json","environment":"orbitchat-deps-client-check","result":"PASS","source":"self-reported","artifact":"artifacts/dependency-review-20260908/client/audit.log; zero advisories"},
    {"platform":"Linux","kind":"automated","area":"client","command":"npm audit --json --prefix scripts/contract-generator","environment":"orbitchat-deps-client-check","result":"PASS","source":"self-reported","artifact":"artifacts/dependency-review-20260908/client/contracts-audit.log; zero advisories"},
    {"platform":"Linux","kind":"automated","area":"client","command":"npm ls js-yaml brace-expansion undici tar","environment":"orbitchat-deps-client-check","result":"PASS","source":"self-reported","artifact":"artifacts/dependency-review-20260908/client/resolved.log"},
    {"platform":"Linux","kind":"automated","area":"client","command":"npm run dist:linux","environment":"orbitchat-deps-client-check","result":"PASS","source":"self-reported","artifact":"artifacts/dependency-review-20260908/client/dist-linux.log; linux-packages/"},
    {"platform":"Linux","kind":"automated","area":"visual","command":"bash scripts/arch-lifecycle.sh","environment":"orbitchat-deps-client-check, isolated Sway/Wayland and Xvfb/X11","result":"PASS","source":"self-reported","artifact":"artifacts/dependency-review-20260908/client/arch-lifecycle.log; arch-package/; arch-runtime/"},
    {"platform":"Linux","kind":"automated","area":"client","command":"dbus-run-session -- xvfb-run --auto-servernum --server-args='-screen 0 1920x1080x24 -ac +extension RANDR' npm run test:e2e:electron","environment":"orbitchat-deps-client-check; pinned Electron installed via npx install-electron --no; root-owned mode-4755 sandbox helper","result":"PASS","source":"self-reported","artifact":"artifacts/dependency-review-20260908/client/electron-e2e-1920.log; 1 test"},
    {"platform":"Linux","kind":"automated","area":"backend","command":"uv lock --check","environment":"orbitchat-deps-server-check, UV_CACHE_DIR=/tmp/uv-cache","result":"PASS","source":"self-reported","artifact":"local command output; unchanged server/uv.lock"},
    {"platform":"Linux","kind":"automated","area":"backend","command":"uv sync --frozen --no-editable","environment":"orbitchat-deps-server-check, existing test image and corrected disposable /app ownership","result":"PASS","source":"self-reported","artifact":"local command output; 103 installed distributions including project"},
    {"platform":"Linux","kind":"automated","area":"backend","command":"uv run ruff format --check --no-cache .","environment":"orbitchat-deps-server-check","result":"PASS","source":"self-reported","artifact":"local command output; 125 files"},
    {"platform":"Linux","kind":"automated","area":"backend","command":"uv run ruff check --no-cache .","environment":"orbitchat-deps-server-check","result":"PASS","source":"self-reported","artifact":"local command output"},
    {"platform":"Linux","kind":"automated","area":"backend","command":"uv run pyright","environment":"orbitchat-deps-server-check","result":"PASS","source":"self-reported","artifact":"local command output; 0 errors, 0 warnings"},
    {"platform":"Linux","kind":"automated","area":"backend","command":"uv run pytest -q -W error -p no:cacheprovider tests/unit tests/test_health.py","environment":"orbitchat-deps-server-check","result":"PASS","source":"self-reported","artifact":"local command output; 112 tests including auth/security/permissions"},
    {"platform":"Linux","kind":"automated","area":"backend","command":"uv export --frozen --no-emit-project --format requirements-txt --output-file /tmp/locked-requirements.txt; uv run pip-audit --strict --disable-pip --requirement /tmp/locked-requirements.txt --format cyclonedx-json --output /tmp/dependency-sbom.json","environment":"orbitchat-deps-server-check, XDG_CACHE_HOME=/tmp/audit-cache","result":"PASS","source":"self-reported","artifact":"artifacts/dependency-review-20260908/server-sbom.json; zero advisories"},
    {"platform":"Windows","kind":"automated","area":"client","command":"npm run dist:win and Windows installer lifecycle","environment":"Windows native runner","result":"NOT RUN","source":"self-reported","artifact":"none","reason":"No Windows dependency or build-target change; supported Node 22 Linux builds and Windows package-contract assertions executed. Host Node 24 is outside the supported range."},
    {"platform":"Linux","kind":"automated","area":"integration","command":"Full backend PostgreSQL/Redis/MinIO/LiveKit integration suite","environment":"isolated service stack","result":"NOT RUN","source":"self-reported","artifact":"none","reason":"Server dependencies and source already at current versions and unchanged; required unit/security, type and locked audit checks executed."},
    {"platform":"Windows","kind":"automated","area":"infrastructure","command":"git diff --check","environment":"integration worktree","result":"PASS","source":"self-reported","artifact":"local command output"}
  ],
  "limitations": [
    "Windows native build/install, AppImage/deb lifecycle and full backend integration were not run; their outcomes are not claimed.",
    "No CI run or remote push was performed for this local follow-up.",
    "Audits report known vulnerabilities only; the remaining dated license inventory was not globally regenerated."
  ]
}
```

Earlier FAIL attempts were not counted as PASS: the root-built server venv initially
prevented unprivileged resync (fixed by ownership adjustment only inside the disposable
container); pip-audit's absent home/cache was fixed with XDG_CACHE_HOME under /tmp;
the client packaging image initially lacked contracts and workflow test fixtures
(copied from the checkout); default Xvfb geometry caused an off-viewport Electron link
timeout (the exact repository E2E geometry passed). None required source, sandbox or
permission-policy changes. RTK was unavailable in this session, so direct commands ran.

## Git and cleanup

Create a conventional local commit with `Test-Evidence: docs/coordination/dependency-refresh.md`.
Do not push, merge main, rewrite history or remove Dependabot branches. The user permits
closing verified superseded PRs with an explanatory comment; repository permissions
were checked and include maintain/push. The final user-facing report records the actual
closure outcome after the commit, rather than claiming an unperformed closure here.
