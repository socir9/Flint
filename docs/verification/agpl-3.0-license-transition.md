# AGPL-3.0 licensing transition

Branch `chore/agpl-3.0-license-transition` from `origin/integration` (tree
`619d3d9f`, identical to `origin/main`). No application code changed: only
license/metadata files, notices and documentation.

## Changes

- Preserved the official AGPL-3.0 root `LICENSE` (unchanged, blob `be3f7b28`);
  `server/LICENSE` is now a byte-identical copy of that same text.
- Replaced remaining proprietary declarations: `LICENSE-NOTICE.md`,
  `server/README.md`, `server/pyproject.toml`, `infra/network/pyproject.toml`,
  `screenshare/packaging/PKGBUILD(.updater-bridge)`, `docs/LICENSING_ARCHITECTURE.md`,
  `docs/SECURITY_REVIEW.md`, `docs/KNOWN_LIMITATIONS.md`, `THIRD_PARTY_NOTICES.md`.
- Added `license-file` to the `screenshare` root crate and the `flint-android`,
  `flint-mobile-layout-check` and `flint-reference-parity` manifests (the updater
  workspace already used `../../LICENSE`).
- Rewrote `README.md` to describe the current architecture, platforms,
  features, testing and installation; removed the local path from
  `docs/SERVER_INSTALLATION.md`.
- Third-party notices and all bundled third-party license texts were left intact.

## Dependency review

- Rust (`cargo metadata`, 804 packages): 0 packages now lack license metadata.
  Only permissive/weak-copyleft licenses appear (MIT, Apache-2.0, BSD, ISC, Zlib,
  Unicode-3.0, MPL-2.0 `option-ext`, `r-efi` dual with LGPL-2.1-or-later option).
  Slint 1.18 crates are `GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR
  LicenseRef-Slint-Software-3.0`; under AGPL-3.0 a Slint royalty-free/commercial
  choice may still be needed for redistribution (legal review item).
- Python (`server/uv.lock`, inventory in `THIRD_PARTY_NOTICES.md`): permissive,
  PSF or MPL-2.0 (`certifi`) only.
- Unresolved: Redis 8 license choice (RSALv2/SSPLv1/AGPLv3) and final notice set.

## Secret check

Full-history scan across all refs (gitleaks/trufflehog not installed on this
host; pattern-based `git log --all -G` scan plus a secret-like filename sweep):
no real secret, no private key, no live token. Only placeholders, test fixtures
and one public `.cer`. Nothing requires rotation. Values were not printed.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {"platform":"Windows","kind":"automated","area":"backend","command":"pwsh -NoProfile -File scripts/test-all.ps1","environment":"Windows 11; Docker Desktop 29.10.1; Compose v5.8.1; DISABLE_TELEMETRY=1","result":"PASS","source":"self-reported","artifact":"529 passed, 2 subtests passed; Total coverage: 94.81% (gate 90%)","reason":""},
    {"platform":"Windows","kind":"automated","area":"integration","command":"docker compose --env-file .env.example -f compose.yaml -f compose.test.yaml config --quiet","environment":"Windows 11; Compose v5.8.1","result":"PASS","source":"self-reported","artifact":"exit 0","reason":""},
    {"platform":"Windows","kind":"automated","area":"backend","command":"uv run --frozen --project server python -c \"import importlib.metadata; m=importlib.metadata.metadata('orbitchat-server'); print(m.get('License-Expression'), m.get_all('Classifier'))\"","environment":"Windows 11; Python 3.12 virtual env","result":"PASS","source":"self-reported","artifact":"AGPL-3.0-only ['License :: OSI Approved :: GNU Affero General Public License v3']","reason":""},
    {"platform":"Windows","kind":"automated","area":"backend","command":"uv run --frozen --project server ruff check server/src infra/network","environment":"Windows 11; ruff from server dev group","result":"PASS","source":"self-reported","artifact":"All checks passed!","reason":""},
    {"platform":"Windows","kind":"automated","area":"client","command":"cargo metadata --locked --manifest-path screenshare/Cargo.toml --format-version 1","environment":"Windows 11; Rust toolchain; offline registry cache","result":"PASS","source":"self-reported","artifact":"804 packages; 0 missing license metadata; Cargo.lock unchanged","reason":""},
    {"platform":"Windows","kind":"automated","area":"client","command":"cargo check --locked --manifest-path screenshare/update-core/Cargo.toml (also update-helper, release-tool)","environment":"Windows 11; MSVC 14.44","result":"PASS","source":"self-reported","artifact":"Finished dev profile for all three manifests","reason":""},
    {"platform":"Windows","kind":"automated","area":"client","command":"cargo check --workspace --locked --manifest-path screenshare/Cargo.toml","environment":"Windows 11; MSVC 14.44","result":"FAIL","source":"self-reported","artifact":"webrtc-sys v0.3.48 build script: cl.exe exit code 2","reason":"Local native WebRTC/C++ toolchain failure in an untouched dependency; manifests were already validated by cargo metadata. Not caused by this change; full client build/test is NOT RUN here (CI covers Windows/Linux headless)."},
    {"platform":"Windows","kind":"automated","area":"client","command":"python screenshare/scripts/test_package_arch.py","environment":"Windows 11; Python 3.13","result":"PASS","source":"self-reported","artifact":"Ran 3 tests: OK","reason":""},
    {"platform":"Windows","kind":"automated","area":"client","command":"python screenshare/scripts/test_flint_arch_branding.py","environment":"Windows 11; Python 3.13","result":"FAIL","source":"self-reported","artifact":"AssertionError: 'pkgrel=21' not found","reason":"Pre-existing failure: also fails with PKGBUILD changes stashed on the untouched baseline (stale test expectation). Not caused by this change."},
    {"platform":"Windows","kind":"automated","area":"client","command":"rustc --edition 2021 --test screenshare/packaging/windows-version-resource.rs && run","environment":"Windows 11","result":"PASS","source":"self-reported","artifact":"test result: ok. 3 passed","reason":""},
    {"platform":"Windows","kind":"automated","area":"backend","command":"node --test .github/scripts/test-evidence.test.mjs .github/scripts/verify-machine-evidence.test.mjs","environment":"Windows 11; Node","result":"PASS","source":"self-reported","artifact":"# pass 32 # fail 0","reason":""},
    {"platform":"Windows","kind":"automated","area":"backend","command":"python -m unittest discover -s scripts/tests","environment":"Windows 11; Python 3.13","result":"PASS","source":"self-reported","artifact":"Ran 4 tests: OK","reason":""},
    {"platform":"Windows","kind":"manual","area":"integration","command":"Git-history secret scan across all refs (pattern-based)","environment":"Windows 11; full clone of all remote branches","result":"PASS","source":"self-reported","artifact":"No real secret found; placeholders/test fixtures/public .cer only","reason":""},
    {"platform":"Linux","kind":"automated","area":"client","command":"CI ScreenShare workflow (headless windows-2022/ubuntu cargo test)","environment":"GitHub Actions","result":"NOT RUN","source":"self-reported","artifact":"none - not run","reason":"No GitHub CLI/credentials on this host; CI runs after the pull request is opened."},
    {"platform":"Linux","kind":"automated","area":"backend","command":"sh scripts/test-all.sh","environment":"Linux with Docker","result":"NOT RUN","source":"self-reported","artifact":"none - not run","reason":"Host is Windows; the identical suite ran via scripts/test-all.ps1 with the same 90% gate."}
  ],
  "limitations": [
    "Full desktop client cargo build/test not run locally (native WebRTC C++ toolchain failure); CI covers it.",
    "Android Gradle build not run on this host.",
    "GitHub CI and the repository description update require access to github.com, unavailable from this environment.",
    "Slint license choice under AGPL-3.0 and the Redis 8 license need a decision/legal review."
  ]
}
```
