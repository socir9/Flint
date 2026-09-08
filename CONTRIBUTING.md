# Contributing

Follow AGENTS.md ownership and conventional commits. Do not push or merge to main without explicit authorization.

Every completed task and PR includes `## Test Evidence` using the JSON format in `.github/pull_request_template.md`. Record exact executable commands (or numbered manual actions), OS, environment, outcome, artifact/report reference and limitations. Separate automated/manual and backend/client/integration/visual entries. Acknowledge Windows and Linux even when one is NOT RUN. FAIL, SKIPPED and NOT RUN require reasons. Never replace unavailable results with PASS.

Commit messages use a concise trailer: `Test-Evidence: <tracked report path or CI run URL>`. The referenced report contains the same structured evidence and identifies tested code/commands; do not put logs or credentials into commit messages. No mandatory local hook is installed: merges, fixes and offline development remain usable. Reviewers check the trailer/reference; CI validates PR report structure and separately records child-process exit results. Historical commits are not rewritten.

The format check does not verify manual truth or authenticate a pasted CI URL. Machine manifests come from `.github/scripts/test-evidence.mjs run <output.json> -- <executable> <args...>` and record actual exit code, platform, timestamps and available workflow/job/SHA/run identity. A manifest from a local run is labeled local-process. GitHub's job status and uploaded artifact provide CI provenance, not a contributor-written PASS field.

Validate the PR event with `node .github/scripts/test-evidence.mjs validate event.json`; exercise the validator with `node --test .github/scripts/test-evidence.test.mjs`. Graphical/integration work must link actual CI reports and sanitized artifacts when CI has run. Until then, explicitly state CI NOT RUN and reference local evidence. Root/shared tooling is bootstrap-owned; client integration remains client-owned.
# Automated evidence authority

PR text is always SELF-REPORTED, even when it links an automated run. A PR must not
label its own entries `ci-produced`. The platform evidence jobs consume only
wrapper-generated manifests from the current Actions run, match SHA/repository,
run attempt, job, platform, suite and approved command, and verify successful jobs
and nonexpired artifacts against the GitHub API. Missing API context fails closed.
Manual evidence is never promoted. The structure check is not the machine gate.

Protect workflow/evidence-policy changes through review and required checks.
This is execution provenance within GitHub's trust boundary, not a claim that
arbitrary contributor-controlled test code or a compromised runner is truthful.
