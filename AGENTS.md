# OrbitChat agent guide

## Goal and required reading

Build an original Discord-like desktop MVP safely: read `docs/PRODUCT_REQUIREMENTS.md`, `docs/ARCHITECTURE.md`, `docs/SECURITY_AND_THREAT_MODEL.md`, `docs/TEST_STRATEGY.md`, and your coordination file before changes. Android is deferred.

## Branches and ownership

`main` is release-only; `integration` accepts reviewed milestones; `agent/backend` owns `server/**`, backend `infra/**`, contracts, backend CI and `docs/coordination/backend.md`; `agent/client` owns `client/**`, client CI and client coordination docs. Bootstrap owns root/shared docs and Compose. Never edit another owner’s files; record requested contract changes in `docs/coordination/client-contract-requests.md`.

## Safety and execution

Docker-first development; do not launch visible host GUIs or access host camera, microphone, screen, audio, notifications, X11/Wayland/PipeWire. Use headless tests only. Never commit secrets, bypass sandboxing, force-push, rewrite shared history, delete branches/worktrees, or merge to `main`. Use narrow MCP tools only when useful; never store credentials in MCP configuration. Inspect third-party skills before project-local installation; set `DISABLE_TELEMETRY=1`.

## Quality and truthfulness

Use conventional, reviewable commits. Run applicable tests; report their exact command and outcome. A test is successful only if actually executed and exited 0; record blockers precisely. Update coordination docs for interface changes.

## Test evidence

Every final branch/task report and PR must include the structured Test Evidence format from CONTRIBUTING.md and the PR template: exact commands/manual actions, platform/environment, outcome, artifacts, CI links when available and limitations. Explicitly record failed/skipped/not-run checks with reasons and both Windows/Linux coverage. Commit trailers reference the report with `Test-Evidence:`. Self-reported PASS is not machine proof; CI manifests must derive results from process exit status. Never upload auth tokens, cookies, passwords, raw user-data or unsanitized traces.
