# Integrate verified desktop testing for #15, #16, #17 and #18

## 2026-09-26 follow-up

- The negative visual run (`ORBITCHAT_VISUAL_NEGATIVE=1`) now also checks the `settings-avatar` checkpoint against three injected defects: missing CSS (all stylesheets disabled), a broken layout (account card displaced) and an incorrect avatar (inverted image). Each defect must fail the checkpoint. The baseline is not modified, and the restored comparison must pass. Evidence file: `negative-settings-visual-evidence.json`.
- Fix: the native Windows service harness now runs `uv sync --no-editable` with `--reinstall-package orbitchat-server`. Without it, uv reused a stale local wheel whose readiness check still expected migration 0004. The API returned `migration_required` and the run timed out.
- Local results:
  - `ORBITCHAT_VISUAL_PLATFORM=linux ORBITCHAT_VISUAL_NEGATIVE=1 node client/scripts/run-visual-stack.mjs --project=dark-desktop` (Docker Linux): PASS, 1 passed, exit 0.
  - Native Windows (hidden Electron): PASS, 1 passed, exit 0.
  - `node --test client/scripts/windows-services.test.mjs client/scripts/workflow-contract.test.mjs client/scripts/render-profile.test.mjs`: 22 passed.
- CI: BLOCKED. GitHub Actions jobs do not start because of the account's Actions budget limit. Required status checks cannot be configured: branch protection returns 403 on this private repository's plan (#17).

The integration branch previously lacked the verified two-account graphical tests,
machine-evidence validation and independent platform/environment jobs. This change
adds that implementation and the production dependencies exercised by the scenario:
registration/realtime recovery, server capabilities/invitations, direct-call
signaling, avatar upload/profile propagation, overlays and media diagnostics.

Target: **integration**. Previous integration HEAD: 1fd8f51656694f915426ea0a0157ac98be4b78bb.
Verified source: agent/client at9a1a3bf plus its preserved, verified uncommitted
implementation. This is a selective file transfer, not a branch-history merge.
The final commit has only the prior integration commit as its parent. No changes
are promoted to main.

## Scope and preservation

The185 explicitly selected source/test/workflow/configuration/documentation files
are listed below. The dependency files reproduce the verified registration→friend
request→DM→avatar→community/invitation→call/media→reconnect workflow against real
services; regression tests and schemas accompany them.

Excluded: old milestone reports for #7–#15, unrelated coordination history, the old
local validator-result JSON, all execution logs/artifact directories, dependency
caches, Graphify/Serena metadata and local environment files. Only the already
versioned54 visual baseline PNGs are included.

No code conflicts occurred: integration was an ancestor of the verified source.
The pre-existing AGENTS.md local @RTK.md instruction was retained while adding the
test-evidence section. Only the test-evidence section is staged; @RTK.md remains
local. Existing .gitignore changes and .worktrees/ are neither discarded nor
included in this commit. No stash/reset/clean was used.

All354 tracked non-Markdown runtime/test/config files under
client/server/contracts/infra/.github compare byte-for-byte with the verified
source, as do the selected new helpers. The explicit transfer was checked against
saved source hashes. Documentation-only adjustments point to this tracked report
and correct the external workflow label to "Test evidence structure".

Local review artifacts are under artifacts/integration-issues-15-18, uncommitted:
pre-edit backups, explicit transfer plan, source snapshot, byte-identity inventory
and actual test logs. The source worktree was not changed or removed.

## Verified behavior and retained runtime evidence

- Negative visual probe requires the unchanged baseline assertion to reject an
  intentional hidden dialog, then pass after restoration. No CSP/tolerance/baseline
  weakening. All54 baseline hashes remained unchanged.
- Deterministic microphone checks actual remote WebRTC/LiveKit packets, bytes,
  nonconcealed samples and energy before/after mute/unmute. Track/device existence
  alone cannot pass. Physical host devices are not accessed.
- Packaged Linux software rendering/input uses actual ASAR, X11 keyboard, mouse,
  focus, resize, screenshots and runtime GPU-disabled diagnostics.
- Actual AppImage/deb builds, packaged startups, deb install/uninstall and absence
  checks passed; the LF lifecycle helper has a regression assertion.
- PR Markdown remains self-reported. Separate gates use wrapper manifests plus
  run/job/artifact API identity, SHA/platform/command policy. Missing provenance
  cannot be replaced by a PR PASS.
- Independent platform jobs/artifacts and readiness gates are present; actual
  remote execution/enforcement and a genuine GPU run are not claimed.

Retained evidence, not rerun by this integration task: Windows and actual Debian
Linux release suites152/152 each; Linux visual projectce2e8c6ea0 and Windows
project705dbd9f78 each3/3;12 decoded recordings; Linux package lifecycle PASS;
seven failed/successful namespaces independently resource-empty. Full commands
and limits remain in
I:/OrbitChat-client/client/artifacts/resume-verification/REPORT.md.
Source identity ties those results to the implementation now on integration.
Local artifacts are not distributed CI artifacts or required statuses.

## Focused verification on integration

Fresh executions all exited0: Windows44 evidence/render/workflow tests; actual
Linux44 corresponding tests using integration files mounted read-only; Windows12
component tests; both TypeScript projects; generated-contract check; actionlint;
git diff --check.

Exact component tests include:
- server management > creates both channel kinds, shows immediate state, and revokes an invitation
- authenticated workspace components > shows generic login failure and supports valid registration

The44 cases include:
- bare PASS and invented CI URL cannot establish automated evidence
- nonexistent run/API denial fails closed
- wrong commit SHA cannot satisfy platform gate
- another platform cannot satisfy platform gate
- manual claims remain self-reported and cannot enter machine verification
- genuine wrapper execution accepted against matching API fixture; this is NOT a live CI run
- independent platform commands manifests artifacts and API gates match reviewed policy
- installer jobs consume platform packages and exercise existing production startup
- GPU gate rejects software fallback, missing diagnostics and vendor-only claims

Graphify confirmed only the extracted local verifyMicrophone→requireAudioFlow call.
Complete environment/process/realtime paths remain NOT VERIFIED BY GRAPHIFY.
Serena/source inspection confirmed production API/media/avatar dependencies;
source inspection is not relabeled as graph or runtime verification.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "rtk C:/Users/scr/AppData/Local/npm-cache/_npx/d295cebdb7c54afe/node_modules/node/bin/node.exe --test .github/scripts/test-evidence.test.mjs .github/scripts/verify-machine-evidence.test.mjs client/scripts/render-profile.test.mjs client/scripts/workflow-contract.test.mjs",
      "environment": "Native Windows x64; explicit Node22.23.1; cwd I:/orbi chat;44 tests; GitHub/GPU fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/integration-issues-15-18/focused-windows.log (local, uncommitted)"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "rtk docker run --rm --mount 'type=bind,source=I:/orbi chat/.github,target=/.github,readonly' --mount 'type=bind,source=I:/orbi chat/client/scripts,target=/app/scripts,readonly' --mount 'type=bind,source=I:/orbi chat/client/package.json,target=/app/package.json,readonly' --entrypoint node orbitchat-resume-package:9a1a3bf --test /.github/scripts/test-evidence.test.mjs /.github/scripts/verify-machine-evidence.test.mjs scripts/render-profile.test.mjs scripts/workflow-contract.test.mjs",
      "environment": "Actual Debian13.5 Linux Docker container, Node22.23.1, x64; integration files mounted read-only;44 tests; API/GPU fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/integration-issues-15-18/focused-linux.log (local, uncommitted)"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "rtk C:/Users/scr/AppData/Local/npm-cache/_npx/d295cebdb7c54afe/node_modules/node/bin/node.exe node_modules/vitest/vitest.mjs run tests/components/server-management.test.tsx tests/components/workspace-flows.test.tsx",
      "environment": "Native Windows x64, Node22.23.1; cwd I:/orbi chat/client; Vitest/jsdom;12 tests",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/integration-issues-15-18/components-windows.log (local, uncommitted)"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "rtk C:/Users/scr/AppData/Local/npm-cache/_npx/d295cebdb7c54afe/node_modules/node/bin/node.exe client/node_modules/typescript/bin/tsc -p client/tsconfig.json --noEmit",
      "environment": "Native Windows Node22.23.1; integrated TypeScript sources",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Tool command exit0; no separate log file"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "rtk C:/Users/scr/AppData/Local/npm-cache/_npx/d295cebdb7c54afe/node_modules/node/bin/node.exe client/node_modules/typescript/bin/tsc -p client/tsconfig.electron.json --noEmit",
      "environment": "Native Windows Node22.23.1; integrated TypeScript sources",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Tool command exit0; no separate log file"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "rtk C:/Users/scr/AppData/Local/npm-cache/_npx/d295cebdb7c54afe/node_modules/node/bin/node.exe client/scripts/generate-contracts.mjs --check",
      "environment": "Native Windows Node22.23.1; actual integration contracts; openapi-typescript7.13.0",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Tool output: Generated contracts are current; exit0"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "rtk E:/Temp/orbit-actionlint/actionlint.exe .github/workflows/client.yml .github/workflows/test-evidence.yml",
      "environment": "Native Windows; integrated workflow static validation",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Tool exit0; no separate artifact"
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "integration",
      "command": "rtk git diff --check",
      "environment": "Native Windows git; actual integration working tree",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Tool exit0; transfer plan/identity retained locally"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "Client workflow on the final integration commit",
      "environment": "GitHub Actions and required-check enforcement",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none \u2014 final commit has not been pushed",
      "reason": "No push authorized; live CI and required-check enforcement remain external blockers"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "Client workflow on the final integration commit",
      "environment": "GitHub Actions and required-check enforcement",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none \u2014 final commit has not been pushed",
      "reason": "No push authorized; live CI and required-check enforcement remain external blockers"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "ORBITCHAT_RENDER_PROFILE=gpu ORBITCHAT_GPU_DEVICE=/dev/dri/renderD128 node client/scripts/run-visual-stack.mjs",
      "environment": "Actual GPU-capable runner required",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "Prior actual render-node request failed; no new GPU execution claimed",
      "reason": "Supported GPU render node unavailable; software fixtures are not GPU execution"
    }
  ],
  "limitations": [
    "Every entry is SELF-REPORTED. Local execution/fixture tests do not constitute GitHub machine verification.",
    "No real GitHub Actions runs or required-status enforcement verified. No push, main merge or repository-setting mutation.",
    "Actual GPU execution remains BLOCKED.",
    "Expensive Windows/Linux release, graphical/media and Linux package lifecycle results are retained only because integrated executable/test/config sources match the verified working tree. They were not newly executed by this integration task.",
    "Dependency installation used host Node24.19.0/npm11.17.0 and emitted an engine warning; focused Windows tests explicitly ran Node22.23.1. No optional install-script policy was bypassed.",
    "Existing .gitignore and AGENTS.md local edits plus .worktrees/ remain intentionally uncommitted."
  ]
}
```

## Final issue statuses

| Issue | Status | Remaining external requirements |
|---|---|---|
| #15 | PARTIAL | Actual visual CI execution |
| #16 | PARTIAL | Live machine-evidence CI and enforcement |
| #17 | PARTIAL / BLOCKED externally | Independent real Actions runs, artifacts and required checks |
| #18 | PARTIAL | Actual GPU-capable execution; software verification is not GPU proof |

CI EXECUTION BLOCKED: COMMIT NOT PRESENT ON REMOTE.
No push, main merge or GitHub repository-setting change was performed.

## Files added or modified

| Change | File |
|---|---|
| Modified | .github/pull_request_template.md |
| Added | .github/scripts/client-evidence-policy.json |
| Added | .github/scripts/test-evidence.mjs |
| Added | .github/scripts/test-evidence.test.mjs |
| Added | .github/scripts/verify-machine-evidence.mjs |
| Added | .github/scripts/verify-machine-evidence.test.mjs |
| Modified | .github/workflows/client.yml |
| Added | .github/workflows/test-evidence.yml |
| Modified | AGENTS.md |
| Modified | CONTRIBUTING.md |
| Modified | client/.dockerignore |
| Modified | client/.gitignore |
| Modified | client/.prettierignore |
| Added | client/ARCHITECTURE.md |
| Modified | client/Dockerfile.e2e |
| Added | client/PLATFORM_TESTING.md |
| Modified | client/package-lock.json |
| Modified | client/package.json |
| Added | client/playwright.visual.config.ts |
| Added | client/scripts/chromium-seccomp.LICENSE |
| Added | client/scripts/chromium-seccomp.json |
| Added | client/scripts/contract-generator/package-lock.json |
| Added | client/scripts/contract-generator/package.json |
| Modified | client/scripts/generate-contracts.mjs |
| Added | client/scripts/graphical-session.sh |
| Added | client/scripts/integration-media-proxy.mjs |
| Added | client/scripts/linux-package-smoke.sh |
| Added | client/scripts/package-graphical-smoke.mjs |
| Added | client/scripts/package-startup-smoke.mjs |
| Added | client/scripts/render-profile.mjs |
| Added | client/scripts/render-profile.test.mjs |
| Added | client/scripts/run-visual-container.mjs |
| Added | client/scripts/run-visual-stack.mjs |
| Added | client/scripts/sanitize-artifacts.py |
| Added | client/scripts/sanitize-artifacts.test.py |
| Added | client/scripts/windows-installer-smoke.ps1 |
| Added | client/scripts/workflow-contract.test.mjs |
| Modified | client/src/main/environment.ts |
| Added | client/src/main/gpu-diagnostics.ts |
| Modified | client/src/main/index.ts |
| Modified | client/src/main/ipc.ts |
| Modified | client/src/main/native-services.ts |
| Modified | client/src/main/security.ts |
| Modified | client/src/preload/index.ts |
| Modified | client/src/renderer/App.tsx |
| Modified | client/src/renderer/app/WorkspaceShell.tsx |
| Modified | client/src/renderer/components/Avatar.tsx |
| Modified | client/src/renderer/components/Dialog.tsx |
| Added | client/src/renderer/components/Overlay.tsx |
| Modified | client/src/renderer/domain/guards.ts |
| Modified | client/src/renderer/domain/models.ts |
| Modified | client/src/renderer/features/auth/AuthScreen.tsx |
| Added | client/src/renderer/features/auth/validation.ts |
| Modified | client/src/renderer/features/calls/CallView.tsx |
| Added | client/src/renderer/features/calls/signaling.ts |
| Added | client/src/renderer/features/calls/useDirectCallSignaling.ts |
| Modified | client/src/renderer/features/messages/ConversationView.tsx |
| Modified | client/src/renderer/features/messages/MessageTimeline.tsx |
| Modified | client/src/renderer/features/servers/MemberPanel.tsx |
| Added | client/src/renderer/features/servers/ServerManagement.tsx |
| Added | client/src/renderer/features/settings/MediaDiagnosticsPanel.tsx |
| Modified | client/src/renderer/features/settings/SettingsView.tsx |
| Modified | client/src/renderer/generated/openapi.ts |
| Modified | client/src/renderer/generated/realtime.ts |
| Modified | client/src/renderer/services/api/ApiClient.ts |
| Modified | client/src/renderer/services/livekit/LiveKitCallAdapter.ts |
| Modified | client/src/renderer/services/livekit/browser-driver.ts |
| Modified | client/src/renderer/services/livekit/driver.ts |
| Added | client/src/renderer/services/livekit/media-capabilities.ts |
| Modified | client/src/renderer/services/mock/DeterministicCallAdapter.ts |
| Modified | client/src/renderer/services/mock/DeterministicMockClient.ts |
| Modified | client/src/renderer/services/ports.ts |
| Modified | client/src/renderer/services/realtime/RealtimeClient.ts |
| Modified | client/src/renderer/services/realtime/reconnect.ts |
| Modified | client/src/renderer/state/workspace.tsx |
| Modified | client/src/renderer/styles/components.css |
| Modified | client/src/renderer/styles/tokens.css |
| Added | client/src/shared/concurrency.ts |
| Modified | client/src/shared/ipc.ts |
| Added | client/tests/components/avatar.test.tsx |
| Added | client/tests/components/overlays.test.tsx |
| Added | client/tests/components/registration.test.tsx |
| Added | client/tests/components/server-management.test.tsx |
| Modified | client/tests/components/workspace-flows.test.tsx |
| Modified | client/tests/e2e/electron/secure-startup.spec.ts |
| Added | client/tests/e2e/integration/direct-media.spec.ts |
| Modified | client/tests/e2e/integration/real-stack.spec.ts |
| Added | client/tests/e2e/visual/README.md |
| Added | client/tests/e2e/visual/baselines/linux/dark-desktop/client-A-profile-overlay.png |
| Added | client/tests/e2e/visual/baselines/linux/dark-desktop/client-A-settings-avatar.png |
| Added | client/tests/e2e/visual/baselines/linux/dark-desktop/client-A-synthetic-call.png |
| Added | client/tests/e2e/visual/baselines/linux/dark-desktop/client-B-community.png |
| Added | client/tests/e2e/visual/baselines/linux/dark-desktop/client-B-friend-request.png |
| Added | client/tests/e2e/visual/baselines/linux/dark-desktop/client-B-member-overlay.png |
| Added | client/tests/e2e/visual/baselines/linux/dark-desktop/client-B-private-chat.png |
| Added | client/tests/e2e/visual/baselines/linux/dark-desktop/client-B-remote-avatar.png |
| Added | client/tests/e2e/visual/baselines/linux/dark-desktop/client-B-resized-overlay.png |
| Added | client/tests/e2e/visual/baselines/linux/dark-scaled/client-A-profile-overlay.png |
| Added | client/tests/e2e/visual/baselines/linux/dark-scaled/client-A-settings-avatar.png |
| Added | client/tests/e2e/visual/baselines/linux/dark-scaled/client-A-synthetic-call.png |
| Added | client/tests/e2e/visual/baselines/linux/dark-scaled/client-B-community.png |
| Added | client/tests/e2e/visual/baselines/linux/dark-scaled/client-B-friend-request.png |
| Added | client/tests/e2e/visual/baselines/linux/dark-scaled/client-B-member-overlay.png |
| Added | client/tests/e2e/visual/baselines/linux/dark-scaled/client-B-private-chat.png |
| Added | client/tests/e2e/visual/baselines/linux/dark-scaled/client-B-remote-avatar.png |
| Added | client/tests/e2e/visual/baselines/linux/dark-scaled/client-B-resized-overlay.png |
| Added | client/tests/e2e/visual/baselines/linux/light-compact/client-A-profile-overlay.png |
| Added | client/tests/e2e/visual/baselines/linux/light-compact/client-A-settings-avatar.png |
| Added | client/tests/e2e/visual/baselines/linux/light-compact/client-A-synthetic-call.png |
| Added | client/tests/e2e/visual/baselines/linux/light-compact/client-B-community.png |
| Added | client/tests/e2e/visual/baselines/linux/light-compact/client-B-friend-request.png |
| Added | client/tests/e2e/visual/baselines/linux/light-compact/client-B-member-overlay.png |
| Added | client/tests/e2e/visual/baselines/linux/light-compact/client-B-private-chat.png |
| Added | client/tests/e2e/visual/baselines/linux/light-compact/client-B-remote-avatar.png |
| Added | client/tests/e2e/visual/baselines/linux/light-compact/client-B-resized-overlay.png |
| Added | client/tests/e2e/visual/baselines/win32/dark-desktop/client-A-profile-overlay.png |
| Added | client/tests/e2e/visual/baselines/win32/dark-desktop/client-A-settings-avatar.png |
| Added | client/tests/e2e/visual/baselines/win32/dark-desktop/client-A-synthetic-call.png |
| Added | client/tests/e2e/visual/baselines/win32/dark-desktop/client-B-community.png |
| Added | client/tests/e2e/visual/baselines/win32/dark-desktop/client-B-friend-request.png |
| Added | client/tests/e2e/visual/baselines/win32/dark-desktop/client-B-member-overlay.png |
| Added | client/tests/e2e/visual/baselines/win32/dark-desktop/client-B-private-chat.png |
| Added | client/tests/e2e/visual/baselines/win32/dark-desktop/client-B-remote-avatar.png |
| Added | client/tests/e2e/visual/baselines/win32/dark-desktop/client-B-resized-overlay.png |
| Added | client/tests/e2e/visual/baselines/win32/dark-scaled/client-A-profile-overlay.png |
| Added | client/tests/e2e/visual/baselines/win32/dark-scaled/client-A-settings-avatar.png |
| Added | client/tests/e2e/visual/baselines/win32/dark-scaled/client-A-synthetic-call.png |
| Added | client/tests/e2e/visual/baselines/win32/dark-scaled/client-B-community.png |
| Added | client/tests/e2e/visual/baselines/win32/dark-scaled/client-B-friend-request.png |
| Added | client/tests/e2e/visual/baselines/win32/dark-scaled/client-B-member-overlay.png |
| Added | client/tests/e2e/visual/baselines/win32/dark-scaled/client-B-private-chat.png |
| Added | client/tests/e2e/visual/baselines/win32/dark-scaled/client-B-remote-avatar.png |
| Added | client/tests/e2e/visual/baselines/win32/dark-scaled/client-B-resized-overlay.png |
| Added | client/tests/e2e/visual/baselines/win32/light-compact/client-A-profile-overlay.png |
| Added | client/tests/e2e/visual/baselines/win32/light-compact/client-A-settings-avatar.png |
| Added | client/tests/e2e/visual/baselines/win32/light-compact/client-A-synthetic-call.png |
| Added | client/tests/e2e/visual/baselines/win32/light-compact/client-B-community.png |
| Added | client/tests/e2e/visual/baselines/win32/light-compact/client-B-friend-request.png |
| Added | client/tests/e2e/visual/baselines/win32/light-compact/client-B-member-overlay.png |
| Added | client/tests/e2e/visual/baselines/win32/light-compact/client-B-private-chat.png |
| Added | client/tests/e2e/visual/baselines/win32/light-compact/client-B-remote-avatar.png |
| Added | client/tests/e2e/visual/baselines/win32/light-compact/client-B-resized-overlay.png |
| Added | client/tests/e2e/visual/media-probes.ts |
| Added | client/tests/e2e/visual/two-account.spec.ts |
| Modified | client/tests/unit/api-client.test.ts |
| Modified | client/tests/unit/client-business-logic.test.ts |
| Added | client/tests/unit/concurrency.test.ts |
| Modified | client/tests/unit/deterministic-adapters.test.ts |
| Added | client/tests/unit/gpu-diagnostics.test.ts |
| Added | client/tests/unit/isolated-display.test.ts |
| Modified | client/tests/unit/livekit-adapter.test.ts |
| Added | client/tests/unit/media-capabilities.test.ts |
| Modified | client/tests/unit/realtime-client.test.ts |
| Added | client/tests/unit/registration.test.ts |
| Modified | client/tests/unit/workspace-state.test.tsx |
| Modified | contracts/openapi.yaml |
| Modified | contracts/realtime/event-envelope.schema.json |
| Added | docs/CI_EXTERNAL_CONFIGURATION.md |
| Added | docs/TEST_EVIDENCE.md |
| Modified | docs/coordination/client-contract-requests.md |
| Added | server/migrations/versions/20260905_0004_direct_call_signaling.py |
| Modified | server/pyproject.toml |
| Modified | server/src/orbitchat/api/communities.py |
| Modified | server/src/orbitchat/api/health.py |
| Modified | server/src/orbitchat/api/media.py |
| Modified | server/src/orbitchat/api/messages.py |
| Modified | server/src/orbitchat/communities/schemas.py |
| Modified | server/src/orbitchat/db/models.py |
| Added | server/src/orbitchat/media/calls.py |
| Modified | server/src/orbitchat/messages/schemas.py |
| Modified | server/src/orbitchat/messages/service.py |
| Modified | server/src/orbitchat/realtime/schemas.py |
| Modified | server/src/orbitchat/uploads/schemas.py |
| Modified | server/src/orbitchat/uploads/service.py |
| Modified | server/src/orbitchat/uploads/validation.py |
| Modified | server/src/orbitchat/users/schemas.py |
| Modified | server/src/orbitchat/users/service.py |
| Added | server/tests/integration/test_direct_calls.py |
| Modified | server/tests/integration/test_foundation.py |
| Added | server/tests/integration/test_server_capabilities.py |
| Added | server/tests/integration/test_unread_state.py |
| Modified | server/tests/integration/test_uploads_api.py |
| Modified | server/tests/unit/test_foundation_faults.py |
| Modified | server/tests/unit/test_upload_service_faults.py |
| Modified | server/uv.lock |
| Modified | docs/coordination/client.md |
| Added | docs/coordination/integration-issues-15-18.md |
