# Issues 43–46: message search

2026-09-26. Branch `feat/issues-43-46` from `integration` at `a36835f`.

## Implementation

- **#43 text search:** `GET /messages/search` (`MessageSearchService`). It searches non-deleted messages across every DM the caller takes part in and every non-category channel where the caller has VIEW_CHANNEL. Channel permissions are evaluated per server, and overrides are loaded in batches. The per-channel rule is `channel_permissions()`, extracted from `evaluate_permissions`. Matching is case-insensitive `ILIKE` with literal `%`/`_`/`\`. Results are newest first, with 1–50 per page and a signed cursor bound to the filters. Each result carries scope, server, masked author (inactive or blocked → null), timestamp, a ≤200-character plain-text excerpt and an attachment count. The client panel opens from the conversation header. Activating a result navigates to `?message=` in the right scope. If the message is not loaded, the timeline pages back through older history (at most 20 pages), then scrolls to the message, focuses it and highlights it. A message that cannot be found shows as unavailable.
- **#44 author:** `author_id` filter. The From combobox looks people up by display name or `@username` and always shows the username, so two people with the same display name stay distinguishable. The chosen person appears as a removable chip.
- **#45 scope:** `channel_id` or `conversation_id`; setting both is rejected. An inaccessible scope returns the standard 404. The scope selector defaults to the current conversation and also offers "all" plus every loaded DM and text channel.
- **#46 dates:** `after` is inclusive and `before` is exclusive. Both must carry an explicit UTC offset; naive values get 422. The client turns inclusive local calendar days into UTC ISO times (local midnight to the next local midnight) and shows the IANA zone and current offset.
- **Performance:** migration `20260926_0006` adds `pg_trgm` and three indexes: a partial trigram GIN on `content`, `(scope_key, created_at, id)` and `(author_id, created_at, id)`. A test runs `EXPLAIN` on each search predicate and checks that the plan uses these indexes.
- **Contracts:** OpenAPI export plus the generated client types; see CR-012.
- **Pre-existing E2E drift fixed:** the renderer and real-stack specs assumed the composer clears before the server confirms a send. #41 intentionally keeps the draft until then, so the specs now scope their text lookups to the message history and wait for the composer to empty.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {"platform":"Linux","kind":"automated","area":"backend","command":"docker compose -p orbitchat-4346v -f compose.test.yaml --profile test run --rm --build backend-test sh -c \"ruff check . && ruff format --check . && pyright && alembic check && alembic downgrade base && alembic upgrade head && alembic check && pytest -q\"","environment":"Docker 29.8.0 Linux engine; PostgreSQL/Redis/MinIO/LiveKit test services","result":"PASS","source":"self-reported","artifact":"artifacts/issues-43-46/backend.log (203 passed)"},
    {"platform":"Windows","kind":"automated","area":"client","command":"npm --prefix client test; typecheck; lint; format:check; contracts:check; build; test:packaging","environment":"Windows 11, Node 24","result":"PASS","source":"self-reported","artifact":"artifacts/issues-43-46/*.log (177 tests)"},
    {"platform":"Windows","kind":"automated","area":"client","command":"npm --prefix client run test:e2e:renderer","environment":"Windows 11, headless Chromium","result":"PASS","source":"self-reported","artifact":"artifacts/issues-43-46/renderer-e2e.log (5 passed)"},
    {"platform":"Windows","kind":"automated","area":"client","command":"CI=1 ELECTRON_TEST_MODE=1 PLAYWRIGHT_HTML_OPEN=never npm --prefix client run test:e2e:electron","environment":"Windows 11, hidden Electron window","result":"PASS","source":"self-reported","artifact":"artifacts/issues-43-46/electron-e2e.log"},
    {"platform":"Linux","kind":"automated","area":"integration","command":"ORBITCHAT_VISUAL_PLATFORM=linux ORBITCHAT_E2E_SUITE=integration node client/scripts/run-visual-stack.mjs","environment":"Docker Linux, real API/PostgreSQL/MinIO/LiveKit","result":"PASS","source":"self-reported","artifact":"artifacts/issues-43-46/integration-e2e.log (2 passed)"},
    {"platform":"Linux","kind":"automated","area":"visual","command":"ORBITCHAT_VISUAL_PLATFORM=linux ORBITCHAT_VISUAL_NEGATIVE=1 node client/scripts/run-visual-stack.mjs --project=dark-desktop","environment":"Docker Linux, two production Electron clients, real backend","result":"PASS","source":"self-reported","artifact":"artifacts/issues-43-46/visual-linux.log; message-search-evidence.json, message-search-results.png, message-search-empty.png"},
    {"platform":"Windows","kind":"automated","area":"visual","command":"ORBITCHAT_VISUAL_NEGATIVE=1 node client/scripts/run-visual-stack.mjs --project=dark-desktop","environment":"Windows 11, hidden Electron, native disposable services","result":"PASS","source":"self-reported","artifact":"artifacts/issues-43-46/visual-windows.log"}
  ],
  "limitations": [
    "GitHub CI NOT RUN: GitHub Actions free quota/budget exhausted; jobs are not assigned a runner.",
    "Two-character queries cannot use the trigram index; they rely on the scope/time index with LIMIT.",
    "No large-dataset load benchmark; index use is verified with EXPLAIN only."
  ]
}
```
