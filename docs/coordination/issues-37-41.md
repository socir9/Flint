# Issues 37–41: implementation and evidence

Follow-up: [issue-37-completion.md](issue-37-completion.md) records completed installed-package acceptance and the subsequently authorized CI runs. The results below are the original historical batch report.

## 2026-09-26 re-verification of #38–#41

| Command | Environment | Result |
| --- | --- | --- |
| `docker compose -p orbitchat-verify-3841 -f compose.test.yaml --profile test run --rm --build backend-test pytest -q` | Docker 29.8.0 Linux engine, PostgreSQL/Redis/MinIO/LiveKit | PASS, 198 passed |
| `npm test` (client) | Windows, Node 24 | PASS, 28 files / 168 tests (adds `message-reply-preview.test.tsx`: author, plain-text excerpt, disabled unavailable original; composer reply-target and rejected-avatar assertions) |
| `npm run typecheck`, `npm run lint`, `npm run format:check` | Windows | PASS |
| `run-wayland-stack.mjs` variant with `ORBITCHAT_WAYLAND_UNPACKAGED_TEST=1` | Arch container, headless Sway, two Electron source-runtime clients | PASS: `reactions`, `replies`, `reconnect` true (add/remove/count, reacting users dialog, reply rendered at the other client, convergence after offline/online) |

Artifacts: `artifacts/issues-38-41-verify/`.

CI for PR #83 is BLOCKED: every job ended "not started because an Actions budget is preventing further use". The same billing limit stopped the gate jobs of integration run 34272908554 on 2026-09-08.

2026-09-09. Branch: `feat/issues-37-41`, based on fetched `origin/integration` at `4a893f087cf050faf7651db59950a975169f1a61`. Current GitHub issue bodies were read before edits; all five were OPEN. No push, merge or issue closure.

## Issue #37 — Wayland screen sharing

Status: **PARTIAL**.
Implementation: defer Wayland source enumeration to the existing trusted, gesture-checked display-media handler, consuming a one-use expiring selection ticket. Listing/selecting the system picker does not create spare portal sessions. Windows and explicit X11 retain their existing paths; core code has no compositor-specific backend.
Portal: real xdg-desktop-portal/wlr and slurp chooser in the existing headless Sway harness; XWayland disabled, xdg_shell surfaces and Wayland protocol traffic checked.
PipeWire: real PipeWire/WirePlumber capture nodes appeared and were released on stop.
LiveKit publication: two authenticated clients joined the same real test call, with no microphones/cameras.
Remote decoded frames: successful source-runtime evidence contains 12 distinct sampled frame hashes and increasing decoded-frame counters (15 to 65 in the first successful run). The changing marker was actual compositor content; Chromium fake-media flags were absent.
Stop cleanup: remote video disappeared and capture PipeWire nodes were released.
Denied/cancel flow: real Escape cancellation passed; mocked denied/unavailable capture also passed. Errors are actionable and displayed in CallView, with best-effort track cleanup.
Evidence: local wayland-share-process.json, wayland-final-evidence.json, wayland-decoded-frames.json and arch-lifecycle-process.json.
Remaining blockers: packaged OrbitChat rejects the CDP interface required by Playwright Electron. That guard remains intact. The complete sharing test uses the compiled source runtime with production permissions and sandbox enabled. Installed-package native Wayland input/resize, X11 startup and install/uninstall passed, but **complete installed-package sharing is NOT RUN**. Actual missing-daemon/explicit-denial and other-desktop scenarios remain NOT RUN.

## Issue #38 — Emoji reactions

Status: **COMPLETE within executed acceptance scope**.
Data model: reused persistent MessageReaction with created_at and composite message/user/emoji primary key; added per-message reactions_revision and indexes via migration 0005.
API: add/remove/history plus bounded Unicode palette of 12 symbols; whitespace stripped, bare heart canonicalized, invalid/blank/oversized values rejected.
UI: count pills, own-state aria-pressed, keyboard/pointer toggles and extended existing action menu.
Duplicate protection: database uniqueness and message-row lock; four concurrent identical adds produce one membership/revision. Add is idempotent; absent own removal retains established 404 semantics.
Permissions: read visibility plus send permission for interactions; inaccessible operations use the same message-not-found response as absent IDs; deleted messages reject interactions.
Tests: backend add/remove/concurrency/permissions/validation/deletion, client counts/own-state/toggle, and two actual accounts.

## Issue #39 — Reaction users

Status: **COMPLETE within executed acceptance scope**.
UI: separate inspection button uses shared Overlay and Avatar.
Profile resolution: joined User/UserProfile summaries through one endpoint and existing client profile cache.
Accessibility: keyboard/pointer, focus restoration, Escape and outside-click handling; no hover-only requirement.
Large lists: default 25/max 50 items with signed message/emoji-bound cursor; UI replaces the displayed page and offers next/first page.
Stale users: blocked/inactive profile null fallback and missing-avatar fallback.
Tests: paginated/blocked API, keyboard dialog, large-page/stale/error component cases and real second-account inspection.

## Issue #40 — Realtime reactions

Status: **COMPLETE within executed acceptance scope**.
Events/contracts: canonical reaction.added/reaction.removed carry identifiers and authoritative MessageResponse with reactions_revision; obsolete renderer-only reaction.updated removed.
Deduplication: stable membership keys and replacement snapshots, with stale-revision and tombstone protection.
Reconnect convergence: newer reaction revisions survive stale refresh snapshots and replay.
Two-client result: A/B saw each other's reactions; removal during disconnect converged on reconnect. Tests used two authenticated WebSockets and two actual Electron source-runtime clients.
Tests: publisher/replay integration, ApiClient duplicate/late events, workspace refresh/reconnect and real runtime flow.

## Issue #41 — Message replies

Status: **COMPLETE within executed acceptance scope**.
Persistence: existing reply_to_id foreign key retained; lookup index added; no stored copy of original body.
API/realtime: batched safe author/excerpt/unavailable preview in the common message response.
Composer: target author/excerpt and cancel; clear only matching reply after success; preserve draft/reply on failure.
Renderer: plain React text, excerpt bounded to 160 characters; pre-existing jump hook retained without implementing #42.
Deleted original: unavailable preview; realtime invalidation also handles originals absent from loaded history.
Permissions: same accessible channel/conversation enforced server-side.
Tests: persistence, history, invalid/cross-scope targets, deletion and realtime; composer select/cancel/failure/success; second-client rendered reply.

## Database

Migration `20260909_0005` follows `20260905_0004`; readiness revision updated.
The reaction message/emoji/user index supports equality filtering plus ordered cursor pagination. reply_to_id index supports relation lookup. Existing duplicate PK and reply FK remain; revision is non-null/default 0.
Upgrade from integration, downgrade to base, fresh initialization and Alembic metadata checks all exited 0 in separate disposable PostgreSQL database orbitchat_migration_3741.

## Contracts

OpenAPI: reactionUsersList, bounded cursor page, ReplyPreview, revision and palette validation metadata.
Realtime: canonical JSON Schema requires reaction message snapshots and declares their OpenAPI type.
Generated types: backend export then existing client generator, extended to emit RealtimeMessagePayloads referring to generated OpenAPI components. Generated files were not manually edited.
Drift check: contracts:check exited 0. CR-011 and both coordination files describe the changes.

## Graphify

Before-edit graph queries covered messages, replies and capture. Final code-only extraction refreshed 35 changed code/test/script files: 3,110 nodes, 8,038 edges. Document semantics were not rebuilt.
GRAPHIFY VERIFIED: structural extraction completed; no complete requested runtime path was established.
SOURCE INSPECTION ONLY: MessageService/API/outbox/publisher -> ApiClient/workspace/timeline; composer/API/reply relation -> preview; CallView/LiveKit -> IPC/NativeServices/display-media handler.
NOT VERIFIED BY GRAPHIFY: all three requested complete reaction, reply and Wayland traces. Directed MessageService->Message, MessageComposer->ApiClient and NativeServices->LiveKitCallAdapter queries returned no path (some labels ambiguous). Portal/PipeWire runtime proof comes from execution, not Graphify.

## Serena

Inspected models, service persistence/scope/history/mutations, API/schema, outbox/publisher, gateway/replay, generated models, ApiClient/state, composer, virtualizer/timeline, Overlay, Avatar/profile, native services, display capture/permission handlers, LiveKit and related tests.
Post-change reference review covered response batching, reaction_users, mergeMessageSnapshot, usesWaylandPortal, channel_scope (including typing/uploads) and _reaction_scope's three callers.
Fixed stale event handling/placeholders, snapshot overwrite, unloaded-original invalidation, failed draft loss, repeated portal enumeration and private-message error differences. Final client diagnostics were empty. Host Python lacked SQLAlchemy; actual Docker Pyright passed with zero errors.

## CodeAct

Actively executed repository inspection, edits, migrations, contracts, dependency/build commands, Docker test services and Wayland, suites, graph refresh, git diff/branch/commits. Implementation followed data/API -> events/state -> users -> replies -> Wayland, with regression-driven fixes.
Messages/contracts form one atomic commit; the Linux portal change is separate. RTK was removed from global configuration at the user's request, and plain commands were used.

## Security

Server-side reaction visibility/interaction checks, uniform inaccessible-message errors, DB uniqueness/locking, bounded emoji validation and signed cursor scope. Blocked/inactive user profiles are masked.
Replies require same accessible destination; safe text previews and tombstones avoid body duplication/markup.
Wayland preserves sandbox, contextIsolation, nodeIntegration=false, trusted frame, user gesture and expiring single-use tickets. Packaged remote debugging is still rejected.
No host media/display sockets or devices were mounted. Windows Electron used a hidden window/synthetic adapters. Source-runtime TLS exception is pinned to its generated certificate public-key fingerprint. No production DB changes or credential uploads.

## Performance

History batches reactions, attachments, voice metadata and reply targets; profile pages use a join instead of per-user requests. Events update the affected message without a full-history reload.
Concern: legacy MessageResponse still contains all reaction membership IDs. Profile lists are bounded, but popular-message snapshots can grow. No load or query-plan benchmark was run.

## Tests

Final backend: **198 passed**. Windows client: **165 passed / 26 files**; Linux client: **165 passed / 26 files**. Hidden Windows Electron: **1 passed**. Packaging contracts: **8 passed**. Evidence-workflow tests: **13 passed**.
Every PASS below refers to an executed command with exit 0. CI NOT RUN. Local wrapper manifests are local-process provenance; report JSON is self-reported.
Artifacts: `artifacts/issues-37-41/`. Commands originally used `.tmp/issues-37-41/`; reproduction helpers are archived at `artifacts/issues-37-41-work/`.
Earlier fixture/schema/stub, formatting/type, mounted-source export, CRLF, offline download, chooser timing and interrupted-container failures were fixed/rerun. Packaged CDP and fake-media/test-mode attempts were never counted as portal proof.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker compose --project-directory . -p orbitchat-issues-37-41 -f compose.test.yaml -f .tmp/issues-37-41/compose.yaml run --rm --no-deps backend-test ruff check .",
      "environment": "Docker Linux engine 29.7.2; task Compose; PYTHONPATH=/app/src; PostgreSQL/Redis/MinIO/LiveKit",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/issues-37-41/backend-lint-final.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker compose --project-directory . -p orbitchat-issues-37-41 -f compose.test.yaml -f .tmp/issues-37-41/compose.yaml run --rm --no-deps backend-test pyright",
      "environment": "Docker Linux engine 29.7.2; task Compose; PYTHONPATH=/app/src; PostgreSQL/Redis/MinIO/LiveKit",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/issues-37-41/backend-pyright.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker compose --project-directory . -p orbitchat-issues-37-41 -f compose.test.yaml -f .tmp/issues-37-41/compose.yaml run --rm --no-deps backend-test pytest -q",
      "environment": "Docker Linux engine 29.7.2; task Compose; PYTHONPATH=/app/src; PostgreSQL/Redis/MinIO/LiveKit",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/issues-37-41/backend-all.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker compose --project-directory . -p orbitchat-issues-37-41 -f compose.test.yaml -f .tmp/issues-37-41/compose.yaml run --rm --no-deps backend-test ruff format --check .",
      "environment": "Docker Linux engine 29.7.2; task Compose; PYTHONPATH=/app/src; PostgreSQL/Redis/MinIO/LiveKit",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/issues-37-41/backend-format-final.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "alembic upgrade 20260905_0004",
      "environment": "Docker Linux engine 29.7.2; task Compose; PYTHONPATH=/app/src; PostgreSQL/Redis/MinIO/LiveKit; /app; separate orbitchat_migration_3741 DB; executed in listed order",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/coordination/issues-37-41.md"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "alembic upgrade head",
      "environment": "Docker Linux engine 29.7.2; task Compose; PYTHONPATH=/app/src; PostgreSQL/Redis/MinIO/LiveKit; /app; separate orbitchat_migration_3741 DB; executed in listed order",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/coordination/issues-37-41.md"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "alembic check",
      "environment": "Docker Linux engine 29.7.2; task Compose; PYTHONPATH=/app/src; PostgreSQL/Redis/MinIO/LiveKit; /app; separate orbitchat_migration_3741 DB; executed in listed order",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/coordination/issues-37-41.md"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "alembic downgrade base",
      "environment": "Docker Linux engine 29.7.2; task Compose; PYTHONPATH=/app/src; PostgreSQL/Redis/MinIO/LiveKit; /app; separate orbitchat_migration_3741 DB; executed in listed order",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/coordination/issues-37-41.md"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "alembic upgrade head",
      "environment": "Docker Linux engine 29.7.2; task Compose; PYTHONPATH=/app/src; PostgreSQL/Redis/MinIO/LiveKit; /app; separate orbitchat_migration_3741 DB; executed in listed order",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/coordination/issues-37-41.md"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "alembic check",
      "environment": "Docker Linux engine 29.7.2; task Compose; PYTHONPATH=/app/src; PostgreSQL/Redis/MinIO/LiveKit; /app; separate orbitchat_migration_3741 DB; executed in listed order",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/coordination/issues-37-41.md"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "docker compose --project-directory . -p orbitchat-issues-37-41 -f compose.test.yaml -f .tmp/issues-37-41/compose.yaml run --rm --no-deps backend-test python scripts/export_openapi.py --output /contracts/openapi.yaml",
      "environment": "Docker Linux engine 29.7.2; task Compose; PYTHONPATH=/app/src; PostgreSQL/Redis/MinIO/LiveKit",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/coordination/issues-37-41.md"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "npm --prefix client run contracts:generate",
      "environment": "Windows; Node 24.19.0; headless source checks",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/issues-37-41/contracts-client.log"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "npm --prefix client run contracts:check",
      "environment": "Windows; Node 24.19.0; headless source checks; Electron check: hidden window, synthetic adapters",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/issues-37-41/contracts-check.log"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "npm --prefix client run lint",
      "environment": "Windows; Node 24.19.0; headless source checks; Electron check: hidden window, synthetic adapters",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/issues-37-41/client-lint.log"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "npm --prefix client run typecheck",
      "environment": "Windows; Node 24.19.0; headless source checks; Electron check: hidden window, synthetic adapters",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/issues-37-41/client-typecheck.log"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "npm --prefix client run format:check",
      "environment": "Windows; Node 24.19.0; headless source checks; Electron check: hidden window, synthetic adapters",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/issues-37-41/client-formatcheck.log"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "npm --prefix client run test:packaging",
      "environment": "Windows; Node 24.19.0; headless source checks; Electron check: hidden window, synthetic adapters",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/issues-37-41/client-packaging.log"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "npm --prefix client run test:e2e:electron",
      "environment": "Windows; Node 24.19.0; headless source checks; Electron check: hidden window, synthetic adapters",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/issues-37-41/windows-electron.log"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "node .github/scripts/test-evidence.mjs run .tmp/issues-37-41/client-unit-process.json -- node C:/nvm4w/nodejs/node_modules/npm/bin/npm-cli.js --prefix client test -- --reporter=dot",
      "environment": "Windows; Node 24.19.0; headless source checks",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/issues-37-41/client-unit-process.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "npm test -- --reporter=dot",
      "environment": "Isolated Arch container; Node 22.23.1; Electron 43.1.0; no host media/display devices or sockets; /workspace/client",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/issues-37-41/client-linux-all.log"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "node --test .github/scripts/test-evidence.test.mjs",
      "environment": "Windows; Node 24.19.0; headless source checks",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/issues-37-41/workflow-evidence.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "npm run dist:arch",
      "environment": "Isolated Arch container; Node 22.23.1; Electron 43.1.0; no host media/display devices or sockets; /workspace/client; VITE_SERVICE_MODE=real; VITE_API_BASE_URL=http://127.0.0.1:18000/api/v1/; bridge only for package downloads",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/issues-37-41/arch-build-final.log"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "node .github/scripts/test-evidence.mjs run .tmp/issues-37-41/arch-lifecycle-process.json -- docker exec orbitchat-issues-37-41-arch bash -lc \"cd /workspace/client && bash scripts/arch-lifecycle.sh --skip-build\"",
      "environment": "Isolated Arch container; Node 22.23.1; Electron 43.1.0; no host media/display devices or sockets; Windows wrapper; headless Sway/XWayland disabled and Xvfb",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/issues-37-41/arch-lifecycle-process.json"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "node .github/scripts/test-evidence.mjs run .tmp/issues-37-41/wayland-share-process.json -- docker exec -e ORBITCHAT_WAYLAND_UNPACKAGED_TEST=1 orbitchat-issues-37-41-arch bash -lc \"cd /workspace/client && timeout 180s dbus-run-session -- bash scripts/arch-wayland-smoke.sh --screen-share\"",
      "environment": "Isolated Arch container; Node 22.23.1; Electron 43.1.0; no host media/display devices or sockets; internal test network; two authenticated source clients; real portal-wlr/PipeWire/WirePlumber",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/issues-37-41/wayland-share-process.json"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "git diff --check",
      "environment": "Windows; Node 24.19.0; headless source checks",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/issues-37-41/diff-check.log"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "node .github/scripts/test-evidence.mjs run .tmp/issues-37-41/client-unit-process.json -- npm.cmd --prefix client test -- --reporter=dot",
      "environment": "Windows; Node 24.19.0; headless source checks",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/coordination/issues-37-41.md",
      "reason": "Wrapper spawn EINVAL; Vitest did not start. Retried successfully using node and npm-cli.js."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "timeout 180s dbus-run-session -- bash scripts/arch-wayland-smoke.sh --screen-share",
      "environment": "Isolated Arch container; Node 22.23.1; Electron 43.1.0; no host media/display devices or sockets; initial packaged-client attempt",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/coordination/issues-37-41.md",
      "reason": "Packaged remote debugging is prohibited; guard preserved. Successful source test is separately labeled."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "Installed package two-client share/start/remote frames/stop/cancel",
      "environment": "Isolated Arch container; Node 22.23.1; Electron 43.1.0; no host media/display devices or sockets",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "docs/coordination/issues-37-41.md",
      "reason": "Needs native-input automation or recorded manual run without CDP; installed startup/input/lifecycle passed."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "Real missing PipeWire, missing portal backend and explicit portal denial",
      "environment": "Isolated Arch container; Node 22.23.1; Electron 43.1.0; no host media/display devices or sockets",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "docs/coordination/issues-37-41.md",
      "reason": "Real cancellation and mocked unavailable/denied capture ran; daemon-outage/explicit-denial automation remains incomplete."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "npm run dist:linux",
      "environment": "Isolated Arch container; Node 22.23.1; Electron 43.1.0; no host media/display devices or sockets",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "docs/coordination/issues-37-41.md",
      "reason": "AppImage/deb not rebuilt; packaging tests and Arch runtime do not prove these packages."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "npm --prefix client run dist:win",
      "environment": "Windows; Node 24.19.0; headless source checks",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "docs/coordination/issues-37-41.md",
      "reason": "Installer not rebuilt; hidden Electron and unit/component/security checks ran."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "backend",
      "command": "pytest -q",
      "environment": "Windows native Python",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "docs/coordination/issues-37-41.md",
      "reason": "Backend tested in required Docker-first Linux environment."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "Physical GPU/camera/microphone; KDE/GNOME/Hyprland portal sessions",
      "environment": "Physical desktops",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "docs/coordination/issues-37-41.md",
      "reason": "No host media/display access; software-rendered headless wlroots only."
    }
  ],
  "limitations": [
    "CI NOT RUN; no push/PR/CI URL/issue changes. Self-reported JSON is not machine proof; local wrapper manifests are local-process only.",
    "#37 PARTIAL: full installed sharing, real daemon outages and explicit denial unverified.",
    "Windows Node 24.19.0 is outside declared >=22.12 <23; Linux Node 22.23.1 is supported.",
    "Legacy reaction membership snapshots may grow despite bounded profile pages; no load benchmark.",
    "AppImage/deb/Windows installer not rebuilt; physical devices/GPU/other portal backends not tested.",
    "Final backend and Windows suite cover final code. Earlier Linux unit/hidden Windows Electron checks preceded final reply-button restoration; final Arch rebuild/lifecycle and source share flow cover it.",
    "Migration results captured in tool exit outcomes; dedicated migration log not retained.",
    "Graphify did not establish any requested complete cross-layer trace."
  ]
}
```

## Changed files

- `client/Dockerfile.arch`
- `client/docs/ARCH_LINUX.md`
- `client/scripts/arch-wayland-smoke.sh`
- `client/scripts/generate-contracts.mjs`
- `client/scripts/wayland-screen-share.mjs`
- `client/src/main/index.ts`
- `client/src/main/linux-display.ts`
- `client/src/main/native-services.ts`
- `client/src/renderer/domain/models.ts`
- `client/src/renderer/features/calls/CallView.tsx`
- `client/src/renderer/features/messages/MessageComposer.tsx`
- `client/src/renderer/features/messages/MessageTimeline.tsx`
- `client/src/renderer/features/messages/ReactionPill.tsx`
- `client/src/renderer/features/messages/optimistic.ts`
- `client/src/renderer/generated/openapi.ts`
- `client/src/renderer/generated/realtime.ts`
- `client/src/renderer/services/api/ApiClient.ts`
- `client/src/renderer/services/livekit/LiveKitCallAdapter.ts`
- `client/src/renderer/services/mock/DeterministicMockClient.ts`
- `client/src/renderer/services/ports.ts`
- `client/src/renderer/state/workspace.tsx`
- `client/src/renderer/styles/components.css`
- `client/tests/components/message-reactions.test.tsx`
- `client/tests/components/workspace-flows.test.tsx`
- `client/tests/security/wayland-portal.test.ts`
- `client/tests/unit/api-client.test.ts`
- `client/tests/unit/workspace-state.test.tsx`
- `contracts/openapi.yaml`
- `contracts/realtime/event-envelope.schema.json`
- `docs/REALTIME_PROTOCOL.md`
- `docs/coordination/backend.md`
- `docs/coordination/client-contract-requests.md`
- `docs/coordination/client.md`
- `docs/coordination/issues-37-41.md`
- `server/migrations/versions/20260909_0005_message_interactions.py`
- `server/src/orbitchat/api/health.py`
- `server/src/orbitchat/api/messages.py`
- `server/src/orbitchat/db/models.py`
- `server/src/orbitchat/messages/schemas.py`
- `server/src/orbitchat/messages/service.py`
- `server/tests/integration/test_foundation.py`
- `server/tests/integration/test_message_interactions.py`
- `server/tests/integration/test_messages_api.py`
- `server/tests/unit/test_foundation_faults.py`
- `server/tests/unit/test_message_service_defensive.py`
- `server/tests/unit/test_message_upload_schemas.py`

## Git

Base: origin/integration at 4a893f087cf050faf7651db59950a975169f1a61. Working branch: feat/issues-37-41.
Commits: local message-interaction and Linux-portal commits carrying this report's Test-Evidence trailer; git log --format=full -2 identifies immutable IDs. This report covers the complete two-commit batch.
Working tree: unrelated client/scripts/sanitize-artifacts.test.py modification and untracked .vscode/ preserved and excluded. Owner worktrees/branches untouched. Task services/volumes disposed after artifact collection. No push/merge.

## Final issue status

- #37 PARTIAL: product fix, real source portal/frames/stop/cancel verified; installed sharing and actual outage/denial incomplete.
- #38 COMPLETE.
- #39 COMPLETE.
- #40 COMPLETE.
- #41 COMPLETE.

RTK was removed separately from global RTK.md and its sole global AGENTS.md reference; no RTK executable was found. This is outside repository commits.
