# OrbitChat / Flint — Agent Instructions

## Mission

Maintain OrbitChat's backend and the native Flint clients (Windows, Linux, and Android) with correct, secure, narrowly scoped changes. Optimize for **working results, minimal unnecessary work, and clear delivery** — not the number of tests, tools, files, or reports produced.

## 1. Source of truth and startup

- Inspect `git status`, the active branch, and the requested files before editing. Do not discard or overwrite unrelated work.
- Read only documentation relevant to the task. Consult `docs/PRODUCT_REQUIREMENTS.md`, `docs/ARCHITECTURE.md`, `docs/SECURITY_AND_THREAT_MODEL.md`, `docs/TEST_STRATEGY.md`, `CONTRIBUTING.md`, relevant release runbooks, and coordination files **as applicable**, not all of them automatically.
- Prefer the current code, current release scripts, and explicit user instructions over outdated project notes. If instructions conflict, flag the conflict; do not silently ignore safety requirements.
- Android is an active client platform when the task concerns its shared code or explicitly requests an Android release. Do not assume it is permanently deferred.

## 2. Scope and task size

- **Small fix:** a localized behavior change. Inspect affected code, make the smallest patch, run focused tests, and stop. Do not run a full release pipeline unless requested.
- **Feature / multi-component change:** update the necessary components, contracts, and focused integration tests. Broaden validation only where dependencies justify it.
- **Release / deployment:** when explicitly requested, build, sign, publish, verify, and retain rollback capability for the required platforms. This necessarily takes longer than editing the code; reuse compatible build caches and parallelize independent steps when safe.
- Do not add refactors, unrelated fixes, speculative optimizations, new dependencies, or additional platforms without a concrete task-related reason. Ask before materially expanding scope.
- Identify completion criteria at the start. Once they are met and required checks finish, report and **stop**; do not start a new audit cycle.

## 3. Git and collaboration

- `main` is release-only. Target `integration` for approved changes; use a focused working branch and a reviewable PR where the task requires it. Never force-push, rewrite shared history, or merge to `main`.
- Respect existing ownership and coordination conventions (backend, client, shared contracts). Cross-component changes explicitly required by the user may span the relevant components; keep them coordinated.
- Keep commits purposeful. Use conventional commit messages where practical. Do not create extra PRs just to add reports or clean up unrelated findings.
- Prefer `git` and authenticated GitHub CLI (`gh`) for local source control, PRs, CI status, releases, and GitHub API (`gh api`). Use GitHub MCP only when it provides a concrete advantage; avoid duplicating operations across interfaces.
- Before merging or publishing, verify the target branch and status of required checks. Do not label failed, blocked, or unrun CI as passing; report any authorized override explicitly.

## 4. Testing and efficiency

- Start with the narrowest tests that prove the change: relevant unit tests, lint/format for changed files, and contract tests if an interface changed.
- Reuse successful, still-valid results. Do not repeatedly run the same unchanged test or poll CI in long loops. Use one bounded wait/recheck if needed, then report pending or blocked status.
- Run broad regression, full cross-platform matrices, graphical checks, and extensive performance tests only when required by the change, a release gate, or the user.
- Distinguish **not run**, **blocked**, **failed**, and **passed**. PASS requires a real command/process exit status of zero; never fabricate evidence.
- For native Flint UI: Playwright is for browser-based surfaces, not generic native windows. Use headless/unit checks by default; only launch a visible GUI or access camera, microphone, screen, audio, notifications, or host desktop automation with explicit user approval and suitable safety boundaries.
- Do not generate huge Cargo timing HTML files, duplicate receipts, large log snapshots, or bulky test-evidence trees unless a release gate or diagnosis specifically requires them. Keep generated files out of Git unless genuinely required.

## 5. Release, signing, and server safety

- Follow the applicable release runbook and existing update/signing trust chain. Do not replace signing identities, weaken signature checks, or publish incomplete manifests.
- Prefer verified incremental packaging over rebuilding unchanged components, but never substitute old artifacts for changed binaries.
- Preserve configuration, credentials, persistent data, published update artifacts, build caches, and rollback images/snapshots during deployments.
- Before deleting server-side client sources: identify precise paths, preview the deletion, check for active consumers, create and verify a recoverable backup, delete **only** the requested source files, then verify that services and update feeds still work. No broad `rm -rf` or deletion outside the approved scope.
- For production changes, verify service health and an actual client-facing endpoint or update-feed readback. State what was and was not independently checked.
- Never embed secrets, passwords, tokens, private keys, cookies, or sensitive traces in code, logs, documentation, PRs, or evidence. Treat security-scanner alerts as needing inspection, not automatic dismissal.

## 6. Tools, MCP, plugins, and resource use

- Use the simplest sufficient tool. For GitHub use `git`/`gh`; for local Docker use `docker`/`docker compose`; for browser tests use Playwright only when a browser is involved.
- MCP servers (including Docker Hub, GitHub, Context7, and Playwright) are **optional**. Invoke only those that add value; avoid duplicate tools and unnecessary verbose responses.
- Do not install, uninstall, enable, disable, or reconfigure plugins, MCP servers, skills, or machine-wide developer tools unless explicitly asked. Inspect third-party skills before using them.
- Keep command output bounded and focused; avoid dumping entire repositories, logs, or giant JSON responses into the context. Prefer targeted searches and filtered output.
- Set `DISABLE_TELEMETRY=1` where required by the established project workflows.

## 7. Reporting and stopping

- Meet the repository's `CONTRIBUTING.md` and PR-template Test Evidence requirements using **concise, truthful evidence**: commands, platform, exit/result, pertinent artifact paths, CI links, and limitations. Use `Test-Evidence:` commit trailers when required.
- Update coordination docs and contracts **only if the task changed their interfaces or requires it**. Avoid duplicate release reports and separate documentation PRs.
- Final response: (1) what changed, (2) focused checks and their outcomes, (3) PR/commit or artifact locations, (4) deployment/rollback state if relevant, (5) genuine blockers or unfinished work.
- Once the requested deliverables and required verification are complete, stop. Never invent extra tasks to continue working.
