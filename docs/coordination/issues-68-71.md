# Issues 68–71: member kick, ban, timeout and moderator message deletion

2026-09-28. Branch `feat/issues-68-71` from `integration` at `08f04d1` (PR #87 merge).

## Implementation

- **Shared layer:** `orbitchat.moderation` owns reason validation (`validated_reason`), the
  `ModerationAction` audit names, target locking, and one self/owner/role-hierarchy check
  (`ensure_moderatable`). Kick, ban, unban and timeout routes, the legacy member `PATCH` state
  changes and `DELETE /members/{id}` for another member use it. The moderator identity is always
  the authenticated session; request bodies accept only `reason` (and `duration_seconds`).
- **#68 kick:** `POST /servers/{id}/members/{member}/kick` (`KICK_MEMBERS`). Membership becomes
  `left`, roles are removed, `member.left` (`action: kick`) reaches the remaining members and the
  target, and every server-scoped request, typing command and voice token is rejected on the next
  evaluation. Live voice connections are queued in `media_evictions` inside the same transaction,
  attempted once after commit and retried by a background worker with backoff capped at five
  minutes; a row is only completed when LiveKit confirms removal or reports the participant missing.
- **#69 ban:** `POST .../ban` (`BAN_MEMBERS`) for current or former members. A `server_bans` row
  records moderator, reason and UTC time (one unrevoked row per user/server, partial unique index);
  migration `20260928_0007` backfills rows for pre-existing banned memberships. Invite joins check
  the ban row under the membership row lock. Unbanning through the member `PATCH` revokes the row.
- **#70 timeout:** `PUT .../timeout` (`MODERATE_MEMBERS`, new bit `1 << 12`, 60 s–28 days) stores
  `server_members.timeout_until`; `DELETE .../timeout` removes it. The permission evaluator
  reduces every bit to `VIEW_CHANNEL` while the timeout is later than server time, after channel
  overrides and for administrators; the owner is exempt. Sending, reacting, editing, uploading,
  typing, inviting, voice and moderation fail (`member_timed_out` or `permission_denied`). The value
  survives reconnects and leave/rejoin and expires without a job. `member.updated`
  (`fields: ["timeout_until"]`) refreshes clients; capabilities expose the caller's timeout.
- **#71 moderator deletion:** `POST /messages/{id}/moderator-delete` requires channel
  `MANAGE_MESSAGES`; the same owner/hierarchy rule protects active authors (also on the existing
  `DELETE`). Inaccessible messages return `message_not_found`. The message is tombstoned,
  attachments are marked `deleted` for retention cleanup and `message.deleted` reaches the channel.
  Audit `message.moderator_deleted` holds scope, server, channel, author, attachment count and the
  reason, never content or filenames.
- **Client:** member profile cards offer Time out/Remove timeout, Kick and Ban; messages offer
  "Delete as moderator" in channels listed by `manage_messages_channel_ids` (which includes channel
  overrides). Each opens a confirmation dialog with an optional reason, timeout
  duration, loading and error states. Visibility follows capabilities and hides self/owner targets
  only as a hint; the backend decides. Revoked servers drop cached channel messages, typing state
  and replies, an active voice call in a revoked server is left, and timeout expiry refreshes are
  scheduled from the server-reported `server_time`, so client clock skew cannot strand them.
  `DELETE /messages/{id}` returns 204, so the client now reloads the tombstone.
- **Review follow-up (Codex, `b525a1c`):** durable voice eviction retries (P1), channel-scoped
  moderator-delete visibility (P2) and server-time-relative timeout refresh (P2).
- **Security follow-up (Codex, `7b898b7`, `99abd71`, `08c1024`):** failed evictions stay pending
  forever (capped backoff, warning after 20 attempts); eviction discovery no longer filters voice
  grants by age; the eviction worker has its own `voice_eviction_worker_enabled` switch instead of
  starting only with the realtime publisher; and every `voice_reconcile_seconds` (default 60) it
  lists LiveKit voice-room participants and queues each one without `VIEW_CHANNEL` + `CONNECT`, so
  eviction no longer depends on webhooks, grants or retention.
- **Deferred:** #73 (audit-log UI), #74 (ban list and unban controls) and #75 (standard reason
  catalogue) are not implemented; only the shared internals above exist.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {"platform":"Linux","kind":"automated","area":"backend","command":"docker compose -p orbitchat-mod6871 -f compose.test.yaml --profile test run --build --rm backend-test sh -ec \"ruff format --check . && ruff check . && pyright && alembic check && alembic downgrade 20260926_0006 && alembic upgrade head && alembic check && pytest -q -W error -p no:cacheprovider --cov=orbitchat --cov-branch --cov-report=term-missing:skip-covered\"","environment":"Docker 29.8.0 Linux engine; fresh disposable PostgreSQL volume, Redis, MinIO and LiveKit test services; source of the security follow-up (LiveKit reconciliation, independent worker start)","result":"PASS","source":"self-reported","artifact":"artifacts/issues-68-71/backend-full-7.log (local, ignored)","reason":"227 passed; Pyright 0 errors; both alembic checks report no drift; moderation, eviction and permission code fully covered; remaining misses are in unchanged functions"},
    {"platform":"Windows","kind":"automated","area":"client","command":"cd client; npm run test:release","environment":"Windows PowerShell, Node and npm; host also running unrelated long-lived Docker workloads","result":"FAIL","source":"self-reported","artifact":"artifacts/issues-68-71/client-release-6.log, client-release-7.log, client-release-9.log (local, ignored)","reason":"contracts, Prettier, ESLint and typecheck passed; coverage run 320/321 three times: server-management.test.tsx timed out waiting for the friends heading under parallel load; the file passes 2/2 in isolation (same pre-existing flake recorded in PR #87)"},
    {"platform":"Windows","kind":"automated","area":"client","command":"cd client; npx vitest run --coverage --maxWorkers=1; npm run test:release","environment":"Windows PowerShell, Node and npm; disposable backend containers stopped before the second command","result":"PASS","source":"self-reported","artifact":"artifacts/issues-68-71/client-coverage-serial.log, client-coverage-serial-2.log (head 99abd71), client-release-8.log (local, ignored)","reason":"serial coverage 321/321 twice; full test:release 35 files, 321/321, coverage 91.74/86.75/91.95/94.99"},
    {"platform":"Linux","kind":"automated","area":"integration","command":"ORBITCHAT_E2E_SUITE=integration ORBITCHAT_VISUAL_PLATFORM=linux DISABLE_TELEMETRY=1 node client/scripts/run-visual-stack.mjs","environment":"Windows host; Docker Desktop Linux stack with real API, PostgreSQL, Redis, MinIO, LiveKit and headless Chromium; head 08c1024","result":"PASS","source":"self-reported","artifact":"client/artifacts/visual-stack/baee2a51f1/public/lifecycle.json","reason":"4/4 Playwright including tests/e2e/integration/moderation.spec.ts (two accounts: timeout apply/remove, moderator delete on both clients, kick and rejoin, ban with invite rejection and reload); lifecycle PASS, destroyed true"},
    {"platform":"Linux","kind":"automated","area":"visual","command":"ORBITCHAT_VISUAL_PLATFORM=linux DISABLE_TELEMETRY=1 node client/scripts/run-visual-stack.mjs --project=dark-desktop","environment":"Docker Desktop Linux Xvfb, hidden production Electron clients; head 7b898b7","result":"PASS","source":"self-reported","artifact":"client/artifacts/visual-stack/fb87a62b8f/public/lifecycle.json","reason":"two-account visual baselines 1 passed; audio and camera specs skipped by their existing private-device gates"},
    {"platform":"Windows","kind":"automated","area":"client","command":"cd client; npm run test:e2e:renderer; CI=1 ELECTRON_TEST_MODE=1 npm run test:e2e:electron; npm run build; npm run test:packaging","environment":"Windows headless Chromium and hidden Electron test mode; head 08c1024","result":"PASS","source":"self-reported","artifact":"artifacts/issues-68-71/{renderer-e2e-3,electron-e2e-3,client-build-3,client-packaging-3}.log (local, ignored)","reason":"renderer 5 passed; Electron 1 passed, 1 skipped by the existing platform gate; build exit 0; packaging 8/8"},
    {"platform":"Linux","kind":"automated","area":"infrastructure","command":"git diff --cached --binary origin/integration > exact.patch; docker run --rm --pull never --network none --read-only zricethezav/gitleaks:v8.24.2 dir --redact=100 --report-format json /scan","environment":"Pinned offline gitleaks container; exact staged patch only","result":"PASS","source":"self-reported","artifact":"artifacts/issues-68-71/gitleaks-exact.json (local, ignored)","reason":"exit 0, 0 findings"},
    {"platform":"Windows","kind":"automated","area":"infrastructure","command":"NOT RUN: GitHub Actions Windows/Linux platform evidence gates","environment":"GitHub-hosted CI","result":"NOT RUN","source":"self-reported","artifact":"none","reason":"GitHub Actions quota/budget exhausted; jobs are created with zero steps"},
    {"platform":"Linux","kind":"automated","area":"infrastructure","command":"NOT RUN: GitHub Actions Windows/Linux platform evidence gates","environment":"GitHub-hosted CI","result":"NOT RUN","source":"self-reported","artifact":"none","reason":"GitHub Actions quota/budget exhausted; jobs are created with zero steps"}
  ],
  "limitations": [
    "Voice eviction is verified with a mocked LiveKit removal call and the retry worker; no live LiveKit participant was connected when kicked, banned or timed out.",
    "Reconciliation is exercised with a mocked LiveKit participant list; a user who lost access may stay connected up to voice_reconcile_seconds (default 60) plus retry backoff when no immediate eviction applies.",
    "A message whose send request was authorized immediately before a concurrent kick can still commit; later requests are rejected.",
    "Timeout display uses the server-provided expiry; the client only refreshes afterwards and never enforces it.",
    "The client coverage suite has a pre-existing parallel-load timing flake in server-management.test.tsx (and occasionally message-search.test.tsx); the unchanged integration base 08f04d1 failed the same files in 3/3 alternating parallel runs, as did this branch.",
    "Audit-log UI (#73), ban list/unban controls (#74) and standardized reasons (#75) remain open.",
    "Self-reported local tests are not CI provenance."
  ]
}
```

No credentials, tokens, cookies or user content are included in the logs referenced above.
