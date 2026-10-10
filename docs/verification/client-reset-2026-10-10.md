# Local client reset — 2026-10-10

## Result and scope

Removed the previous desktop client and client-only source, dependencies,
packages, caches, release/signing/updater tooling and generated outputs from
`I:\orbi chat` and its three worktrees: `.worktrees/perf-native-release`,
`.worktrees/release-0.1.14`, `.kilo/worktrees/grand-glockenspiel`.
The owner explicitly authorized removing those copies. Worktrees/branches/history
were retained. Deletion inventories total **83,807 files / 16,645,681,091 logical
bytes (15.50 GiB)**. Backend/shared historical evidence was retained
within mixed artifact directories; no old application source or packages remain there.

Each `client/` now contains only `README.md` and `AGENTS.md`. Main checkout
integration instructions target preserved OpenAPI 0.8.0 and realtime v1; the
older `.kilo` worktree instructions reflect its preserved 0.7.0 contract.
No replacement technology was selected and no new application was implemented.

Removed client-only GitHub workflows and the native E2E Compose overlay.
Integration workflow retains Compose validation; backend behavioral integration
remains in the unchanged backend workflow. Shared Windows/Linux test entry points
run backend only and retain its existing coverage gate and isolated-project cleanup.
Reset historical client contract requests; no backend API change is requested.

Byte comparison confirms **972 backend/shared files are unchanged**, across all
four worktrees, including server source/migrations, contracts, infrastructure,
deployment examples, backend workflow and backend Compose definitions.
`.env`, service volumes, externally located worktrees, deployed services,
published releases and installed user profiles were not changed.

## Cleanup actions and local artifacts

Executed from the main workspace, sequentially:

```powershell
pwsh -NoProfile -File .codex/client-reset/cleanup.ps1
C:\Python312\python.exe .codex/client-reset/prepare.py
C:\Python312\python.exe .codex/client-reset/find-leftovers.py
pwsh -NoProfile -File .codex/client-reset/remove-leftovers.ps1
pwsh -NoProfile -File .codex/client-reset/clean-old-artifacts.ps1
```

Each deletion target was checked against the resolved workspace boundary and
Git/backend exclusions before removal. Scripts/inventories are local-only under
`.codex/client-reset/`: `backend-before.json`, `roots.json`,
`deletion-manifest.json`, `leftovers-manifest.json`, `artifact-removal-manifest.json`.
Preparation also updated documentation and cleared retired contract requests.

Executed tests below use the retained wrapper:
`node .github/scripts/test-evidence.mjs run <artifact.json> -- <argv>`.
The `command` field records the exact executable argument array, including Docker
mounts. Manifests derive PASS/FAIL from actual exit codes and are `local-process`.
This Markdown JSON is self-reported, per repository policy.

## Windows backend failures

Existing Windows environment: PyJWT 2.13.0; committed backend lock: 2.15.1.
The Linux image has 2.15.1 and all 189 unit/contract tests pass. Six Windows
security regression failures arise from the older installed JWT implementation;
the deployment-helper test expects POSIX 0600, which Windows does not provide.
No source or dependency change was made to the preserved backend.

- `tests.unit.test_auth_security::test_jwt_dependency_keeps_claim_checks_when_options_are_reused`
- `tests.unit.test_auth_security::test_deeply_nested_jwt_input_is_a_token_error_not_an_unhandled_recursion[header]`
- `tests.unit.test_auth_security::test_deeply_nested_jwt_input_is_a_token_error_not_an_unhandled_recursion[payload]`
- `tests.unit.test_auth_security::test_non_numeric_signed_dates_are_safe_token_errors[exp]`
- `tests.unit.test_auth_security::test_non_numeric_signed_dates_are_safe_token_errors[nbf]`
- `tests.unit.test_auth_security::test_non_numeric_signed_dates_are_safe_token_errors[iat]`
- `tests.unit.test_upload_policy_deployment::test_config_helper_exclusive_output_and_secret_free_receipt`

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "[\"C:\\\\Python312\\\\python.exe\",\"-m\",\"unittest\",\"discover\",\"-s\",\"scripts/tests\",\"-v\"]",
      "environment": "Windows 10.0.26300; PowerShell; Python 3.12.1; fake Docker probe only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/client-reset/windows-entrypoints.json",
      "details": "4 passed"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "[\"docker\",\"run\",\"--rm\",\"--network\",\"none\",\"--mount\",\"type=bind,source=I:\\\\orbi chat,target=/workspace,readonly\",\"--workdir\",\"/workspace\",\"--env\",\"DISABLE_TELEMETRY=1\",\"orbitchat-test-audit:backend\",\"python\",\"-m\",\"unittest\",\"discover\",\"-s\",\"scripts/tests\",\"-v\"]",
      "environment": "Local Docker Linux; orbitchat-test-audit:backend; Python 3.12.13; current source read-only; fake Docker probe only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/client-reset/linux-entrypoints.json",
      "details": "4 passed"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "[\"node\",\"--test\",\".github/scripts/test-evidence.test.mjs\",\".github/scripts/verify-machine-evidence.test.mjs\"]",
      "environment": "Windows; Node 22.16.0; no live GitHub API",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/client-reset/windows-evidence-tools.json",
      "details": "32 passed"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "[\"docker\",\"run\",\"--rm\",\"--network\",\"none\",\"--mount\",\"type=bind,source=I:\\\\orbi chat,target=/workspace,readonly\",\"--mount\",\"type=bind,source=I:\\\\orbi chat\\\\artifacts\\\\client-reset,target=/reports\",\"--workdir\",\"/workspace/server\",\"--env\",\"PYTHONPATH=/workspace/server/src\",\"--env\",\"DISABLE_TELEMETRY=1\",\"orbitchat-test-audit:backend\",\"pytest\",\"-q\",\"-W\",\"error\",\"-p\",\"no:cacheprovider\",\"tests/unit\",\"tests/contract\",\"--junitxml=/reports/backend-junit.xml\"]",
      "environment": "Local Docker Linux; current backend mounted read-only; network none; locked image dependencies; PyJWT 2.15.1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/client-reset/linux-backend.json",
      "details": "189 unit/contract tests passed"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "backend",
      "command": "[\".venv/Scripts/python.exe\",\"-m\",\"pytest\",\"-q\",\"-W\",\"error\",\"-p\",\"no:cacheprovider\",\"tests/unit\",\"tests/contract\",\"--junitxml=../artifacts/client-reset/windows-backend-junit.xml\"]",
      "environment": "Windows; cwd=server; existing server/.venv; Python 3.12.1; PyJWT 2.13.0",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/client-reset/windows-backend.json",
      "reason": "182 passed, 7 failed: stale PyJWT 2.13.0 differs from lock 2.15.1 (six failures); Windows does not implement POSIX 0600 mode (one failure). Backend source/dependencies were not modified."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "[\"docker\",\"compose\",\"--env-file\",\".env.example\",\"-f\",\"compose.yaml\",\"config\",\"--quiet\"]",
      "environment": "Windows Docker CLI/Compose; .env.example; config-only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/client-reset/compose-development.json",
      "details": "Compose validation passed; services not started"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "[\"docker\",\"compose\",\"--env-file\",\".env.example\",\"-f\",\"compose.yaml\",\"-f\",\"compose.test.yaml\",\"config\",\"--quiet\"]",
      "environment": "Windows Docker CLI/Compose; .env.example; config-only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/client-reset/compose-tests.json",
      "details": "Combined development/test Compose validation passed"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "[\"pwsh\",\"-NoProfile\",\"-File\",\".codex/client-reset/verify.ps1\"]",
      "environment": "Windows PowerShell; saved before-reset file fingerprints; four worktrees",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/client-reset/preservation.json",
      "details": "972 backend/shared files byte-identical; worktree metadata present; protected Git diff empty; new client directories contain only two instruction files"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "[\"C:\\\\Python312\\\\python.exe\",\"-m\",\"unittest\",\"discover\",\"-s\",\"scripts/tests\",\"-v\"]",
      "environment": "Windows; before changing test-all scripts; intentional regression RED",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/client-reset/test-entrypoints-red.json",
      "reason": "Expected failure (3 Docker calls instead of backend-only 2); subsequent green runs pass on Windows and Linux"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "[\"pwsh\",\"-NoProfile\",\"-File\",\".codex/client-reset/verify.ps1\"]",
      "environment": "Final Windows PowerShell readback after cleanup/documentation/report preparation",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/client-reset/final-preservation.json",
      "details": "972 unchanged backend/shared files; four worktrees; documentation-only client; Git diff --check passed"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "[\"node\",\".github/scripts/test-evidence.mjs\",\"validate\",\".codex/client-reset/report-event.json\"]",
      "environment": "Windows Node; local PR-event fixture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/client-reset/report-format.json",
      "details": "Structured Test Evidence report validated; structure validation does not authenticate claims"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "NOT RUN: replacement client build/UI/package/media tests",
      "environment": "local reset only",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none - not run",
      "reason": "Previous client removed; replacement implementation/framework not selected."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "NOT RUN: replacement client build/UI/package/media tests",
      "environment": "local reset only",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none - not run",
      "reason": "Previous client removed; replacement implementation/framework not selected."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "integration",
      "command": "pwsh -NoProfile -File scripts/test-all.ps1 OR sh scripts/test-all.sh (full service-backed coverage suite)",
      "environment": "Fresh Compose project would start PostgreSQL/Redis/MinIO/LiveKit",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none - not run",
      "reason": "Backend source/contracts unchanged; scoped unit/contract and entry-point tests executed. No service-backed full suite, migration or 90% coverage acceptance claimed."
    }
  ],
  "limitations": [
    "All results are local. GitHub CI NOT RUN; no CI URL, push, commit, merge, deployment or release publication.",
    "Windows existing backend venv has seven failures detailed below; Linux unit/contracts passed. No backend repair is part of this reset.",
    "Wrapper platform is win32 for Docker commands because the process launched by the wrapper is the Windows Docker CLI; the test child runs in Linux as described in environment.",
    "Filesystem deletion covers this workspace and three worktrees within it. External worktrees, global Rust/npm/Docker caches, installed applications and user profiles are outside scope.",
    "Git history/metadata remain; historical versions can still be restored. Backend/shared historical evidence remains in mixed report directories.",
    "Deleted byte totals are logical file sizes from the deletion inventory, not measured physical free-space gain.",
    "No visible GUI, host media, hardware, installed-platform or production validation performed."
  ]
}
```
