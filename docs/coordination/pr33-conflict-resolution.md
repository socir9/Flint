# PR #33: completed CI observation and conflict resolution

Original head: 5b3d457a58f2e622d448f70969f5516f26e4b529.
Merged main: 9b16e0dbadb8cc88fc35d705e152db13e29481dc into integration.
This report records completed original runs, not success of the subsequent merge commit.

## Completed GitHub Actions results

- Client run https://github.com/socir9/OrbitChat/actions/runs/34237315451: FAILURE.
- Backend run https://github.com/socir9/OrbitChat/actions/runs/34237315281: FAILURE.
- Integration run https://github.com/socir9/OrbitChat/actions/runs/34237315377: FAILURE.

PASS: Linux renderer E2E, Linux Electron under Xvfb, Linux two-account visual and negative regression (3/3), Linux microphone/camera media, Windows hidden Electron security, Windows NSIS packaging/install/startup/uninstall, Linux AppImage/deb packaging, and Compose validation.

FAIL / remaining diagnosis:

| Job | Observed cause |
|---|---|
| Windows and Linux quality | Dependency audit fails; test/quality execution is not equivalent to a clean dependency audit |
| Backend | pip-audit reports four vulnerabilities across aiohttp 3.14.1 and pip 26.1.2; PYSEC-2026-3545/3546/3547/3721 |
| Windows visual and microphone/camera | Require isolated Windows runner with Linux Docker engine fails; test evidence files consequently absent |
| Linux installed package startup | package-startup-smoke reports Installed application exited null; deeper signal/runtime diagnosis remains outstanding |
| Real two-user service integration | two real DM participants exchange synthetic LiveKit media and hang up exceeds 60000ms; browser-context close reports Test ended; underlying hang not yet proven |
| Windows/Linux machine evidence, platform required gates, release readiness | Failed prerequisites do not permit readiness; these are failures, not successful automated proof |
| GitGuardian Security Checks | Reports one potential secret; API supplied no location annotations. Finding not adjudicated or waived |

Linux GPU job SKIPPED; actual GPU execution remains BLOCKED. No runner, secret, protection, ruleset or repository setting was changed.

## Semantic conflict resolution

Conflicts were limited to .github/workflows/client.yml and client/package.json.
Preserved main's credential-isolated windows-release-signing workflow and its application-before-installer signing regression test. Ordinary Client CI always builds unsigned packages and receives no signing secrets. Removed obsolete sign_windows input, dist:win:signed script and its accepted machine-policy command.
Retained integration's contract-generator installation, all independent platform jobs, evidence wrappers, artifact policy and optional GPU input. Added a regression test that rejects signing credentials in ordinary CI while requiring the unsigned evidence wrapper and contract tooling.
Other main-side documentation and signing changes merged without conflicts. No application source or dependency lockfile was changed by conflict resolution. New post-merge expensive CI results must be assessed separately.

Pre-existing .gitignore and AGENTS.md bytes were backed up and checked unchanged; .worktrees/ was not modified, staged or cleaned. Local downloaded logs remain ignored under artifacts/pr33/.

## Test Evidence

```json
{
  "tests": [
    {
      "area": "infrastructure",
      "platform": "Windows",
      "artifact": "artifacts/pr33/focused-windows.log (local)",
      "source": "self-reported",
      "result": "PASS",
      "kind": "automated",
      "environment": "Native Windows x64, Node22.23.1; 51 tests",
      "command": "rtk C:/Users/scr/AppData/Local/npm-cache/_npx/d295cebdb7c54afe/node_modules/node/bin/node.exe --test .github/scripts/test-evidence.test.mjs .github/scripts/verify-machine-evidence.test.mjs client/scripts/render-profile.test.mjs client/scripts/workflow-contract.test.mjs client/scripts/package-output.test.mjs"
    },
    {
      "area": "infrastructure",
      "platform": "Linux",
      "artifact": "artifacts/pr33/focused-linux.log (local)",
      "source": "self-reported",
      "result": "PASS",
      "kind": "automated",
      "environment": "Actual Debian Linux Docker container, Node22.23.1, read-only integrated files; 51 tests",
      "command": "rtk docker run --rm --mount 'type=bind,source=I:/orbi chat/.github,target=/.github,readonly' --mount 'type=bind,source=I:/orbi chat/client/scripts,target=/app/scripts,readonly' --mount 'type=bind,source=I:/orbi chat/client/package.json,target=/app/package.json,readonly' --entrypoint node orbitchat-resume-package:9a1a3bf --test /.github/scripts/test-evidence.test.mjs /.github/scripts/verify-machine-evidence.test.mjs scripts/render-profile.test.mjs scripts/workflow-contract.test.mjs scripts/package-output.test.mjs"
    },
    {
      "area": "infrastructure",
      "platform": "Windows",
      "artifact": "Tool exit 0",
      "source": "self-reported",
      "result": "PASS",
      "kind": "automated",
      "environment": "Native Windows, static workflow validation",
      "command": "rtk E:/Temp/orbit-actionlint/actionlint.exe .github/workflows/client.yml .github/workflows/windows-release-signing.yml .github/workflows/test-evidence.yml"
    },
    {
      "reason": "Sandbox denied Docker socket; same isolated test command subsequently executed with authorized Docker access and passed",
      "command": "Initial Docker focused-test invocation",
      "source": "self-reported",
      "environment": "Restricted Windows shell accessing Docker Linux socket",
      "kind": "automated",
      "platform": "Linux",
      "result": "NOT RUN",
      "area": "infrastructure",
      "artifact": "Tool socket permission error"
    }
  ],
  "limitations": [
    "All Markdown evidence is self-reported. Local API/GPU fixtures do not prove live CI/GPU success.",
    "Original completed CI contains failures listed above. Subsequent merge-commit CI is not yet verified.",
    "Required-check enforcement remains absent and actual GPU execution blocked.",
    "Issues #15 and #16 PARTIAL; #17 PARTIAL/BLOCKED; #18 PARTIAL. Complete cross-process paths NOT VERIFIED BY GRAPHIFY."
  ],
  "version": 1
}
```
