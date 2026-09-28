# Issues 72-75: channel slowmode, server audit, active bans and reasons

2026-09-28. Branch `feat/issues-72-75` from `integration` at `cf73275b` (PR #88 merge).

## Implementation and acceptance

- **#72:** Text channels accept `slowmode_seconds` from 0 to 21600. A channel-row lock
  serializes sends, the database clock determines the last-author interval, and
  idempotent replays are returned before the limit is evaluated. Only effective
  `MANAGE_MESSAGES` bypasses it (including owners/administrators); `MANAGE_CHANNELS`
  alone does not. A rejection is 429 `channel_slowmode` with `retry_at`,
  `server_time`, `retry_after_seconds` and `Retry-After`. Channel updates broadcast
  the new interval without the private reason. The composer preserves drafts,
  attachments and replies and displays a monotonic, server-relative countdown;
  failed-message retries are subject to the same handling. A new session or a
  forged client timestamp cannot bypass the server limit.
- **#73:** `GET /api/v1/servers/{server_id}/audit-logs` requires
  `VIEW_AUDIT_LOG`. Server-scoped, append-oriented entries include actor, target,
  action, timestamp and an allowlist of safe metadata. Signed cursors bind the
  server and exact filters; date filters require offsets. Moderation, roles,
  channels and invitations write server scope. The UI supports action/actor
  filters, pagination and retry, and discards stale pages after filter changes.
  Historical entries whose server cannot be established are not exposed.
- **#74:** `GET /api/v1/servers/{server_id}/bans` requires `BAN_MEMBERS`, supports
  literal identity search and signed server/search-bound cursor pagination, and
  returns active bans with permitted moderator and reason. `POST .../bans/{user_id}/unban`
  enforces target and recorded ban-time role hierarchy, audits an optional reason,
  and does not restore membership; a normal invitation permits rejoining. Legacy
  bans without a hierarchy snapshot cannot be unbanned by a delegated moderator.
  Review also hardened legacy `PATCH /servers/{id}/members/{id}`: unbanning
  there checks the same ban-time hierarchy; direct `banned -> active` is rejected,
  as is `left -> active` while an active ban persists. Membership remains left
  until a normal invite join following an authorized unban.
  The client offers a searchable, paginated list and confirmation dialog.
- **#75:** Kick, ban, unban, timeout set/remove, moderator message deletion and
  channel updates support optional validated reasons. The server normalizes
  whitespace, limits normalized length to 512 and rejects controls and bidi
  formatting. Reasons are persisted with protected moderation/audit records,
  never sent to the target in realtime events or message content. The client
  provides an optional reason input without requiring extra steps for a blank one.
- OpenAPI and generated TypeScript are synchronized. Migrations `20260928_0008`
  through `20260928_0011` include constraints/indexes and retain the ability to
  downgrade to `20260928_0007` and upgrade again without drift.

## Test Evidence

All outcomes below are self-reported local execution, not GitHub Actions
provenance. Artifact paths below are ignored local test outputs, not uploaded
logs. No credentials, cookies or raw message contents are included in this report.

```json
{
  "version": 1,
  "tests": [
    {"platform":"Linux","kind":"automated","area":"backend","command":"docker compose -p orbitchat-mod7275 -f compose.test.yaml --profile test run --build --rm backend-test sh -ec 'ruff check . && ruff format --check . && pyright && pytest -q -W error -p no:cacheprovider --cov=orbitchat --cov-branch --cov-report=term-missing'","environment":"Windows host; Docker Desktop 29.8.0 Linux engine, disposable PostgreSQL/Redis/MinIO/LiveKit test services","result":"PASS","source":"self-reported","artifact":"Local terminal result; no retained public backend log","reason":"Ruff and formatting clean (143 files), Pyright 0 errors, pytest 234 passed, total coverage 99%."},
    {"platform":"Linux","kind":"automated","area":"backend","command":"docker compose -p orbitchat-pr89-legacy-check -f compose.test.yaml --profile test run --build --rm backend-test sh -ec 'ruff check . && ruff format --check . && pyright && pytest -q -W error -p no:cacheprovider --cov=orbitchat --cov-branch --cov-report=term-missing'","environment":"Windows host; Docker Desktop Linux engine, disposable integration services; final PR #89 follow-up source including two legacy PATCH security regressions","result":"PASS","source":"self-reported","artifact":"Local terminal result; no retained public backend log","reason":"Ruff clean, 143 files formatted, Pyright 0 errors, pytest 235 passed with 99% total coverage."},
    {"platform":"Linux","kind":"automated","area":"backend","command":"docker compose -p orbitchat-pr89-legacy-check -f compose.test.yaml --profile test run --build --rm backend-test sh -ec 'ruff check . && ruff format --check . && pyright && pytest -q -W error -p no:cacheprovider --cov=orbitchat --cov-branch --cov-report=term-missing'","environment":"Windows host; Docker Desktop Linux engine; intermediate PR review repair","result":"FAIL","source":"self-reported","artifact":"Local terminal output; superseded by final 235-test PASS","reason":"One run stopped on Ruff E501 and a second on ruff format --check for two touched files; after formatting, a full run had 234 passed and one failure in the old community matrix expecting banned-to-active PATCH. The matrix was updated to unban and invite-join, and the final full command passed."},
    {"platform":"Linux","kind":"automated","area":"backend","command":"docker compose -p orbitchat-mod7275 -f compose.test.yaml --profile test run --build --rm backend-test sh -ec 'ruff check . && ruff format --check . && pyright && pytest -q -W error -p no:cacheprovider --cov=orbitchat --cov-branch --cov-report=term-missing'","environment":"Windows host; Docker Desktop Linux engine, intermediate readiness/capability test expectations","result":"FAIL","source":"self-reported","artifact":"Local terminal result; superseded by final 234-test passing run","reason":"231 passed, three failures: stale readiness migration head and a capability expectation missing view_audit_log. Tests/expected head were corrected and the complete suite then passed."},
    {"platform":"Linux","kind":"automated","area":"backend","command":"docker compose -p orbitchat-mod7275-migration-check -f compose.test.yaml --profile test run --build --rm migrate-test sh -ec 'alembic upgrade head && alembic check && alembic downgrade 20260928_0007 && alembic upgrade head && alembic check'","environment":"Windows host; Docker Desktop Linux engine and fresh disposable PostgreSQL database","result":"PASS","source":"self-reported","artifact":"Local terminal result; no retained public migration log","reason":"Fresh upgrade, rollback through all four new migrations, re-upgrade and both no-drift checks exited 0."},
    {"platform":"Windows","kind":"automated","area":"client","command":"cd client; npm run test:release","environment":"Windows PowerShell, Node/npm, Vitest capped at two workers; final source includes slowmode retry fix","result":"PASS","source":"self-reported","artifact":"client/artifacts/coverage/ (local, ignored)","reason":"Generated contracts, Prettier, ESLint and TypeScript passed; 38 files, 336/336 tests; coverage 91.07% statements, 85.17% branches, 91.24% functions, 94.51% lines."},
    {"platform":"Windows","kind":"automated","area":"client","command":"cd client; npm run test:release","environment":"Windows PowerShell; intermediate source immediately after adding the slowmode retry regression test","result":"FAIL","source":"self-reported","artifact":"Local terminal output only; superseded by final passing run","reason":"Prettier reported tests/unit/workspace-state.test.tsx; the test file was formatted and the same full command then passed."},
    {"platform":"Windows","kind":"automated","area":"client","command":"cd client; npm run test:release","environment":"Windows PowerShell; intermediate source before limiting Vitest worker count","result":"FAIL","source":"self-reported","artifact":"Local terminal output only; superseded by final passing run","reason":"Default parallel coverage intermittently exceeded five seconds on otherwise passing server-management/message-search tests; a two-worker cap passed 332 tests and was persisted before the final passing full gate."},
    {"platform":"Windows","kind":"automated","area":"client","command":"npm run test:e2e:renderer","environment":"cwd client/; Windows PowerShell with CI=1, ELECTRON_TEST_MODE=1, PLAYWRIGHT_HTML_OPEN=never; headless Chromium and deterministic renderer transport, no host GUI/media devices","result":"PASS","source":"self-reported","artifact":"Local terminal result; no retained public renderer log","reason":"5/5 renderer tests passed before the final retry-only follow-up."},
    {"platform":"Linux","kind":"automated","area":"integration","command":"node client/scripts/run-visual-stack.mjs","environment":"cwd repository root; Windows PowerShell sets ORBITCHAT_VISUAL_PLATFORM=linux, ORBITCHAT_E2E_SUITE=integration, DISABLE_TELEMETRY=1, CI=1, ELECTRON_TEST_MODE=1, PLAYWRIGHT_HTML_OPEN=never; Docker Desktop Linux/Xvfb, real API/PostgreSQL/Redis/MinIO/LiveKit and headless Playwright; final retry fix","result":"PASS","source":"self-reported","artifact":"client/artifacts/visual-stack/eb691b149a/public/lifecycle.json (local, ignored)","reason":"5/5 integration tests passed; lifecycle PASS and destroyed true. The moderation and slowmode journeys exercise two accounts against the real backend."},
    {"platform":"Linux","kind":"automated","area":"integration","command":"node client/scripts/run-visual-stack.mjs","environment":"cwd repository root; Windows PowerShell sets ORBITCHAT_VISUAL_PLATFORM=linux, ORBITCHAT_E2E_SUITE=integration, DISABLE_TELEMETRY=1, CI=1, ELECTRON_TEST_MODE=1, PLAYWRIGHT_HTML_OPEN=never; Docker Desktop Linux/Xvfb and real API after both PR #89 legacy PATCH security fixes","result":"PASS","source":"self-reported","artifact":"client/artifacts/visual-stack/095cc84bb5/public/lifecycle.json (local, ignored)","reason":"All 5/5 two-account integration tests passed; lifecycle PASS and destroyed true."},
    {"platform":"Linux","kind":"automated","area":"visual","command":"node client/scripts/run-visual-stack.mjs --grep 'moderator kicks|slowmode updates'","environment":"cwd repository root; Windows PowerShell sets ORBITCHAT_VISUAL_PLATFORM=linux, ORBITCHAT_E2E_SUITE=integration, DISABLE_TELEMETRY=1, CI=1, ELECTRON_TEST_MODE=1, PLAYWRIGHT_HTML_OPEN=never; Docker Desktop Linux/Xvfb and real backend, headless Chromium at 720px and 360px","result":"PASS","source":"self-reported","artifact":"client/artifacts/visual-stack/1110b911e9/public/integration-e2e/results/ and public/lifecycle.json (local, ignored)","reason":"2/2 tests; ban, audit and slowmode dialog screenshots at both widths saved; lifecycle PASS, destroyed true."},
    {"platform":"Linux","kind":"manual","area":"visual","command":"1. Open the six saved 720px/360px ban, audit and slowmode dialog screenshots from client/artifacts/visual-stack/1110b911e9/public/integration-e2e/results/. 2. Inspect labels, long IDs, buttons and modal bounds for overlap or clipping.","environment":"VS Code image viewer on Windows; screenshots produced by Linux Docker/Xvfb headless browser; no host GUI app launched","result":"PASS","source":"self-reported","artifact":"client/artifacts/visual-stack/1110b911e9/public/integration-e2e/results/ (local, ignored)","reason":"All six dialog screenshots were legible without overlapping controls; audit IDs wrap at 360px."},
    {"platform":"Linux","kind":"automated","area":"client","command":"docker build --file client/Dockerfile.e2e --tag orbitchat-client-e2e:issues-72-75 client; docker run --rm --network none --shm-size 1g --init --security-opt seccomp=client/scripts/chromium-seccomp.json orbitchat-client-e2e:issues-72-75","environment":"Windows host, cwd repository root; Linux Xvfb/hidden Electron with Chromium sandbox enabled, project seccomp profile, no host display/media mounts","result":"PASS","source":"self-reported","artifact":"Local terminal result; no retained public Electron log","reason":"Build exited 0; secure Electron startup passed (1 test). Native notifications spec separately skipped by its Linux image gate."},
    {"platform":"Windows","kind":"automated","area":"infrastructure","command":"docker build --file client/Dockerfile.e2e --tag orbitchat-client-e2e:issues-72-75 client","environment":"Windows PowerShell in cwd client/; Docker Desktop Linux engine; intermediate attempt","result":"FAIL","source":"self-reported","artifact":"Local terminal result; superseded by corrected root-cwd build","reason":"The relative client build context did not exist from cwd client/; the same command from repository root exited 0."},
    {"platform":"Linux","kind":"automated","area":"client","command":"docker run --rm --network none --shm-size 1g --init --security-opt seccomp=client/scripts/chromium-seccomp.json orbitchat-client-e2e:issues-72-75","environment":"Linux Docker Electron image, native notifications suite","result":"SKIPPED","source":"self-reported","artifact":"Local terminal result; no retained public Electron log","reason":"One notification test is deliberately skipped for this image; native notification behavior was not verified here."},
    {"platform":"Linux","kind":"automated","area":"client","command":"docker run --rm --network none --shm-size 1g --init orbitchat-client-e2e:issues-72-75","environment":"Linux Docker Electron image with default Docker seccomp profile; first attempt","result":"FAIL","source":"self-reported","artifact":"Local terminal result; superseded by project-seccomp passing run","reason":"Chromium could not create its sandbox namespaces under default seccomp. Retried with the repository seccomp profile, without disabling the sandbox or adding host capabilities."},
    {"platform":"Linux","kind":"automated","area":"infrastructure","command":"git -C 'i:\\orbi chat' diff --cached --binary --output=artifacts/issues-72-75/exact.patch origin/integration; docker run --rm --pull never --network none --read-only -v 'i:\\orbi chat\\artifacts\\issues-72-75\\exact.patch:/scan/exact.patch:ro' -v 'i:\\orbi chat\\artifacts\\issues-72-75:/out:rw' zricethezav/gitleaks:v8.24.2 dir --redact=100 --report-format json --report-path /out/gitleaks-exact.json /scan","environment":"Windows PowerShell, pinned cached gitleaks image on Docker Desktop Linux; only staged patch mounted read-only, network disabled","result":"PASS","source":"self-reported","artifact":"artifacts/issues-72-75/gitleaks-exact.json (local, ignored)","reason":"Exit 0, empty JSON findings array (0 leaks); no unrelated untracked directories scanned."},
    {"platform":"Windows","kind":"automated","area":"infrastructure","command":"NOT RUN: GitHub Actions Windows platform evidence jobs","environment":"PR #89 original head 5a5b7a8; GitHub-hosted Windows jobs","result":"NOT RUN","source":"self-reported","artifact":"https://github.com/socir9/OrbitChat/actions/runs/36431676159 (0 steps in every job)","reason":"GitHub marked jobs failure before executing any steps because Actions budget was exhausted; local Windows checks are listed separately. Newer PR heads require their own status observation."},
    {"platform":"Linux","kind":"automated","area":"infrastructure","command":"NOT RUN: GitHub Actions Linux backend, integration, client and evidence jobs","environment":"PR #89 original head 5a5b7a8; GitHub-hosted Linux jobs","result":"NOT RUN","source":"self-reported","artifact":"https://github.com/socir9/OrbitChat/actions/runs/36431676079, https://github.com/socir9/OrbitChat/actions/runs/36431676080, https://github.com/socir9/OrbitChat/actions/runs/36431676159, https://github.com/socir9/OrbitChat/actions/runs/36431676125 (0 steps in every job)","reason":"Four workflows were completed failure by GitHub with no executable job steps; no backend, integration, client or PR evidence check ran. Newer PR heads require their own status observation."}
  ],
  "limitations": [
    "PR text and local terminal results are self-reported, not GitHub-hosted machine provenance; remote Windows/Linux gates require actual jobs with zero exit status. For PR #89 initial SHA 5a5b7a8 all four workflows reported failure with zero steps due to Actions budget, so they are NOT RUN as tests.",
    "The Linux Electron image intentionally skips one native notification test; this work neither changes nor validates that feature.",
    "Historical audit entries whose server scope is unavailable after migration remain hidden rather than guessed; server deletion removes its scope through the foreign key.",
    "Slowmode enforces a wait between channel message creations; it does not rate-limit edits, direct messages or actions in voice channels.",
    "The moderation dialog screenshots are local ignored artifacts, not uploaded to a CI report. No host GUI, camera, microphone, screen or notification was accessed."
  ]
}
```

Focused test-driven review: a new failing client unit test exposed that retrying
an already failed message under 429 left it failed. The client now removes that
optimistic retry and shows the server-relative wait; 23/23 tests in that file
passed afterward, and the complete release and integration gates passed.
Earlier backend runs failed three readiness/capability expectations referencing
the old migration head and missing `view_audit_log`; those expectations were
corrected before the full 234-test PASS. An initial Docker build from the
`client/` working directory used a root-relative build context and failed to
resolve it; the correctly rooted build passed. Both were setup/test-expectation
failures, not claims of product PASS.

Review of PR #89 found two actual legacy member-state bypasses: equal-rank
moderators could unban with `PATCH`, and an active ban paired with a stale
`left` membership could be reactivated by the same endpoint. Both were
reproduced first (each returned 200 instead of the expected 403 or 409),
fixed with ban-time hierarchy and active-ban checks, and then re-tested. The
focused moderation module passed 20/20, full backend passed 235/235, and
Linux two-account integration passed 5/5 after the final fix. Before this
report's follow-up commit, the four workflows on PR #89's original SHA all
showed zero executed steps; they are NOT RUN as tests, not PASS. The follow-up
SHA's checks and any further review remain to be observed before merge.