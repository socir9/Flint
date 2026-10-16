# Source review: authentication and realtime — 2026-10-16

Reviewed source on `integration` at `fffe06dfc151c8d44c6412eaaab2784119732c11`, with the earlier integration fixes retained on the working branch. This review followed the authentication, messages, upload authorization, realtime delivery and native conversation/cache paths; it was not a review limited to PR #212. Four additional defects were reproduced and fixed. This is a bounded source review, not an exhaustive security or performance certification.

## Findings and fixes

| Priority | Defect and reproduction | Fix and regression |
| --- | --- | --- |
| P1 | `AuthService.change_password` verified an ORM-cached hash before acquiring a user lock. Two already authenticated requests could execute sequentially and the stale request, using the previous password, overwrote the completed change. | Reload the locked user with `populate_existing=True`; when the hash changed, verify the supplied password against the current hash before any mutation. The two-session regression rejects the stale change and verifies that the first new password remains valid. |
| P1 | `AuthService.login` could pause after checking a password, then mint a session after another request changed that password. When Argon2 rehashing was required, it could also write the old password back. | Before session creation/rehashing, lock and refresh the user and recheck changed credentials and account state. Two synchronized regressions cover login with and without rehashing; both reject the old password and preserve the new hash. Normal Argon2 verification remains outside the row lock. |
| P2 | Queued `user.profile_updated` events bypassed delivery authorization. After either party blocked the other, REST profile reads returned 404 while an already queued event still exposed the profile. | Apply the active-account and bidirectional-block boundary immediately before delivery. Denied payloads become empty heartbeats preserving event ID/sequence. Parameterized tests cover both block directions, the allowed pre-block/self/unblocked controls, and disabled accounts. |
| P2 | A quoted refresh cookie containing a non-ASCII character reached `hash_refresh_token`, whose ASCII encoding raised `UnicodeEncodeError`; the endpoint returned 500. | Treat this malformed credential as `401 invalid_refresh_token`. The API regression sends an ASCII wire cookie whose quoted octal escape decodes to a non-ASCII character. |

No schema, HTTP/realtime contract or deployment changes are needed. Existing clients already acknowledge and ignore durable heartbeat envelopes.

## Validation and limits

The four authentication cases and two profile-block cases failed against the pre-fix implementation. All six pass with the modified source mounted read-only into the prepared backend image. Two earlier setup attempts failed because this environment checks out source/test directories as root-only; readable task-owned copies were mounted instead, without changing the checkout permissions. Those setup failures are retained separately from the reproduced defects.

Process receipts, staged copies and generated timing summaries stay in `work/code-audit/`; raw authentication traces and generated logs are not committed. Evidence below is self-reported local execution, not authenticated hosted CI. Storage integration needs MinIO and was not included. Native GUI, Windows and Android acceptance were not performed in this backend-only follow-up.

The broader unit/authentication/WebSocket/profile selection produced **248 passes**; only build-cache checks failed on missing repository fixture files in the prepared image. After staging the Dockerfile/context metadata as readable, read-only fixtures, both affected test items passed in focused reruns. The six focused regressions and the broader runs overlap; their counts are not added. The two profile-block cases are included in the broader run. Ruff, format, focused Pyright and whitespace checks passed.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "docker --host=unix:///var/run/docker.sock compose -p orbitchat-cloud-test -f compose.test.yaml -f /workspace/orbitchat-cloud/compose.override.yaml run --rm --no-deps --no-TTY --volume /workspace/OrbitChat/server/src:/app/src:ro --volume /workspace/OrbitChat/server/tests:/app/tests:ro -e PYTHONPATH=/app/src backend-test pytest -q tests/integration/test_auth_races.py --tb=short",
      "environment": "Managed Linux x86_64; Python 3.12 API/unit tests in isolated prepared backend Docker image with PostgreSQL/Redis/LiveKit; changed modules/tests staged as readable copies and mounted read-only; Ruff/Pyright via uv on host; DISABLE_TELEMETRY=1",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/auth-realtime-source-review-2026-10-16.md",
      "exit_code": 1,
      "reason": "Setup failed: source/test checkout directories are root-only and unreadable by backend UID 10001. No application regression result from this attempt."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "docker --host=unix:///var/run/docker.sock compose -p orbitchat-cloud-test -f compose.test.yaml -f /workspace/orbitchat-cloud/compose.override.yaml run --rm --no-deps --no-TTY --volume /workspace/OrbitChat/server/tests/integration/test_auth_races.py:/app/tests/integration/test_auth_races.py:ro backend-test pytest -q tests/integration/test_auth_races.py --tb=short",
      "environment": "Managed Linux x86_64; Python 3.12 API/unit tests in isolated prepared backend Docker image with PostgreSQL/Redis/LiveKit; changed modules/tests staged as readable copies and mounted read-only; Ruff/Pyright via uv on host; DISABLE_TELEMETRY=1",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/auth-realtime-source-review-2026-10-16.md",
      "exit_code": 2,
      "reason": "Collection failed: newly added test file was root-only. Task-owned readable copies were staged for subsequent runs, without changing checkout permissions."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "docker --host=unix:///var/run/docker.sock compose -p orbitchat-cloud-test -f compose.test.yaml -f /workspace/orbitchat-cloud/compose.override.yaml run --rm --no-deps --no-TTY --volume /workspace/OrbitChat/work/code-audit/runtime/test_auth_races.py:/app/tests/integration/test_auth_races.py:ro backend-test pytest -q tests/integration/test_auth_races.py --tb=short",
      "environment": "Managed Linux x86_64; Python 3.12 API/unit tests in isolated prepared backend Docker image with PostgreSQL/Redis/LiveKit; changed modules/tests staged as readable copies and mounted read-only; Ruff/Pyright via uv on host; DISABLE_TELEMETRY=1",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/auth-realtime-source-review-2026-10-16.md",
      "exit_code": 1,
      "reason": "Four pre-fix regressions failed: stale password change, login racing a password change (with and without rehash), and non-ASCII refresh cookie."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "docker --host=unix:///var/run/docker.sock compose -p orbitchat-cloud-test -f compose.test.yaml -f /workspace/orbitchat-cloud/compose.override.yaml run --rm --no-deps --no-TTY --volume /workspace/OrbitChat/work/code-audit/runtime/test_realtime_remediation.py:/app/tests/integration/test_realtime_remediation.py:ro backend-test pytest -q tests/integration/test_realtime_remediation.py::test_queued_profile_update_is_redacted_after_either_direction_of_block --tb=short",
      "environment": "Managed Linux x86_64; Python 3.12 API/unit tests in isolated prepared backend Docker image with PostgreSQL/Redis/LiveKit; changed modules/tests staged as readable copies and mounted read-only; Ruff/Pyright via uv on host; DISABLE_TELEMETRY=1",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/auth-realtime-source-review-2026-10-16.md",
      "exit_code": 1,
      "reason": "Both pre-fix block-direction cases failed: queued profile data remained visible despite REST returning 404."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "docker --host=unix:///var/run/docker.sock compose -p orbitchat-cloud-test -f compose.test.yaml -f /workspace/orbitchat-cloud/compose.override.yaml run --rm --no-deps --no-TTY --volume /workspace/OrbitChat/work/code-audit/runtime/test_auth_races.py:/app/tests/integration/test_auth_races.py:ro --volume /workspace/OrbitChat/work/code-audit/runtime/test_realtime_remediation.py:/app/tests/integration/test_realtime_remediation.py:ro --volume /workspace/OrbitChat/work/code-audit/runtime/service.py:/app/src/orbitchat/auth/service.py:ro --volume /workspace/OrbitChat/work/code-audit/runtime/authorization.py:/app/src/orbitchat/realtime/authorization.py:ro backend-test pytest -q tests/integration/test_auth_races.py tests/integration/test_realtime_remediation.py::test_queued_profile_update_is_redacted_after_either_direction_of_block --tb=short",
      "environment": "Managed Linux x86_64; Python 3.12 API/unit tests in isolated prepared backend Docker image with PostgreSQL/Redis/LiveKit; changed modules/tests staged as readable copies and mounted read-only; Ruff/Pyright via uv on host; DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/auth-realtime-source-review-2026-10-16.md",
      "exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "docker --host=unix:///var/run/docker.sock compose -p orbitchat-cloud-test -f compose.test.yaml -f /workspace/orbitchat-cloud/compose.override.yaml run --rm --no-deps --no-TTY --volume /workspace/OrbitChat/work/code-audit/runtime/test_auth_races.py:/app/tests/integration/test_auth_races.py:ro --volume /workspace/OrbitChat/work/code-audit/runtime/test_realtime_remediation.py:/app/tests/integration/test_realtime_remediation.py:ro --volume /workspace/OrbitChat/work/code-audit/runtime/service.py:/app/src/orbitchat/auth/service.py:ro --volume /workspace/OrbitChat/work/code-audit/runtime/authorization.py:/app/src/orbitchat/realtime/authorization.py:ro backend-test pytest -q tests/unit tests/integration/test_auth_api.py tests/integration/test_realtime.py tests/integration/test_realtime_remediation.py tests/integration/test_public_profiles.py::test_public_appearance_and_private_presence_are_separate --tb=short",
      "environment": "Managed Linux x86_64; Python 3.12 API/unit tests in isolated prepared backend Docker image with PostgreSQL/Redis/LiveKit; changed modules/tests staged as readable copies and mounted read-only; Ruff/Pyright via uv on host; DISABLE_TELEMETRY=1",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/auth-realtime-source-review-2026-10-16.md",
      "exit_code": 1,
      "reason": "248 passed; build-cache tests failed because /app/.dockerignore, /app/Dockerfile and /app/Dockerfile.test are absent from the prepared image. Three reported failures include two unittest subtest failures. The two affected test items eventually passed after staging the Dockerfile and metadata fixtures read-only; no application-source failure occurred."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "docker --host=unix:///var/run/docker.sock compose -p orbitchat-cloud-test -f compose.test.yaml -f /workspace/orbitchat-cloud/compose.override.yaml run --rm --no-deps --no-TTY --volume /workspace/OrbitChat/work/code-audit/runtime/Dockerfile:/app/Dockerfile:ro --volume /workspace/OrbitChat/work/code-audit/runtime/Dockerfile.test:/app/Dockerfile.test:ro --volume /workspace/OrbitChat/work/code-audit/runtime/.dockerignore:/app/.dockerignore:ro backend-test pytest -q tests/unit/test_build_cache.py --tb=short",
      "environment": "Managed Linux x86_64; Python 3.12 API/unit tests in isolated prepared backend Docker image with PostgreSQL/Redis/LiveKit; changed modules/tests staged as readable copies and mounted read-only; Ruff/Pyright via uv on host; DISABLE_TELEMETRY=1",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "docs/verification/auth-realtime-source-review-2026-10-16.md",
      "exit_code": 1,
      "reason": "The Dockerfile invariant test and its two subtests passed after mounting Dockerfiles. The context invariant still failed on missing/inaccessible metadata fixtures (pyproject.toml, uv.lock, README.md or LICENSE); rerun only that test with readable copies mounted."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "docker --host=unix:///var/run/docker.sock compose -p orbitchat-cloud-test -f compose.test.yaml -f /workspace/orbitchat-cloud/compose.override.yaml run --rm --no-deps --no-TTY --volume /workspace/OrbitChat/work/code-audit/runtime/.dockerignore:/app/.dockerignore:ro --volume /workspace/OrbitChat/work/code-audit/runtime/pyproject.toml:/app/pyproject.toml:ro --volume /workspace/OrbitChat/work/code-audit/runtime/uv.lock:/app/uv.lock:ro --volume /workspace/OrbitChat/work/code-audit/runtime/README.md:/app/README.md:ro --volume /workspace/OrbitChat/work/code-audit/runtime/LICENSE:/app/LICENSE:ro backend-test pytest -q tests/unit/test_build_cache.py::DockerBuildCacheTests::test_context_excludes_local_cache_and_credentials_not_test_sources --tb=short",
      "environment": "Managed Linux x86_64; Python 3.12 API/unit tests in isolated prepared backend Docker image with PostgreSQL/Redis/LiveKit; changed modules/tests staged as readable copies and mounted read-only; Ruff/Pyright via uv on host; DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/auth-realtime-source-review-2026-10-16.md",
      "exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "uv run --directory server ruff check src/orbitchat/auth/service.py src/orbitchat/realtime/authorization.py tests/integration/test_auth_races.py tests/integration/test_realtime_remediation.py",
      "environment": "Managed Linux x86_64; Python 3.12 API/unit tests in isolated prepared backend Docker image with PostgreSQL/Redis/LiveKit; changed modules/tests staged as readable copies and mounted read-only; Ruff/Pyright via uv on host; DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/auth-realtime-source-review-2026-10-16.md",
      "exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "uv run --directory server ruff format --check src/orbitchat/auth/service.py src/orbitchat/realtime/authorization.py tests/integration/test_auth_races.py tests/integration/test_realtime_remediation.py",
      "environment": "Managed Linux x86_64; Python 3.12 API/unit tests in isolated prepared backend Docker image with PostgreSQL/Redis/LiveKit; changed modules/tests staged as readable copies and mounted read-only; Ruff/Pyright via uv on host; DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/auth-realtime-source-review-2026-10-16.md",
      "exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "uv run --directory server pyright src/orbitchat/auth/service.py src/orbitchat/realtime/authorization.py",
      "environment": "Managed Linux x86_64; Python 3.12 API/unit tests in isolated prepared backend Docker image with PostgreSQL/Redis/LiveKit; changed modules/tests staged as readable copies and mounted read-only; Ruff/Pyright via uv on host; DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/auth-realtime-source-review-2026-10-16.md",
      "exit_code": 0
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "git diff --check",
      "environment": "Managed Linux x86_64; Python 3.12 API/unit tests in isolated prepared backend Docker image with PostgreSQL/Redis/LiveKit; changed modules/tests staged as readable copies and mounted read-only; Ruff/Pyright via uv on host; DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "docs/verification/auth-realtime-source-review-2026-10-16.md",
      "exit_code": 0
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "backend",
      "command": "pytest -q tests/integration/test_auth_races.py tests/integration/test_realtime_remediation.py",
      "environment": "No Windows execution environment attached",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none — not run",
      "reason": "Only Linux is available. This follow-up changes backend Python, with no native client change."
    }
  ],
  "limitations": [
    "Local evidence is self-reported and does not establish hosted CI provenance.",
    "MinIO/storage integration, native GUI, Windows and Android acceptance were not run.",
    "The broad regression initially lacked readable repository build fixtures; only failing test items were rerun as Dockerfile/context metadata fixtures were staged and mounted read-only. Successful application tests were not repeated.",
    "No deployment, merge, signing, budget or workflow settings changed."
  ]
}
```
