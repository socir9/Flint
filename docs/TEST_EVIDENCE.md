# Test evidence infrastructure — #16

Implemented structured PR evidence and process-generated manifests. Structure validation does not authenticate manual claims or pasted CI links. No local commit hook was installed; contributors use a concise Test-Evidence trailer referring to this format.

## Test Evidence

```json
{"version":1,"tests":[{"platform":"Windows","kind":"automated","area":"infrastructure","command":"node .github/scripts/test-evidence.mjs run evidence/test-evidence-validator.json -- node --test .github/scripts/test-evidence.test.mjs","environment":"Windows native Node, isolated bootstrap worktree","result":"PASS","source":"self-reported","artifact":"evidence/test-evidence-validator.json"},{"platform":"Linux","kind":"automated","area":"infrastructure","command":"node --test .github/scripts/test-evidence.test.mjs","environment":"GitHub Actions ubuntu-24.04","result":"NOT RUN","source":"self-reported","artifact":"none — not pushed","reason":"Workflow configured; GitHub run requires a later authorized push"}],"limitations":["12 validator/process tests passed locally. GitHub workflow and branch protection have not been executed/configured remotely."]}
```
# Machine evidence after the c74ea7a audit

The old structural-only handling of `ci-produced` PR claims is superseded.
All PR entries must use `self-reported`. Machine authority follows:
execution wrapper -> v2 JSON manifest -> current-run artifact -> platform verifier
-> GitHub API run/attempt/job/artifact checks -> aggregate platform status.

The verifier never reads PR text. It requires the exact checkout SHA and source
SHA (separate for pull-request merge builds), repository, workflow, run, attempt,
job name/id mapping, native platform, suite, allowlisted command, process exit,
time interval and uploaded artifacts. Missing run/job/artifact/API permissions,
wrong SHA/platform, manual claims and substituted commands fail closed.
Artifacts are downloaded by the pinned Actions action from the current run, not
from an arbitrary URL in a report. Required checks and protected workflow review
remain external configuration. Local adversarial tests use explicit API fixtures;
they do not constitute actual GitHub CI execution.

API references: https://docs.github.com/en/rest/actions/workflow-runs and
https://docs.github.com/en/rest/actions/artifacts.

Local validation, 2026-09-08: `rtk node --test .github/scripts/test-evidence.test.mjs .github/scripts/verify-machine-evidence.test.mjs`
exited 0 on native Windows: 31 tests. API identity tests use fixtures; genuine
wrapper subprocesses execute locally. Live CI/API aggregation is NOT RUN.
