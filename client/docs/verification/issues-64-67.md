# Issues #64-#67 Acceptance and Test Evidence

## Acceptance

- #64: the existing `MediaDiagnostics` subsystem now maps selected-pair RTT, per-direction jitter/loss, audio/video codecs, bitrate deltas, video resolution/FPS, and privacy-safe transport data. Unknown values remain unavailable rather than zero. Diagnostics poll every 1.5 seconds only while the panel is mounted and a call is active; reads do not overlap and driver reads stop at disconnect.
- #65: categories use the existing `Channel` entity (`kind=category`), `category_id`, and global `position`. Create/rename/delete use existing channel APIs and server `MANAGE_CHANNELS`; deleting a category preserves children as uncategorized. Collapse is local UI state; realtime uses existing channel events.
- #66: global unique per-server positions order categories and channels. A move sends category and position in one PATCH. The server serializes ordering mutations on the parent server row and refreshes the target row after lock acquisition. The sidebar has native drag/drop and keyboard move buttons/category selection; it waits for canonical refresh and does not retain optimistic order after errors.
- #67: OpenAPI `0.8.0` exposes `manage_roles`; current server-member mappings retain `role_ids`. One shared `contracts/permissions.json` registry generates typed client bits and is contract-tested against backend `Permission`/`ALL_PERMISSIONS`. The editor drafts then saves exact masks, preserves unknown bits in the client draft, marks high-impact permissions with text, describes Administrator bypass, and keeps managed/out-of-hierarchy roles read-only. Server authorization remains final; existing `role.updated` drives refresh.

## Test Evidence

All entries below are local self-reported process results, not GitHub Actions provenance. Windows commands ran in PowerShell on Node 22.16.0. Linux entries ran inside isolated Docker Linux containers started from the Windows host. No host GUI, camera, microphone, screen, audio, native notification, or network-impairment tool was accessed.

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "$env:DISABLE_TELEMETRY='1'; Push-Location client; npm run test:release; $exit=$LASTEXITCODE; Pop-Location; exit $exit",
      "environment": "Windows PowerShell; Node 22.16.0; initial release gate before the remaining RTCStats branch cases were added",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "local console output",
      "reason": "The initial run reached 84.02% branch coverage, below the required 85%; focused synthetic RTCStats tests were added and the final rerun passed at 85.12%"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "$env:DISABLE_TELEMETRY='1'; Push-Location client; npm run test:release; $exit=$LASTEXITCODE; Pop-Location; exit $exit",
      "environment": "Windows PowerShell; Node 22.16.0; local client dependencies",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local console output; client/artifacts/coverage/ (ignored)",
      "reason": "48 test files, 460 tests passed; statements 91.17%, branches 85.12%, functions 91.34%, lines 94.40%; contracts, format, lint, and typecheck passed"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "$env:CI='1'; $env:ELECTRON_TEST_MODE='1'; $env:PLAYWRIGHT_HTML_OPEN='never'; Push-Location client; npm run test:e2e:renderer; $exit=$LASTEXITCODE; Pop-Location; exit $exit",
      "environment": "Windows PowerShell; headless Playwright Chromium; mock transport",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/artifacts/renderer-e2e/ (ignored)",
      "reason": "5 renderer E2E tests passed"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "$env:CI='1'; $env:ELECTRON_TEST_MODE='1'; $env:PLAYWRIGHT_HTML_OPEN='never'; Push-Location client; npm run test:e2e:electron; $exit=$LASTEXITCODE; Pop-Location; exit $exit",
      "environment": "Windows PowerShell; hidden Electron; deterministic native adapters",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local Electron Playwright output; generated artifacts ignored",
      "reason": "2 passed, 1 skipped; the native D-Bus notification test requires the isolated Linux notification image"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "Push-Location client; npm run build; $exit=$LASTEXITCODE; Pop-Location; exit $exit",
      "environment": "Windows PowerShell; Node 22.16.0; production renderer/Electron compiler only; application not launched",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/dist/ (ignored build output)",
      "reason": "Production renderer, Electron main, and preload bundles built successfully; Vite emitted its existing 507.94 kB lazy LiveKit chunk advisory"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker compose -p orbitchat-issues-64-67 -f compose.test.yaml --profile test run --build --rm backend-test sh -ec 'ruff format --check --no-cache . && ruff check --no-cache . && pyright && alembic check && pytest -q -W error -p no:cacheprovider --cov=orbitchat --cov-branch --cov-report=term --cov-fail-under=90'",
      "environment": "Docker Desktop Linux containers on Windows; PostgreSQL, Redis, MinIO, LiveKit; DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local Docker console output",
      "reason": "146 files formatted; Ruff clean; Pyright 0 errors/warnings/informationals; Alembic reported no new operations; 246 tests passed; branch-aware coverage 98.84%"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker compose -p orbitchat-issues-64-67 -f compose.test.yaml --profile test run --rm backend-test alembic check",
      "environment": "Docker Desktop Linux container with isolated PostgreSQL test service",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local Docker console output",
      "reason": "No new upgrade operations detected; this batch added no migration"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "$env:ORBITCHAT_E2E_SUITE='integration'; $env:ORBITCHAT_VISUAL_PLATFORM='linux'; Push-Location client; node scripts/run-visual-stack.mjs; $exit=$LASTEXITCODE; Pop-Location; exit $exit",
      "environment": "Isolated Docker Linux stack; PostgreSQL, Redis, MinIO, LiveKit; headless Chromium/Xvfb; synthetic accounts/media; DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/artifacts/visual-stack/<run-id>/public/integration-e2e/ (ignored local artifacts)",
      "reason": "9 integration E2E tests passed, including two-client category CRUD/order, unauthorized channel-move 403 with canonical order preserved, role.updated synchronization, and manage_roles revocation"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "$env:DISABLE_TELEMETRY = '1'; Push-Location client; .\\node_modules\\.bin\\vitest.cmd run tests/unit/rtc-stats.test.ts tests/unit/microphone-driver.test.ts tests/components/media-diagnostics.test.tsx --reporter=dot; $exit=$LASTEXITCODE; Pop-Location; exit $exit",
      "environment": "Windows PowerShell; local Vitest/jsdom with synthetic RTCStats fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local console output",
      "reason": "40 tests passed across mapping, LiveKit driver, active-call polling, overlap prevention, cleanup, and unknown-versus-zero rendering"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker compose -p orbitchat-issues-64-67 -f compose.test.yaml --profile test run --build --rm backend-test sh -ec 'ruff format --check --no-cache . && ruff check --no-cache . && pyright && pytest -q -W error -p no:cacheprovider --cov=orbitchat --cov-branch --cov-report=term --cov-fail-under=90'",
      "environment": "Docker Desktop Linux containers on Windows; first full gate after adding the manage_roles capability field",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "local Docker console output",
      "reason": "The existing test_capabilities_match_enforced_permissions expectation lacked manage_roles; that expected contract was updated and the final identical gate passed"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker compose -p orbitchat-issues-64-67 -f compose.test.yaml --profile test run --build --rm backend-test pytest -q -W error tests/integration/test_communities_api.py::test_category_delete_uncategorizes_children_and_requires_manage_channels tests/integration/test_communities_api.py::test_channel_order_lock_serializes_concurrent_moves",
      "environment": "Docker Desktop Linux; initial PostgreSQL concurrency regression run",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "local Docker console output",
      "reason": "The first concurrent reorder hit the unique (server_id, position) constraint; ordering was serialized on CommunityServer and the locked Channel identity was refreshed, after which both targeted tests passed"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker compose -p orbitchat-issues-64-67 -f compose.test.yaml --profile test run --build --rm backend-test pytest -q -W error tests/integration/test_communities_api.py::test_channel_order_lock_serializes_concurrent_moves",
      "environment": "Docker Desktop Linux; real isolated PostgreSQL with concurrent independent HTTP requests",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local Docker console output",
      "reason": "Concurrent channel/category moves preserve unique dense global positions and canonical category membership"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker compose -p orbitchat-issues-64-67 -f compose.test.yaml --profile test run --build --rm backend-test pytest -q -W error tests/contract/test_contracts.py::test_shared_role_permission_contract_matches_backend_bits",
      "environment": "Docker Desktop Linux backend test image; shared contracts mount read-only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local Docker console output",
      "reason": "All 15 shared permission bit values equal backend Permission members, are unique, and sum to ALL_PERMISSIONS"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker compose -p orbitchat-issues-64-67 -f compose.test.yaml --profile test run --build --rm backend-test pytest -q -W error tests/integration/test_communities_api.py::test_category_delete_uncategorizes_children_and_requires_manage_channels",
      "environment": "Docker Desktop Linux; isolated PostgreSQL backend test stack",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local Docker console output",
      "reason": "The focused category authorization regression passed, covering member create denial, cross-server rename/delete 404 with server_not_found, and an unchanged foreign category"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "git diff --no-ext-diff --unified=0 plus untracked task files (excluding .tmp/.vscode) piped to docker run --rm --pull=never --network=none --read-only -i zricethezav/gitleaks:v8.24.2 stdin --redact --no-banner",
      "environment": "Windows PowerShell host; cached Linux Gitleaks 8.24.2 container; network disabled and filesystem read-only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local console output",
      "reason": "0 leaks found across 187,464 bytes of tracked diff and new task files"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "backend",
      "command": "Native Windows backend Ruff/Pyright/pytest/migration gate",
      "environment": "Windows host; no native Windows backend dependency environment",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none — not run",
      "reason": "Repository backend gate is Docker-first and ran in Linux containers; no native Windows backend environment was available"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "Native host camera/microphone/screen/audio/network impairment acceptance",
      "environment": "Windows host; host GUI and physical media access prohibited by repository policy",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none — not run",
      "reason": "Diagnostics mapping and lifecycle used synthetic RTCStats and deterministic calls; no physical devices or host network impairment were accessed"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "GitHub Actions workflow/check execution",
      "environment": "GitHub Actions for socir9/OrbitChat; check once after the feature branch push",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "pending PR/check URL",
      "reason": "The repository has a known Actions budget/quota blocker; classify from the single post-push check without rerunning if jobs start zero steps"
    }
  ],
  "limitations": [
    "No real external LiveKit/TURN/NAT network impairment run; RTC fields, unknown states, bitrate deltas, transport privacy, and active-panel polling use synthetic stats and deterministic drivers.",
    "No native Windows backend test, Linux host GUI, screen reader, camera, microphone, screen capture, or physical media device acceptance.",
    "GitHub Actions classification and PR/merge/post-merge SHA evidence are pending delivery steps."
  ]
}
```

## Security and remaining risks

- RTC transport output contains only protocol and direct/relay classification; no candidate addresses, ports, SDP, or ICE credentials are serialized to UI.
- Channel mutation authorization stays in `ChannelService`; role assignment/edit authorization stays in `RoleService`; UI visibility is only a hint.
- Concurrent global channel ordering is serialized on the parent server row and tested against the unique dense-position invariant.
- Permission bits are generated from the shared registry, checked against backend values, and saved without client-side reinterpretation.

## Delivery status

- Base `origin/integration`: `8049e3fd6029001a71258a28587e403321e3d326`.
- OpenAPI: `0.8.0`; generated renderer bindings current.
- Branch: `feat/issues-64-67`.
- PR: pending.
- GitHub CI: pending one post-push check; do not rerun if Actions budget/quota prevents jobs from starting.
- Merge SHA and issue closure: pending post-merge verification.
