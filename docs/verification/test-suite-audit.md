> Historical backend/shared report. Previous client references are retired;
> see [replacement integration](../NEW_CLIENT.md). No acceptance of a new client is established here.

# OrbitChat native test-suite audit — 2026-10-09

Implemented on `chore/native-test-suite-audit` in the isolated `.worktrees/test-suite-audit`.
Starting integration SHA: `1c256583f3c42f19f41f18e06b89e10ae3aae307`.
Original dirty checkout: `fix/stabilization-99-103` / `95a7abc2184f12f6413f8bedc932282295208bba`.
Fetch succeeded; original checkout was 7 commits ahead / 108 integration-only commits behind.
Its modifications and other worktrees/processes were preserved. Final SHA is supplied in task delivery;
this report belongs to that commit. No push, merge, release, branch protection or deployment changed.

## Inventory and changes

| Area | Before | After | Improvement |
|---|---|---|---|
| Source test definitions | 765 | 795 | Additive regressions; no behavioral cases deleted |
| Source suite files | 141 | 148 | Platform/test-runner coverage added |
| Active Electron runtime/test suites/dependencies | 0 on integration | 0 | Already retired before audit |
| Obsolete Electron-only files remaining | 2 | 0 | Unused policy and active legacy test README removed |
| Confirmed duplicate implementations | 0 | 0 | No same-feature unit/integration false positives |
| Repeated backend contract suite | 2 invocations | 1 | Full coverage run retains all six contract cases |
| Preceding redundant Cargo check pass | 1 | 0 | Test compilation + strict all-target Clippy retained |
| Comparable seven-module Python execution | 1.125s median | 0.531s median | 52.8% / 0.594s saved |
| Backend line/branch combined coverage | 97.76615% | 97.76615% | Unchanged; 90% gate preserved |
| Rust/Slint numerical coverage | NOT MEASURED | NOT MEASURED | #125 remains; counts are not coverage |
| Peak working set: owned ~64 MiB digest fixture | 85.45 MiB | 21.71 MiB | 74.6% reduction; streaming checksum only |
| Total comparable full-suite runtime | NOT MEASURED | NOT MEASURED | Cold/warm/concurrent environments differ; no invented total saving |

Definitions are static Python/Rust/Node source functions, not expanded parametrized or child-process counts.
Python benchmark used the same seven original unchanged modules before later additive fixture regressions:
fixture networks, runtime package, package version, dependency audit, private updater guard, signed repack,
actual update rejection. Three trials and all exits are retained. Digest fixture is **not a full application
RAM benchmark**; bytes were 67,108,608 and counters are actual isolated Windows peak working sets.

New Rust regressions: cancelled fixture permit leakage and pin-visibility geometry. No Electron behavior
replacement was needed for the two removed metadata/docs files. Existing native/security coverage remains.

- [Exact per-definition inventory before](test-suite-audit/inventory-before.csv) and [after](test-suite-audit/inventory-after.csv)
- [Machine-readable measurements](test-suite-audit/measurements.json), [execution graph](test-suite-audit/execution-graph.json)
- [Quality scan](test-suite-audit/quality-scan.json), [20 slowest measured backend cases](test-suite-audit/slowest-20-measured.json)

Individual Rust timing is NOT MEASURED. Inventory fields preserve that boundary; suite durations are actual
process results. Source docstrings/names supply concise purposes; source locations retain the detailed oracle.

## Deletion decisions and coverage preservation

| Deleted file | Dependency/use check | Reason and retained coverage |
|---|---|---|
| `.github/scripts/client-evidence-policy.json` | No active caller; native workflow explicitly supplies native-client policy; validator takes explicit policy argument | Retired Electron job policy. Generic evidence-validator tests and native machine gates preserved. |
| `client/tests/e2e/visual/README.md` | Active browser/Electron specs/config/runtime already absent; no native workflow consumes it | Retired renderer instructions. Original screenshot bytes, migration manifests, reference contracts and all historical verification retained. |

`package.json`/locks already contain shared dev tooling, not Electron/React/Vitest/Playwright. Generic Node
service/schema/evidence tests are actively invoked and remain. Installer compatibility detection of old
Electron installations is useful native behavior and was retained. Archived images are never native baselines.

## Execution graph and redundancy decisions

| Caller | Invocation chain | Verification value |
|---|---|---|
| `client.yml/rust-windows` | `verify-windows.ps1 -> native-cargo.ps1 -> verify.py` | native Windows source/SDK quality |
| `client.yml/rust-windows` | `package.py windows -> verify-windows-package.py` | actual portable release bytes + dependencies |
| `client.yml/rust-windows` | `verify-windows-api.ps1 -> verify-windows-api.mjs` | owned Windows runner services + real API/UI/SFU |
| `client.yml/rust-arch` | `run-arch-ci.py -> verify-arch.sh` | owned Arch image + private node volume |
| `verify-arch.sh` | `audit-dependencies.py` | unfiltered RustSec/npm lock audits |
| `verify.py` | `run-rust-tests.py -> cargo test --workspace --no-run --locked --message-format=json` | one compilation/unique artifact collection |
| `run-rust-tests.py` | `unique compiled test executables + cargo test --workspace --doc --locked` | bin one worker; library/integration two; all tests retained |
| `verify.py` | `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings` | strict production/test static analysis |
| `verify.py` | `Node tooling + run-tooling-tests.py + root entry-point probes + sanitizer` | platform-classified tooling; import/failure/isolation evidence |
| `verify.py` | `cargo build --workspace --release --locked -> actual headless CLI probes` | default shipped build and compiled Slint/media behavior |
| `verify-arch.sh` | `cargo test -p orbitchat-update --test arch-native -- --ignored` | real pacman transaction with explicit synthetic fixture packages |
| `verify-arch.sh` | `package.py arch -> pacman install -> installed UI/font/updater/tray/notification/media/software WGPU -> ldd -> pacman remove` | installed package distinct from source/SDK verification |
| `run-arch-ci.py` | `verify-ci-backend.py -> start-test-backend.py -> verify-backend-linux.py` | fresh backend and native acceptance namespace |
| `integration.yml/real-stack-e2e` | `contracts check + cache restore + release build -> verify-ci-backend.py` | independent required service gate; deliberate Arch overlap |
| `verify-backend-linux.py` | `--verify-api -> --verify-live-ui -> verify-owned-media.mjs` | actual HTTP/WebSocket/private bytes/UI/PCM/video and lifecycle |
| `verify-owned-media.mjs` | `cargo test --workspace --all-features owned_livekit -- --ignored --test-threads=1` | two explicit owned-SFU lifecycle tests; token secrets in env only |
| `backend.yml` | `locked static checks + OpenAPI export/diff + locked dependency audit` | host export independent of full behavioral contracts |
| `backend.yml` | `build runtime/test images -> static network pytest -> fresh PG/Redis/MinIO/LiveKit -> migrations -> full pytest --cov-fail-under=90` | contracts included exactly once; fixture boundaries preserved |
| `backend.yml` | `complete migration downgrade/re-upgrade + non-root readonly runtime smoke` | release/runtime validation distinct from unit tests |
| `test-evidence.yml` | `Node evidence-validator tests + PR JSON structure` | self-reported structure never becomes CI authority |
| `client.yml/native-machine-evidence` | `verify-machine-evidence.mjs -> actual current GitHub job/SHA/artifact API` | unchanged platform process/publication gates |
| `scripts/test-all.*` | `fresh backend project + native-quality Compose` | source quality entry point; explicit failure/owned teardown |
| `compose.e2e.yaml/native-quality` | `Node evidence -> cache flock/source namespace -> verify.py` | final source-validity exit is inside machine evidence |
| `run-local-matrix.py` | `windows|arch|integration 1|2 -> wrappers + preserved series manifests` | intentional exact-SHA repeatability; caller/source-scoped caches |

Only the redundant early backend contract invocation was removed. Host export/diff remains a separate
schema invariant; covered container pytest runs every contract case. Windows versus Arch, SDK versus
installed binaries, migration/runtime smoke and signed release acceptance remain complementary.

Arch platform service checks and independent Integration service checks still repeat some Linux behavior;
both are existing independently required gates. Local matrix run 1/2 and its separate integration repeats
are deliberate stability evidence. Node validator runs on Windows, Arch and PR structure jobs are distinct
platform/version/provenance checks. Rust UI parent/child harnesses execute their assertion body once: the
parent validates child exit and the child enables the actual isolated body; they are not duplicate behavior.

## Reliability and resource improvements

- Source checks run native Compose with a fresh backend project and fail-fast subprocess exits.
  Cleanup requires an explicit owned `orbitchat-suite-*` project, retains data by default and excludes native
  caches/evidence even when deleting explicitly selected test data. No broad prune/orphan cleanup is added.
- Cargo compiles test targets once from actual JSON artifacts, executes each unique target once, preserves
  doctests and package working directories. UI binary fixtures use one worker; independent suites use two.
  Spawn/import/protocol/fixture/subtest errors are failed evidence, not stale PASS or empty success.
- Native tooling modules run in one Python process with per-case durations and platform classifications.
  Module/case cwd, environment, argv and script-origin imports are isolated. New tests must be classified.
  Credential-dependent positive signing stays explicit. Linux flock/CAS publication no longer nests Docker.
- Local Windows SDK commands default to the same bounded/nodebug profile as CI, preserving explicit overrides.
  A detected debug-info rebuild was cancelled only in its confirmed audit process tree; its failure is retained.
- Compose Cargo caches retain a whole-run flock and **content/compiler/SDK/profile-scoped target namespace**.
  Identical mtimes cannot accept another worktree's binaries. Nominal success fails if inputs change;
  the evidence wrapper surrounds that final validity result. Different source namespaces intentionally have
  cold target artifacts; downloads remain shared. CI separately restores intermediates to fresh checkouts.
- Integration gained Cargo caching; client caches have exact source keys plus locked-dependency restore keys.
  Existing quality, process, publication and release gates remain. No path filter weakens mandatory checks.
- Current package selection reads and verifies the producer's exact receipt, rejecting stale versions,
  wrong platform, traversal, ambiguity and tampering. Current Arch pkgrel 1 no longer fails an old `*-2` glob.
  Checksum staging streams data. Historical package files are preserved.
- Local Arch source identity is resolved on the host before container launch; a linked worktree cannot require
  guest Git to follow an external Windows `.git` pointer. A separately owned current recipe image avoids
  changing another task's tag. Explicit unused subnets are supported and preserved across RTC repair.
- The cancelled-upload/account-change fixture registers its waiter before announcing it and broadcasts
  release, preventing a cancelled request's stored Notify permit from completing the next request.
- Pin verification now asserts actual visible geometry, exact full timeline/order retention and draft behavior;
  its old last-row assertion contradicted the current native reveal behavior. Production UI behavior is unchanged.

## Test quality review

Python normalized-body scan found zero exact-body duplicates. Five no-direct-assert candidates were reviewed:
runtime payload acceptance, two Windows working-directory probes, reserved-port acceptance and valid permission
bit acceptance. They have meaningful no-exception/helper assertions paired with rejection tests; none is an
always-pass test. Embedded pass/fail fixture scripts in runner regressions are deliberate reporter probes.

Full backend isolation remains per-test table truncation/Redis cleanup; no unsafe fixture widening or xdist
was introduced. No mandatory assertion, ignored prerequisite, auth/permission/private upload, updater,
rollback, realtime, media lifecycle or regression case was removed. Existing short event-pump waits validate
bounded negative behavior; they were not globally shortened to improve numbers.

Security/behavioral coverage retained: auth/session rotation/logout and account epochs; relationship/channel
permissions and subscriptions; reconnect/sequencing/dedup; message/reply/pin operations; private byte/hash/scope
upload/download; schema/Ed25519/rollback/floor/installation locks; actual synthetic SFU PCM/video and cleanup;
compiled Slint callbacks, rendered pixels, keyboard/draft controls and accessible semantics. Hardware, real
screen-reader/IME/Wayland consent and quantitative Rust branch coverage remain separate limitations.

## Slowest measured tests and setup

This ranking is the final successful backend JUnit **whole-case** duration, including fixtures. It is not
a fabricated ranking of unavailable per-case Rust/Windows hardware durations.

| Test | Before corrected baseline (s) | After PASS (s) |
|---|---:|---:|
| `tests.contract.test_contracts::test_source_openapi_is_valid_and_matches_implemented_routes` | 31.452 | 24.844 |
| `tests.integration.test_upload_streaming_api::test_large_upload_above_previous_caps_streams_end_to_end` | 7.813 | 12.997 |
| `tests.integration.test_empty_attachment_migration::test_size_migration_preserves_objects_and_refuses_destructive_downgrade[preserved existing object]` | 11.138 | 10.748 |
| `tests.integration.test_empty_attachment_migration::test_size_migration_preserves_objects_and_refuses_destructive_downgrade[]` | 9.226 | 9.329 |
| `tests.integration.test_realtime::test_typing_authorization_throttle_timeout_presence_and_heartbeat` | 7.542 | 7.322 |
| `tests.integration.test_uploads_api::test_upload_policy_server_verification_and_server_quota` | 12.353 | 7.283 |
| `tests.integration.test_moderation_api::test_timeout_restricts_actions_until_server_time_expiry` | 5.653 | 6.401 |
| `tests.contract.test_contracts::test_operation_ids_are_unique_and_secrets_are_not_response_fields` | 7.260 | 6.260 |
| `tests.integration.test_moderation_api::test_moderation_permission_and_hierarchy_matrix[delete]` | 9.412 | 5.700 |
| `tests.integration.test_moderation_api::test_moderator_message_deletion_is_realtime_scoped_and_audit_safe` | 5.142 | 5.422 |
| `tests.contract.test_contracts::test_json_requests_and_responses_have_examples_and_security_schemes` | 9.722 | 5.294 |
| `tests.integration.test_message_interactions::test_reaction_concurrency_pagination_permissions_and_deleted_message` | 4.988 | 5.206 |
| `tests.integration.test_uploads_api::test_upload_validation_expiry_quota_and_physical_cleanup` | 8.615 | 5.038 |
| `tests.integration.test_messages_api::test_channel_slowmode_bypass_requires_manage_messages_and_survives_reconnect` | 11.146 | 4.859 |
| `tests.integration.test_moderation_api::test_moderation_permission_and_hierarchy_matrix[ban]` | 5.461 | 4.444 |
| `tests.integration.test_realtime::test_multidevice_presence_direct_typing_disconnect_and_idle_timeout` | 4.210 | 4.332 |
| `tests.integration.test_moderation_api::test_moderation_permission_and_hierarchy_matrix[kick]` | 5.290 | 4.242 |
| `tests.integration.test_message_search::test_attachment_only_search_combines_filters_and_preserves_privacy` | 7.227 | 4.024 |
| `tests.integration.test_message_search::test_text_search_is_permission_scoped_and_describes_results` | 16.056 | 3.979 |
| `tests.integration.test_message_pins::test_channel_pins_enforce_permissions_page_safely_and_publish_realtime` | 4.910 | 3.864 |

Most expensive measured operations: cold native dependency/test compilation (initial Cargo reported 9m20s),
Windows full verifier 2389.406s, Arch full verifier 1519.750s (Rust compile/tests 401.516s, Clippy 245.058s,
release compilation/link 824.997s), current Arch image build 186.297s, owned backend warm provisioning 21.224s.
These runs overlapped compilers and use different cache/image conditions; their differences are **not**
attributed to optimization. Remaining bottlenecks are Slint/native linking, actual large-file/codec cases,
cryptographic/API setup, rolling image dependencies and source-scoped cold acceptance targets.

Backend final: 338 passed in 431.15s; corrected contended baseline: 337 passed/1 transient Redis failure in
660.32s. Combined coverage stayed exactly 97.76614756190962%. Docker sample peaks/cpu are in measurements;
0B disk counters were unavailable, not evidence of zero I/O. No total CPU/RAM improvement is asserted.

## Changed files

The following exact candidate file list includes test inventory/report artifacts. Reasons for significant
changes are above; no server production code, UI feature implementation, contracts schema, release signer
workflow or branch protection was modified. Generated client OpenAPI types were stale against the unchanged
canonical schema and were regenerated with the existing pinned generator.

```text
D	.github/scripts/client-evidence-policy.json
M	.github/workflows/backend.yml
M	.github/workflows/client.yml
M	.github/workflows/integration.yml
M	README.md
M	client/PLATFORM_TESTING.md
M	client/contracts/generated/openapi.ts
M	client/native/rust/headless.rs
M	client/native/rust/media_session_tests.rs
M	client/native/scripts/fixture_networks.py
M	client/native/scripts/native-cargo.ps1
A	client/native/scripts/package_receipt.py
M	client/native/scripts/prepare-ci-artifact.py
M	client/native/scripts/run-arch-ci.py
M	client/native/scripts/run-local-matrix.py
A	client/native/scripts/run-rust-tests.py
A	client/native/scripts/run-tooling-tests.py
A	client/native/scripts/run-with-cargo-cache.py
M	client/native/scripts/start-test-backend.py
A	client/native/scripts/test_cargo_cache.py
M	client/native/scripts/test_fixture_networks.py
M	client/native/scripts/test_manifest_refresh.py
A	client/native/scripts/test_package_receipt.py
A	client/native/scripts/test_rust_runner.py
A	client/native/scripts/test_tooling_runner.py
A	client/native/scripts/test_windows_cargo_profile.py
M	client/native/scripts/verify-ci-backend.py
M	client/native/scripts/verify.py
M	client/native/tests/workflow-contract.test.mjs
D	client/tests/e2e/visual/README.md
M	compose.e2e.yaml
M	docs/BUILDING.md
M	docs/DEVELOPMENT.md
M	docs/MANUAL_RELEASE_CHECKLIST.md
M	docs/MEDIA_ARCHITECTURE.md
M	docs/coordination/backend.md
M	docs/coordination/client.md
A	docs/coordination/test-suite-audit-plan.md
A	docs/verification/test-suite-audit.md
A	docs/verification/test-suite-audit/execution-graph.json
A	docs/verification/test-suite-audit/inventory-after.csv
A	docs/verification/test-suite-audit/inventory-after.json
A	docs/verification/test-suite-audit/inventory-before.csv
A	docs/verification/test-suite-audit/inventory-before.json
A	docs/verification/test-suite-audit/measurements.json
A	docs/verification/test-suite-audit/quality-scan.json
A	docs/verification/test-suite-audit/slowest-20-measured.json
M	scripts/clean-test-env.ps1
M	scripts/clean-test-env.sh
M	scripts/test-all.ps1
M	scripts/test-all.sh
A	scripts/tests/test_test_all.py
```

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "python client/native/scripts/run-arch-ci.py",
      "environment": "Fresh current-recipe owned Arch image; isolated caches/fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/test-audit/arch-platform-complete-final.json",
      "reason": "Complete current-source native tests, release/installed package, pacman rollback and actual API/UI/SFU; 342.453 seconds warm"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "native-cargo.ps1 -> python scripts/verify.py",
      "environment": "Windows Rust/MSVC SDK, nodebug, two build jobs",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/test-audit/windows-verifier-complete-final.json",
      "reason": "Final source: 18 checks, all exits 0; 252.234 seconds warm"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "alembic upgrade head; alembic check; alembic downgrade base; alembic upgrade head; alembic check",
      "environment": "Owned PostgreSQL and locked backend test image",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/test-audit/migrations-empty-roundtrip.json",
      "reason": "New audit_empty_schema_20261009 database; original fixture data retained; complete downgrade and upgrade"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "pytest -q -W error -p no:cacheprovider --durations=20 --junitxml=/reports/after-backend-junit.xml --cov=orbitchat --cov-branch --cov-report=term --cov-report=xml:/reports/after-backend-coverage.xml --cov-report=json:/reports/after-backend-coverage.json --cov-fail-under=90",
      "environment": "Docker Desktop Linux, locked Python 3.12.13 test image; own PG/Redis/MinIO/LiveKit fixture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/test-audit/after-backend.json",
      "reason": "338 passed, zero skipped; owned API stopped to avoid competing publisher"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker run --rm --network none orbitchat-test-audit:backend sh -ec 'ruff format --check . && ruff check . && pyright'",
      "environment": "Locked backend Docker test image",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/test-audit/backend-static.json",
      "reason": "161 formatted files; lint/strict types zero errors"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "docker run --rm --network none --mount SOURCE:/workspace:ro -w /workspace/infra/network orbitchat-test-audit:backend pytest -q -W error -p no:cacheprovider",
      "environment": "Docker Linux, locked backend tooling",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/test-audit/network-tests.json",
      "reason": "42 passed; static host fixtures, not live router/firewall acceptance"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "python scripts/verify.py --output artifacts/test-audit/linux-full-verification-final.json",
      "environment": "Owned Arch Docker, Rust 1.99, Python 3.14, nodebug, two build jobs",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/test-audit/linux-verifier-final.json",
      "reason": "17 actual subprocess checks exited 0; tests/Clippy/release/native probes"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "native-cargo.ps1 -CommandArguments C:/Python312/python.exe scripts/verify.py --output artifacts/test-audit/windows-full-verification.json",
      "environment": "Windows local Rust/MSVC, private verified GStreamer SDK, Python 3.12",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/test-audit/windows-full-verifier.json",
      "reason": "18 actual subprocess checks exited 0; compiled Rust/Slint + SDK tests"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "python scripts/package.py windows; python scripts/verify-windows-package.py",
      "environment": "Windows, owned extracted temporary install, fixture trust, unsigned",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/test-audit/windows-portable-final.json",
      "reason": "Current portable bytes; DLL/CRC/inventory and actual headless startup/UI/media with SDK removed from PATH"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "release/orbitchat.exe --verify-api OWNED_CONFIG; node scripts/verify-owned-media.mjs OWNED_LOOPBACK_SFU",
      "environment": "Windows release executable, owned Docker fixture, private host RTC binding",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/test-audit/windows-api-media-profiles-fixed.json",
      "reason": "Docker-owned backend; synthetic PCM/video; no host backend services or hardware"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "release/orbitchat.exe --verify-live-ui OWNED_CONFIG; node scripts/verify-owned-media.mjs OWNED_LOOPBACK_SFU",
      "environment": "Windows release, same controlled Docker services",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/test-audit/windows-live-ui-final.json",
      "reason": "Corrected visible pin geometry/history retention + owned lifecycle tests"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "python client/native/scripts/verify-ci-backend.py --image orbitchat-slint-arch-audit-20261009 --network-subnet 10.253.82.0/24",
      "environment": "Owned Arch Docker namespace + fresh backend",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/test-audit/arch-real-api-media-final.json",
      "reason": "Real API/WS/private media, compiled Slint UI, owned SFU lifecycle; current image"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "python scripts/tests/test_test_all.py; python client/native/scripts/test_rust_runner.py; python client/native/scripts/test_windows_cargo_profile.py; python client/native/scripts/test_fixture_networks.py",
      "environment": "Windows headless Python 3.12; fake Docker probes",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Local runner logs and reviewer tool output",
      "reason": "Failure/cleanup, real missing executable/protocol, overrides and subnet preservation"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "python scripts/test_cargo_cache.py",
      "environment": "Owned Linux guest; fake compiler for evidence probe only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Captured local Docker process output",
      "reason": "Four tests: lock/failure, mtime-independent content identity, outer evidence source-change failure"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "node --test .github/scripts/test-evidence.test.mjs .github/scripts/verify-machine-evidence.test.mjs client/native/tests/workflow-contract.test.mjs client/native/tests/theme-contract.test.mjs client/scripts/windows-services.test.mjs client/native/scripts/windows-signing-contract.test.mjs",
      "environment": "Windows Node 22.16; no browser",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/native/artifacts/test-audit/final-node-2.json",
      "reason": "56 collected Node cases; latest workflow contract checked separately after changes"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "actionlint 1.7.7; docker compose --env-file .env.example -f compose.yaml -f compose.test.yaml config --quiet; docker compose --env-file .env.example -f compose.e2e.yaml config --quiet",
      "environment": "Linux actionlint container + Windows Docker CLI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Captured local tool process exits",
      "reason": "Shellcheck warnings fixed; YAML and current native service configuration valid"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cargo test --workspace --locked --no-default-features -- --test-threads=1",
      "environment": "Windows, isolated nodebug target",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client/native/artifacts/test-audit/windows-rust-core.json",
      "reason": "Pre-existing non-shipped feature configuration: missing desktop test helpers/presentation and SVG loader. Default shipped features pass; no unrelated production fix"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "Initial full pytest with competing API publisher; corrected baseline under heavy parallel compilation",
      "environment": "Owned Docker fixture; failures retained",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "before-backend.json / before-backend-isolated.json",
      "reason": "Initial 3 outbox/maintenance failures were fixture contamination; corrected run hit a transient Redis rate-limiter timeout. Final same assertions passed all 338"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "Original parallel native verify.py; two-worker-all-binaries attempt",
      "environment": "Owned Arch; failures retained",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "linux-full-verifier.json / linux-full-verifier-retry.json / native-after-partitioned.json",
      "reason": "Playback timing and cancelled Notify permit race; recorded, reproduced, fixed without removing assertions"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "python client/native/scripts/run-arch-ci.py (prior existing image; then rebuilt recipe)",
      "environment": "Owned containers, historical failures retained",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "arch-platform-final.json / arch-platform-retry.json / arch-platform-current-image.json",
      "reason": "Missing guest git/local SHA; stale pacman mirror runtime dependency; obsolete last-row pin assertion. Installed platform checks passed with fresh image; corrected independent API/UI/SFU run passed"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "Initial Docker RTC loopback fixture; local owned-media cargo without verification-profile defaults",
      "environment": "Windows + owned Docker fixture",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "windows-real-api-media-retry.json / windows-api-media-independent.json",
      "reason": "Loopback ICE not reachable from Windows; fixed own RTC address/subnet. Redundant debug-info SDK compile cancelled only in verified audit descendant process tree, then rerun with shared profile passed"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "python scripts/test_installer_signing.py; actual signed N->N+1 private/public release acceptance",
      "environment": "Windows release credential boundary",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none \u2014 not run",
      "reason": "Requires explicit operator signing/trust material; no production PFX/keys or certificate-store changes authorized"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "Physical camera/microphone/GPU/Wayland consent and real screen reader acceptance",
      "environment": "Windows/Linux hardware unavailable/not accessed",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none \u2014 not run",
      "reason": "Synthetic/offscreen/protocol fixtures do not establish physical hardware acceptance"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "Hosted GitHub Actions runs and branch protection changes",
      "environment": "GitHub CI not used",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none \u2014 not run",
      "reason": "No push/dispatch/policy mutation; local workflow proof is not CI execution"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "Initial python -m compileall on read-only /workspace mount",
      "environment": "Owned no-network backend test container",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "Captured local process output",
      "reason": "Python bytecode attempted writes on read-only source; rerun with -X pycache_prefix=/tmp/orbitchat-audit-pycache passed"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "Initial direct run-tooling-tests.py without CARGO_TARGET_DIR",
      "environment": "Local headless Python; no credentials used",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client/native/artifacts/test-audit/final-windows-tooling.json",
      "reason": "Three Windows signing-negative probes correctly rejected missing built helper; rerun against actual owned target passed"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "Test-first runner, cache, cleanup, fixture and workflow regressions before implementation",
      "environment": "Owned synthetic/unit probes; not acceptance failures",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "Retained local *red.log / process tool output",
      "reason": "Expected RED: missing reporter APIs, source isolation/import/subtest failures, cache identity, obsolete cleanup/runners, Notify permit leakage. Corresponding GREEN reruns recorded"
    }
  ],
  "limitations": [
    "Rust numerical line/branch coverage NOT MEASURED: cargo-llvm-cov/pinned branch instrumentation unavailable; #125 remains explicit. No 85% claim or removed coverage gate.",
    "Historical VAD/sensitivity, detailed RTC statistics and notification-content preview remain deferred #122/#123/#124; this audit does not claim implementing those product features.",
    "Before/after full end-to-end time is not comparable: different cold/warm profiles, rolling Arch images and concurrent compilers. Only restricted Python and owned digest fixture reductions are attributed.",
    "Actual Windows API validation used a Docker fixture instead of the canonical host-service wrapper, consistent with no host backend services. No CI gate PASS is inferred.",
    "Original generic test-all is validated by real fake-Docker subprocess probes and Compose configuration; a new complete Compose run was not duplicated in exhausted default Docker address pools.",
    "Portable checks remove SDK from PATH but share Windows OS CRT/services; an independently clean physical Windows host was not validated.",
    "Current Arch image built separately; other image tags, running user containers/worktrees and historical volumes/logs are preserved.",
    "Compilation and linking are measured together; absolute whole-suite peak RAM/CPU/disk/cache hit rates and Rust per-case timing are NOT MEASURED. Docker sampled test-container counters are limited."
  ]
}
```
