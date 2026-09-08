# PR #33 CI repairs

Starting commit: b6e8427. Target remains integration. User explicitly authorized backend and shared integration-workflow repairs. No unrelated local changes, main merge, settings, runners or secrets are modified.

## Root causes and changes

The reported 24 failures include duplicated push/PR jobs and dependent gates. Two skips are the optional GPU job in both runs.

- Client audits: patched react-router-dom 7.18.1 to 7.18.3 and js-yaml 4.3.0 to 4.3.2; refreshed vulnerable transitive lockfile entries with non-major npm audit fix. No audit threshold/exclusion changed.
- Backend audit: only aiohttp 3.14.1 to 3.14.3 and pip 26.1.2 to 26.2.1 updated in uv.lock. Strict audit now passes.
- Real direct-media test: old shared workflow provided a plain ws loopback endpoint without the controlled TLS/media networking used by the working graphical suite. The caller failed and dismissed the incoming dialog before the callee could accept. Reused the same disposable orchestrator with integration suite selection, production CSP, generated certificate SPKI, real services and isolated network. Both existing tests now pass; no timeout increase, assertion removal or media/API mock. Sanitized public artifacts replace raw integration trace uploads.
- AppImage startup: downloaded fatal log explicitly requires root ownership and mode4755 on extracted chrome-sandbox. Prepare that exact disposable helper and verify its metadata before launching. No --no-sandbox, global kernel or AppArmor changes. Startup failures now include the terminating signal and log location.

Regression test: service integration shares isolated TLS media and sanitized cleanup orchestration. Existing platform independence, evidence anti-fabrication and isolated signing checks remain enforced.

## Limitations and failed setup attempts

Windows visual/media still requires an ephemeral Windows runner with a Linux Docker engine. Hosted windows-2022 does not satisfy the existing prerequisite; no runner configuration change is authorized. Actual GPU execution remains BLOCKED. GitGuardian's potential-secret finding remains unadjudicated: check API did not provide a file location. These are not waived or marked PASS.

Local invocation corrections are retained: initial Windows Vitest ran from repository root and failed path-based tests; rerun from client passed152/152. Initial Linux focused mounting omitted /client and failed4 ENOENT cases; correct read-only mount passed52/52. Nonroot backend audit attempts could not create default uv/platformdirs caches; ephemeral UV_CACHE_DIR and XDG_CACHE_HOME resolved setup and the strict audit passed. Dependency installation/audit used host Node24 with an engine warning; all Windows test execution used explicit Node22.23.1.

Full backend integration/security suite and Ubuntu package lifecycle must be checked in new CI. Local unit or fixture results are not live CI evidence. Issues #15, #16, #18 remain PARTIAL; #17 PARTIAL/BLOCKED until required execution and enforcement. Complete cross-process paths remain NOT VERIFIED BY GRAPHIFY.

## Test Evidence

```json
{
  "version": 1,
  "limitations": [
    "All entries are self-reported local evidence.",
    "Post-push CI must be assessed independently; Windows runner, GPU and required-check enforcement remain external blockers."
  ],
  "tests": [
    {
      "artifact": "artifacts/pr33-repair/windows-vitest-correct-cwd.log; 152/152",
      "platform": "Windows",
      "source": "self-reported",
      "environment": "Native Windows x64, Node22.23.1, cwd client",
      "kind": "automated",
      "result": "PASS",
      "command": "rtk C:/Users/scr/AppData/Local/npm-cache/_npx/d295cebdb7c54afe/node_modules/node/bin/node.exe node_modules/vitest/vitest.mjs run",
      "area": "client"
    },
    {
      "artifact": "artifacts/pr33-repair/linux-vitest.log; 152/152",
      "platform": "Linux",
      "source": "self-reported",
      "environment": "Actual Debian Linux container, Node22.23.1",
      "kind": "automated",
      "result": "PASS",
      "command": "rtk docker run --rm --entrypoint node orbitchat-visual:e5af5d8ca5 node_modules/vitest/vitest.mjs run",
      "area": "client"
    },
    {
      "artifact": "artifacts/pr33-repair/focused-windows.log; 52/52",
      "platform": "Windows",
      "source": "self-reported",
      "environment": "Native Windows Node22.23.1",
      "kind": "automated",
      "result": "PASS",
      "command": "rtk C:/Users/scr/AppData/Local/npm-cache/_npx/d295cebdb7c54afe/node_modules/node/bin/node.exe --test .github/scripts/test-evidence.test.mjs .github/scripts/verify-machine-evidence.test.mjs client/scripts/render-profile.test.mjs client/scripts/workflow-contract.test.mjs client/scripts/package-output.test.mjs",
      "area": "infrastructure"
    },
    {
      "artifact": "artifacts/pr33-repair/focused-linux-final.log; 52/52",
      "platform": "Linux",
      "source": "self-reported",
      "environment": "Actual Debian Linux Node22.23.1; integrated files mounted read-only",
      "kind": "automated",
      "result": "PASS",
      "command": "rtk docker run --rm --mount 'type=bind,source=I:/orbi chat/.github,target=/.github,readonly' --mount 'type=bind,source=I:/orbi chat/client,target=/client,readonly' --mount 'type=bind,source=I:/orbi chat/client/scripts,target=/app/scripts,readonly' --mount 'type=bind,source=I:/orbi chat/client/package.json,target=/app/package.json,readonly' --entrypoint node orbitchat-visual:e5af5d8ca5 --test /.github/scripts/test-evidence.test.mjs /.github/scripts/verify-machine-evidence.test.mjs scripts/render-profile.test.mjs scripts/workflow-contract.test.mjs scripts/package-output.test.mjs",
      "area": "infrastructure"
    },
    {
      "artifact": "artifacts/pr33-repair/integration-rerun.log; client/artifacts/visual-stack/e5af5d8ca5/public; 2/2 tests; lifecycle destroyed=true",
      "platform": "Linux",
      "source": "self-reported",
      "environment": "Windows orchestration; actual Linux API/Postgres/Redis/MinIO/LiveKit/TLS proxy/Chromium containers",
      "kind": "automated",
      "result": "PASS",
      "command": "CI=1 DISABLE_TELEMETRY=1 ORBITCHAT_VISUAL_PLATFORM=linux ORBITCHAT_E2E_SUITE=integration rtk C:/Users/scr/AppData/Local/npm-cache/_npx/d295cebdb7c54afe/node_modules/node/bin/node.exe client/scripts/run-visual-stack.mjs",
      "area": "integration"
    },
    {
      "artifact": "artifacts/pr33-repair/backend-build.log; backend-unit.log; 109/109",
      "platform": "Linux",
      "source": "self-reported",
      "environment": "Actual Alpine Linux Python3.12.13",
      "kind": "automated",
      "result": "PASS",
      "command": "rtk docker build -f server/Dockerfile.test -t orbitchat-pr33-backend:repair server; rtk docker run --rm orbitchat-pr33-backend:repair pytest -q tests/unit",
      "area": "backend"
    },
    {
      "artifact": "artifacts/pr33-repair/backend-audit-pass.log; no known vulnerabilities",
      "platform": "Linux",
      "source": "self-reported",
      "environment": "Actual Alpine Linux",
      "kind": "automated",
      "result": "PASS",
      "command": "rtk docker run --rm -e UV_CACHE_DIR=/tmp/uv-cache -e XDG_CACHE_HOME=/tmp/cache orbitchat-pr33-backend:repair sh -c 'uv export --frozen --no-emit-project --format requirements-txt --output-file /tmp/locked-requirements.txt >/dev/null && pip-audit --strict --disable-pip --requirement /tmp/locked-requirements.txt'",
      "area": "backend"
    },
    {
      "artifact": "Tool output: 0 vulnerabilities",
      "platform": "Windows",
      "source": "self-reported",
      "environment": "Native Windows; cwd client; npm11.17.0/Node24.19.0 audit tooling only",
      "kind": "automated",
      "result": "PASS",
      "command": "rtk npm audit --audit-level=high",
      "area": "client"
    },
    {
      "artifact": "Tool exit0",
      "platform": "Windows",
      "source": "self-reported",
      "environment": "Native Windows static workflow validation",
      "kind": "automated",
      "result": "PASS",
      "command": "rtk E:/Temp/orbit-actionlint/actionlint.exe .github/workflows/client.yml .github/workflows/integration.yml .github/workflows/windows-release-signing.yml .github/workflows/test-evidence.yml",
      "area": "infrastructure"
    },
    {
      "artifact": "Tool exit0, Generated contracts are current",
      "platform": "Windows",
      "source": "self-reported",
      "environment": "Native Windows Node22.23.1, cwd client",
      "kind": "automated",
      "result": "PASS",
      "command": "rtk C:/Users/scr/AppData/Local/npm-cache/_npx/d295cebdb7c54afe/node_modules/node/bin/node.exe node_modules/typescript/bin/tsc -p tsconfig.json --noEmit; rtk C:/Users/scr/AppData/Local/npm-cache/_npx/d295cebdb7c54afe/node_modules/node/bin/node.exe node_modules/typescript/bin/tsc -p tsconfig.electron.json --noEmit; rtk C:/Users/scr/AppData/Local/npm-cache/_npx/d295cebdb7c54afe/node_modules/node/bin/node.exe scripts/generate-contracts.mjs --check; rtk C:/Users/scr/AppData/Local/npm-cache/_npx/d295cebdb7c54afe/node_modules/node/bin/node.exe node_modules/prettier/bin/prettier.cjs --check .; rtk C:/Users/scr/AppData/Local/npm-cache/_npx/d295cebdb7c54afe/node_modules/node/bin/node.exe node_modules/eslint/bin/eslint.js . --max-warnings 0",
      "area": "client"
    },
    {
      "platform": "Linux",
      "artifact": "Original startup.log identifies invalid SUID ownership/mode",
      "environment": "New GitHub Actions run needed",
      "command": "Linux AppImage and deb installed startup on Ubuntu24.04",
      "result": "NOT RUN",
      "kind": "automated",
      "source": "self-reported",
      "reason": "Corrected package extraction setup awaits execution on actual Ubuntu runner; no sandbox bypass used",
      "area": "integration"
    }
  ]
}
```
