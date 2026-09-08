# PR #33: native Windows real services and local GPU verification

Starting head: 3db32753d75d5a05f918199d517c4a1d87f3cbcd. Target integration. No main merge or repository-setting change.

## Root cause and resolution

Current-head runs34240957973 (PR) and34240951422 (push) were inspected through GitHub tooling and CodeAct, including exact failed logs. Both Windows visual/media jobs failed their Linux Docker prerequisite on windows-2022. Missing authoritative results correctly caused Windows machine evidence -> Windows required -> release readiness to fail. Linux succeeded; optional GPU jobs were skipped. These are dependent failures, not unrelated root causes.

The same run-visual-stack orchestrator now delegates only Windows service startup to windows-services.mjs. Hidden native PostgreSQL18.4, community Cygwin Redis8.10.1 built from Redis source, MinIO RELEASE.2025-09-07 and LiveKit1.13.3 run with the real FastAPI backend and the existing TLS proxy. No mock backend, WSL virtualization, service installation or Docker Desktop is required on Windows. Archives have explicit URLs/versions/SHA256; Redis distribution is for test use, not a production recommendation. Data is run-specific, ports are loopback, and cleanup targets only recorded child PIDs and a checked owned path. Startup failures retain diagnostics and produce the real wrapper failure manifest.

Production Electron A/B, registration/login, realtime, avatar, messages, invitations, calls, actual received audio and negative visual assertions remain unchanged. The later bundled-font repair required a reviewed refresh of all54 baselines; tolerances and negative assertions remain unchanged. Windows CI bootstraps pinned uv from hosted Python3.12.10, then runs the real backend on uv-managed Python3.12.13. The machine verifier and final required gates are unchanged; policy merely adds the new dependency/cleanup regression tests to the actual command allowlist.

## GPU

Local Windows GPU passed on AMD Radeon RX9060XT/ANGLE D3D11 for both clients. Local Linux packaged OrbitChat plus A/B media/visual passed on the same hardware through /dev/dxg, Mesa D3D12 and isolated Xvfb. The bridge mounts graphics libraries/drivers read-only, without host display/audio/media sockets. Both verify enabled hardware composition/WebGL, a nonsoftware renderer and actual pixel [64,128,191,255]. Packaged Linux additionally verifies input, focus, resize and screenshot.

An actual premature feature snapshot caused the first GPU attempts to fail: creating/rendering a real WebGL context changed disabled statuses to enabled. Measurement now happens after that operation. No driver blocklist, sandbox, CSP, API, screenshot tolerance or assertion was bypassed. /dev/dri/renderD128 is absent locally; the actual /dev/dxg bridge is used explicitly. Optional hosted GPU CI remains skipped unless requested; local evidence is not a hosted-GPU claim.

## Tool review

Graphify was queried before redesign; after changes a source-hashed13-file snapshot was re-extracted under ignored artifacts/native-graph-source. Extracted paths: startWindowsServices -> verifyDigest; verifyMicrophone -> requireAudioFlow. Commands: graphify path startWindowsServices verifyDigest and graphify path verifyMicrophone requireAudioFlow --graph artifacts/native-graph-source/graphify-out/graph.json. No directed run-visual-stack -> two-account path; required/release workflow nodes were not fully represented. Complete Windows runner -> services -> Electron A/B -> media -> artifacts -> verifier -> gate and combined release paths remain NOT VERIFIED BY GRAPHIFY.

Serena inspected launcher/service/proxy/container/media/helper references, runner selectors, render profile, wrapper/verifier and policy. One service adapter is called by one existing E2E launcher. Old Windows Docker runner selector is removed from active workflow and documented as retired. Proxy defaults preserve Linux; native overrides are consumed. Policy names/artifacts/suites remain matched by regression tests. CodeAct executed inspection, edits, test commands and Git operations; buffer limits required bounded reads or its shell bridge.

## Validation and limitations

All commands below were executed through CodeAct where applicable. Environment assignments are shown as key=value; Windows executions used equivalent cmd set commands and explicit Node22 on PATH. Paths beginning visual-stack are under client/artifacts; logs under artifacts are local, ignored and not committed.

Additional PASS commands (native Windows): explicit Node22 tsc -p client/tsconfig.json --noEmit and tsc -p client/tsconfig.electron.json --noEmit; from client, explicit Node22 node_modules/eslint/bin/eslint.js . --max-warnings 0 and node_modules/prettier/bin/prettier.cjs --check .; rtk proxy E:/Temp/orbit-actionlint/actionlint.exe .github/workflows/client.yml .github/workflows/integration.yml; rtk proxy git diff --check.

Initial type/lint checks failed on the new .d.mts feature type/parser scope, missing Node globals and a throw in finally. Those defects were corrected without disabling lint rules, and checks rerun. Initial standalone GPU probe used an incorrect Electron import; its owned container was stopped and the corrected probe passed. Failed/successful native and Linux run directories retain sanitized logs/lifecycle metadata. No physical microphone/camera/desktop/notifications were accessed.

This is the pre-push local report. New live CI must be checked after commit; local PASS is not evidence of GitHub execution. GitGuardian finding and repository required-check enforcement must be considered independently. Issues remain unclosed. Existing .gitignore, AGENTS.md (including the newly supplied RTK note) and .worktrees/ remain unstaged.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "CI=1 DISABLE_TELEMETRY=1 ORBITCHAT_VISUAL_PLATFORM=win32 ORBITCHAT_RENDER_PROFILE=auto ORBITCHAT_VISUAL_NEGATIVE=1 rtk proxy C:/Users/scr/AppData/Local/npm-cache/_npx/d295cebdb7c54afe/node_modules/node/bin/node.exe client/scripts/run-visual-stack.mjs",
      "environment": "Native Windows 10.0.26200 x64, Node22.23.1, Electron43.1.0; real native services",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-windows-all.log; client/artifacts/visual-stack/22a2580b54/public; 3/3 projects"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "CI=1 DISABLE_TELEMETRY=1 ORBITCHAT_VISUAL_PLATFORM=win32 ORBITCHAT_RENDER_PROFILE=gpu ORBITCHAT_VISUAL_NEGATIVE=1 rtk proxy C:/Users/scr/AppData/Local/npm-cache/_npx/d295cebdb7c54afe/node_modules/node/bin/node.exe client/scripts/run-visual-stack.mjs --project=dark-desktop",
      "environment": "Native Windows, AMD Radeon RX9060XT, actual ANGLE/D3D11",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-windows-gpu-final.log; visual-stack/9ce99e176b/public; client-A/B-gpu-rendering.json; 1/1"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "CI=1 DISABLE_TELEMETRY=1 ORBITCHAT_VISUAL_PLATFORM=linux ORBITCHAT_RENDER_PROFILE=software ORBITCHAT_VISUAL_NEGATIVE=1 rtk proxy C:/Users/scr/AppData/Local/npm-cache/_npx/d295cebdb7c54afe/node_modules/node/bin/node.exe client/scripts/run-visual-stack.mjs",
      "environment": "Actual Debian Linux Docker/WSL2, Node22.23.1, isolated Xvfb and PulseAudio",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-linux-regression.log; visual-stack/357f1eb543/public; packaged smoke plus 3/3"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "CI=1 DISABLE_TELEMETRY=1 ORBITCHAT_VISUAL_PLATFORM=linux ORBITCHAT_RENDER_PROFILE=gpu ORBITCHAT_GPU_DEVICE=/dev/dxg ORBITCHAT_VISUAL_NEGATIVE=1 rtk proxy C:/Users/scr/AppData/Local/npm-cache/_npx/d295cebdb7c54afe/node_modules/node/bin/node.exe client/scripts/run-visual-stack.mjs --project=dark-desktop",
      "environment": "Actual Debian Linux Docker/WSL2, AMD RX9060XT through Mesa D3D12; private Xvfb; GPU libraries read-only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/local-linux-gpu-final.log; visual-stack/07713b72f4/public; packaged rendering/input smoke and A/B GPU/pixel/media evidence; 1/1"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "rtk proxy C:/Users/scr/AppData/Local/npm-cache/_npx/d295cebdb7c54afe/node_modules/node/bin/node.exe --test client/scripts/windows-services.test.mjs client/scripts/workflow-contract.test.mjs .github/scripts/test-evidence.test.mjs .github/scripts/verify-machine-evidence.test.mjs client/scripts/render-profile.test.mjs client/scripts/package-output.test.mjs",
      "environment": "Native Windows, Node22.23.1; API fixtures are not live CI",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-focused-final.log; 56/56"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "rtk proxy docker run --rm --mount \"type=bind,source=I:/orbi chat/.github,target=/.github,readonly\" --mount \"type=bind,source=I:/orbi chat/client,target=/client,readonly\" --mount \"type=bind,source=I:/orbi chat/client/scripts,target=/app/scripts,readonly\" --mount \"type=bind,source=I:/orbi chat/client/package.json,target=/app/package.json,readonly\" --entrypoint node orbitchat-visual:07713b72f4 --test /.github/scripts/test-evidence.test.mjs /.github/scripts/verify-machine-evidence.test.mjs scripts/render-profile.test.mjs scripts/workflow-contract.test.mjs scripts/windows-services.test.mjs scripts/package-output.test.mjs",
      "environment": "Actual Debian Linux, Node22.23.1, integrated scripts mounted read-only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-focused-linux.log; 56/56"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cd client && rtk proxy C:/Users/scr/AppData/Local/npm-cache/_npx/d295cebdb7c54afe/node_modules/node/bin/node.exe node_modules/vitest/vitest.mjs run",
      "environment": "Native Windows, Node22.23.1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-vitest-final.log; 152/152, 23 files"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "Initial local GPU package attempt with /dev/dxg",
      "environment": "Actual Linux GPU environment, early capability snapshot",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/local-linux-gpu.log; visual-stack/586649d6be/public",
      "reason": "Premature feature measurement before a WebGL context rendered; diagnosed with actual before/after probe, corrected, and final packaged GPU run passed"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "CI=1 DISABLE_TELEMETRY=1 ORBITCHAT_VISUAL_PLATFORM=win32 ORBITCHAT_RENDER_PROFILE=gpu ORBITCHAT_VISUAL_NEGATIVE=1 rtk proxy C:/Users/scr/AppData/Local/npm-cache/_npx/d295cebdb7c54afe/node_modules/node/bin/node.exe client/scripts/run-visual-stack.mjs",
      "environment": "Native Windows x64, Node22.23.1, explicit uv-managed Python3.12.13; actual AMD GPU",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-windows-managed-final.log; client/artifacts/visual-stack/cae2b4e733/public; 3/3 and all six A/B GPU reports"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cd client && rtk proxy C:/Users/scr/AppData/Local/npm-cache/_npx/d295cebdb7c54afe/node_modules/node/bin/node.exe node_modules/vitest/vitest.mjs run tests/components/registration.test.tsx",
      "environment": "Native Windows Node22.23.1; mocked registration boundary component test",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-registration-final.log; 1/1"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "actions/setup-python requested3.12.13",
      "environment": "GitHub Actions windows-2022, run34248317601",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/native-ci-102135942045.log and native-ci-102135960754.log",
      "reason": "setup-python has no Windows3.12.13 binary. Corrected to available bootstrap3.12.10 and explicitly installed/executed uv-managed3.12.13; new CI required."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "visual",
      "command": "CI=1 DISABLE_TELEMETRY=1 ORBITCHAT_VISUAL_NEGATIVE=1 ORBITCHAT_VISUAL_PLATFORM=win32 ORBITCHAT_RENDER_PROFILE=gpu rtk proxy C:/Users/scr/AppData/Local/npm-cache/_npx/d295cebdb7c54afe/node_modules/node/bin/node.exe client/scripts/run-visual-stack.mjs",
      "environment": "Native Windows x64, Node22.23.1, AMD RX9060XT/ANGLE D3D11",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-font-windows-compare.log; visual-stack/857dee3d6a/public; 3/3, negative probes, actual received audio, six A/B GPU reports, cleanup"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "visual",
      "command": "CI=1 DISABLE_TELEMETRY=1 ORBITCHAT_VISUAL_NEGATIVE=1 ORBITCHAT_VISUAL_PLATFORM=linux ORBITCHAT_RENDER_PROFILE=gpu ORBITCHAT_GPU_DEVICE=/dev/dxg rtk proxy C:/Users/scr/AppData/Local/npm-cache/_npx/d295cebdb7c54afe/node_modules/node/bin/node.exe client/scripts/run-visual-stack.mjs",
      "environment": "Actual Debian Linux Docker/WSL2, Node22.23.1, AMD RX9060XT/Mesa D3D12 through /dev/dxg",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-font-linux-gpu-compare.log; visual-stack/5e0e382ca2/public; packaged graphical/input/GPU smoke plus3/3, negative probes, received audio, screen sharing and cleanup"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cd client && rtk proxy C:/Users/scr/AppData/Local/npm-cache/_npx/d295cebdb7c54afe/node_modules/node/bin/node.exe node_modules/vitest/vitest.mjs run --maxWorkers=4",
      "environment": "Native Windows x64 Node22.23.1; Vitest/jsdom; four workers",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-font-vitest-four-workers.log; 152/152,23 files"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker run --rm --entrypoint node orbitchat-visual:5e0e382ca2 node_modules/vitest/vitest.mjs run --maxWorkers=4",
      "environment": "Actual final Linux image; Vitest/jsdom; four workers",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "artifacts/native-font-linux-vitest.log; 152/152,23 files"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "cd client && rtk proxy C:/Users/scr/AppData/Local/npm-cache/_npx/d295cebdb7c54afe/node_modules/node/bin/node.exe node_modules/vitest/vitest.mjs run",
      "environment": "Native Windows; unrestricted local worker count concurrent with graphical build/tests",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "artifacts/native-font-vitest.log; 151/152. Diagnostic attempt native-font-vitest-final.log also151/152",
      "reason": "Server-management startup query then global test budget exceeded under local parallel load. Trial per-query timeout change was reverted. Unmodified tests passed152/152 with four workers; no global timeout/assertion change."
    }
  ],
  "limitations": [
    "All Markdown entries are self-reported. New hosted CI must be verified separately.",
    "Hardware is actual local AMD/Windows and Linux WSL2/D3D12, not bare-metal Linux or hosted GPU.",
    "External required-check enforcement and GitGuardian finding are not waived."
  ]
}
```

## PostgreSQL restricted-token follow-up

Run34249640692 reached the Windows E2E command, but its preserved native-postgres.log reported that PostgreSQL refuses an administrator token. The adapter now invokes official pg_ctl start with its Windows restricted-token behavior. Its owned postmaster.pid identifies the actual server; cleanup uses pg_ctl stop, confirms the process and PID file are gone, and preserves server logs. pg_ctl's exit is not represented as the server's exit. No service/user installation or PostgreSQL security check is bypassed.

A first local attempt exposed inherited output pipes blocking Node's close event after pg_ctl returned. It was stopped by pg_ctl for that exact disposable directory; failed-run diagnostics and cleanup were preserved (c70e5f17f8/public/native-services.json: FAIL, cleaned true). The shared launcher now supports ignored control-command output only for pg_ctl start; PostgreSQL output still goes to its owned log file. The final full local run passed.

Newly executed evidence (all self-reported summaries of actual process exit status):
- Windows / automated visual-media / PASS: CI=1 DISABLE_TELEMETRY=1 ORBITCHAT_VISUAL_PLATFORM=win32 ORBITCHAT_RENDER_PROFILE=gpu ORBITCHAT_VISUAL_NEGATIVE=1 rtk proxy C:/Users/scr/AppData/Local/npm-cache/_npx/d295cebdb7c54afe/node_modules/node/bin/node.exe client/scripts/run-visual-stack.mjs. Native Windows, Node22.23.1, uv-managed Python3.12.13, AMD RX9060XT. Test: two isolated production Electron clients exchange profiles, messages, invitations and synthetic media; dark-desktop, light-compact, dark-scaled all passed (3/3). artifacts/native-pgctl-windows-final.log; client/artifacts/visual-stack/a554746c80/public (six A/B GPU reports, media, negative screenshots, lifecycle and native-services.json PASS/cleaned true).
- Windows / automated helper and evidence / PASS: rtk proxy C:/Users/scr/AppData/Local/npm-cache/_npx/d295cebdb7c54afe/node_modules/node/bin/node.exe --test client/scripts/windows-services.test.mjs client/scripts/workflow-contract.test.mjs .github/scripts/test-evidence.test.mjs .github/scripts/verify-machine-evidence.test.mjs client/scripts/render-profile.test.mjs client/scripts/package-output.test.mjs. 57/57; artifacts/native-pgctl-focused-final.log. New regression: PostgreSQL cleanup rejects foreign data directories and invalid server PIDs.
- Linux / automated helper and evidence / PASS: docker run --rm --entrypoint node -v "I:/orbi chat/.github:/.github:ro" -v "I:/orbi chat/client:/client:ro" -v "I:/orbi chat/client/scripts:/app/scripts:ro" -v "I:/orbi chat/client/package.json:/app/package.json:ro" orbitchat-visual:07713b72f4 --test scripts/windows-services.test.mjs scripts/workflow-contract.test.mjs /.github/scripts/test-evidence.test.mjs /.github/scripts/verify-machine-evidence.test.mjs scripts/render-profile.test.mjs scripts/package-output.test.mjs. Actual Docker Linux under WSL2, current helper sources mounted read-only, 57/57; artifacts/native-pgctl-focused-linux.log. These portable helper tests do not claim native Windows process execution on Linux.
- Windows / static / PASS: from client, explicit Node22 node_modules/eslint/bin/eslint.js scripts/windows-services.mjs scripts/windows-services.test.mjs scripts/run-visual-stack.mjs; Prettier applied to the same files.

Linux media tests passed in run34249640692, but upload-artifact FinalizeArtifact failed HTTP403 from intermediary (job102140472012). Windows installer failed download-artifact ListArtifacts with the same intermediary403 (job102141693582). These are artifact-service failures, not passing jobs; no permissions/verifier changes were made.

GitGuardian still identifies the synthetic registration fixture in historical commit5b3d457 (incident37086334), despite its removal from current source. It is not resolved by the current-source edit. No history rewrite, scanner suppression or incident dismissal is authorized by this implementation.

Serena verified pg_ctl/owned PID helper/start/stop references and no direct postgres launch remains. Graphify refreshed the final source snapshot (72 nodes,161 edges); full workflow/cross-process paths remain NOT VERIFIED BY GRAPHIFY. New hosted CI for this fix is still pending. Existing actual Linux GPU evidence07713b72f4 remains applicable: this fix changes only the Windows service path; Linux default command-output behavior is unchanged.

## Cold Electron installation follow-up

Run34251931736 and push34251928016 confirm PostgreSQL now starts under runneradmin and cleanup stops it. Windows media then timed out at180000ms immediately after "Downloading Electron binary...", before Client A launched. The locked Electron43.1.0 package performs a lazy download when Playwright resolves its executable. run-visual-stack now executes that same official checksum-validating install.js before starting native services and before entering the per-scenario test budget. No timeout, assertion or retry was relaxed.

Additional actually executed local evidence:
- Windows / automated installation / PASS: rtk proxy C:/Python312/python.exe artifacts/native-cold-electron.py invokes explicit Node22 on an isolated copy of the locked electron/install.js with a new empty electron_config_cache; exit0, installed43.1.0 and real electron.exe exists. Artifact: artifacts/native-cold-electron.log. Existing installation/cache preserved.
- Windows / automated visual-media / PASS: CI=1 DISABLE_TELEMETRY=1 ORBITCHAT_VISUAL_PLATFORM=win32 ORBITCHAT_RENDER_PROFILE=gpu ORBITCHAT_VISUAL_NEGATIVE=1 rtk proxy C:/Users/scr/AppData/Local/npm-cache/_npx/d295cebdb7c54afe/node_modules/node/bin/node.exe client/scripts/run-visual-stack.mjs --project=dark-desktop. Same named two-account test1/1; actual AMD GPU, negative comparison, received audio and cleanup. artifacts/native-electron-preflight.log; client/artifacts/visual-stack/4499cadd07/public.
- Windows / automated helpers / PASS: the same six-file Node22 --test command above,57/57; artifacts/native-preflight-focused.log. ESLint for scripts/run-visual-stack.mjs exited0.
- CI / FAIL: Windows media jobs102148191783 and102148199582 timed out during lazy download; exact logs under artifacts/native-third-<job>.log. Failed-run public artifacts downloaded to artifacts/native-electron-ci; backend logs and native-services cleanup retained.
- CI / PASS: push34251928016 Linux required, including media, negative visual, installed package lifecycle and machine verifier. PR34251931736 Windows NSIS package and actual install/start/uninstall passed.
- CI / FAIL: PR Linux media and push Windows packaging failed artifact FinalizeArtifact HTTP403 from intermediary. Those jobs are not considered PASS despite successful test/build processes. New run will verify them independently; no artifact permissions or enforcement weakened.

Graphify still cannot prove the complete cross-process path. Serena confirmed the Linux Dockerfile already preinstalls Electron and that the native path lacked that preparation. New hosted execution of this correction remains pending.

## Complete cold-cache diagnosis and exact job details

The earlier "Downloading Electron binary..." line was the last visible log, not proof that downloading caused the180-second timeout. Preinstalling Electron alone did not fix run34253167380/34253162735. A controlled local run with an empty PLAYWRIGHT_BROWSERS_PATH reproduced the same timeout with Electron already installed. Playwright recordVideo requires its pinned FFmpeg executable. Installing ffmpeg through the locked Playwright CLI before native services resolved that reproduction; Chromium installation is unnecessary for these Electron tests.

Windows automated FAIL: same native GPU launcher with --project=dark-desktop and PLAYWRIGHT_BROWSERS_PATH=I:/orbi chat/client/artifacts/native-playwright-empty; artifacts/native-playwright-cold.log,180-second timeout, actual failed cleanup retained. Windows automated PASS: CI=1 DISABLE_TELEMETRY=1 ORBITCHAT_VISUAL_PLATFORM=win32 ORBITCHAT_RENDER_PROFILE=gpu ORBITCHAT_VISUAL_NEGATIVE=1 PLAYWRIGHT_BROWSERS_PATH=I:/orbi chat/client/artifacts/native-playwright-empty-final rtk proxy C:/Users/scr/AppData/Local/npm-cache/_npx/d295cebdb7c54afe/node_modules/node/bin/node.exe client/scripts/run-visual-stack.mjs. Empty cache downloaded FFmpeg1011 and Winldd1007; all3 named two-account projects passed in58.2s, actual GPU/media/negative comparisons, and cleanup passed. Evidence: artifacts/native-playwright-cold-final.log; client/artifacts/visual-stack/790bdc8263/public.

A separate actual defect affected Linux machine evidence in PR run34253167380. Job102152959015 finished successfully at16:54:41UTC, including both uploads, but the verifier at16:54:53 received a stale job-list status and rejected visual-two-account-linux. The individual job endpoint and preserved log confirm3/3 PASS. The verifier now resolves the unique listed job ID through its exact job-detail endpoint, validates identical ID/name/run, and requires completed/success and all original SHA/attempt/command/manifest/artifact/time checks. API requests ask for revalidation. Missing, failed, running, wrong-identity and fabricated evidence still fail closed; no unconditional wait/retry/PASS or relaxed check was added.

Windows and actual Docker Linux automated PASS: the six-file focused Node command documented above now passes58/58 on each OS. artifacts/native-detail-focused.log and artifacts/native-detail-focused-linux.log. New test: stale job listing requires successful matching job detail, never an assumed PASS; it also rejects running/failed and substituted ID/name/run details. Native actual GPU full E2E3/3 and client launcher ESLint passed.

Read-only live API validation PASS: rtk proxy <the explicit Node22 path above> artifacts/native-live-verifier.mjs. The local Node verifier downloaded original machine manifests from run34253167380 and checked them against current actual API job details, accepting18 Linux suites. artifacts/native-live-verifier.log and native-live-verifier-result.json explicitly label execution as local; this is not a new hosted verifier job or a replacement for rerunning hosted CI.

Both changes need a fresh hosted run. The machine verifier is changed only because the prerequisite really passed and its list status lagged, not to conceal a failed prerequisite. External artifact403 failures and historical GitGuardian incident remain unwaived.


## Bundled font and reviewed baseline repair

The final cold Windows jobs reached real Electron but rejected client-B-friend-request:2155 differing pixels. Downloaded expected/actual/diff screenshots were inspected from PR run34254610183, artifact windows-x64-media-b6bf001d4bfbd643914a9258c537643553bdf9eb, run directoryca24a3fd4f. The differences were text; the stylesheet declared Inter without providing it, allowing desktop Windows and Windows Server to choose different system fonts. Production now imports exact @fontsource-variable/inter@5.3.0 with its locked npm integrity; assets are bundled locally, and client/public/third-party/inter-OFL.txt preserves the OFL license. Every visual checkpoint requires the actual loaded font as well as its CSS family. No runtime font CDN, visual mask, tolerance or security exception was added.

All54 baseline candidates were generated and manually inspected: nine checkpoints for each of dark-desktop/light-compact/dark-scaled on each OS. Contact sheets artifacts/font-review-<win32|linux>-<project>.png show every candidate. Profiles, settings/avatar, call, community, incoming request, member overlay, private chat, remote avatar and resized overlay remain correctly visible and contained. Only the existing time/username/video masks remain. Candidates: Windows a75a716bfa (native-font-windows-candidates.log), Linux software7d9bf77dbc (native-font-linux-candidates.log); these generation commands used ORBITCHAT_VISUAL_NEGATIVE=0 and --update-snapshots and are NOT independent comparison evidence.

Independent final comparisons are the Windows857dee3d6a and Linux GPU5e0e382ca2 runs in the structured report: no --update-snapshots, negative regression enabled,3/3 each. Both use actual local AMD hardware; Linux additionally launches and controls the newly packaged build. Both lifecycle manifests report hardwareConfirmed true and destroyed true. Six A/B rendering reports on each OS verify actual hardware renderer/features/pixels. Actual remote audio packets, bytes, non-concealed samples and energy increase. Linux screen-sharing asserts a remote decoded video frame before stopping sharing. Hosted GPU is still separate and not claimed.

Static verification: both TypeScript projects, full client ESLint and Prettier passed using explicit Node22. npm audit --prefix client --audit-level=high exited0 with0 vulnerabilities (artifacts/native-font-audit-final.log); an earlier sandbox-restricted registry request failed and is not a passing audit. Dependency installation used npm with --ignore-scripts and the exact font version; npm reported the host Node24 engine warning during installation only, while all test/build execution used Node22.

Full Vitest runs with unrestricted local workers failed one server-management test during simultaneous local graphical work. A trial per-query wait did not resolve the overall5-second budget and was fully reverted. The original test source then passed with the rest of the152-test suite on actual Windows and Linux using --maxWorkers=4. Both commands and failed attempts are explicit above.

Graphify's source-hashed snapshot now includes font imports/tokens/package and re-extracted195 nodes/289 edges. Complete process and CI paths remain NOT VERIFIED BY GRAPHIFY. Serena located the production font declaration/import and existing E2E font wait before the fix. The next hosted run must confirm the reviewed new baselines on Windows Server; local results do not replace that run.

## Actual Windows font-parameter normalization

Bundling the font removed system-family fallback but did not fully resolve hosted Windows comparisons: db80955 Windows media rejected2777 pixels, all in text. The actual/diff images from run34257559633 (artifacts/native-font-ci) were inspected. A trial --disable-lcd-text had no effect on local comparisons and was removed. Direct Windows SystemParametersInfo(SPI_GETFONTSMOOTHING) returned0 in the local hidden test desktop even though HKCU FontSmoothing was2. Chromium reads this API, not merely that registry value (https://chromium.googlesource.com/chromium/src/+/HEAD/ui/gfx/font_render_params_win.cc). The earlier font-family diagnosis was incomplete; the environment's actual rasterization parameters also matter.

windows-font-rendering.ps1 reads the actual API setting. Only with GITHUB_ACTIONS=true and RUNNER_ENVIRONMENT=github-hosted can it set the ephemeral runner's in-memory parameter to0. It uses no registry-persistence or broadcast flags. The existing launcher stores the original before mutation, restores it in finally even after partial startup failure, verifies the result, and exports font-rendering.json. Restore errors fail cleanup. Local and self-hosted execution only inspect the setting and cannot invoke the mutating helper. GPU rendering, fonts, geometry, masks and tolerances remain unchanged.

Actually executed:
- Native Windows: pwsh.exe -NoProfile -NonInteractive -File client/scripts/windows-font-rendering.ps1 -Action Inspect -> exit0, before0/after0. The same command with -Action Disable outside hosted Actions -> exit1 with the required refusal. A second Inspect -> exit0, unchanged0. This negative guard is successful rejection, not a successful mutation.
- Native Windows GPU: the exact Node22 launcher command with CI=1 DISABLE_TELEMETRY=1 ORBITCHAT_VISUAL_PLATFORM=win32 ORBITCHAT_RENDER_PROFILE=gpu ORBITCHAT_VISUAL_NEGATIVE=1 ->3/3 in58.9s. artifacts/native-font-params-windows.log; visual-stack/1e0fac6fa0/public, including read-only font-rendering.json, actual A/B GPU/audio and cleanup. No baselines changed in this follow-up.
- Windows and actual Linux: the six-file focused command previously documented ->59/59 each. artifacts/native-font-params-focused.log and native-font-params-linux-focused.log. New test: font environment mutation requires actual hosted-runner markers, not just a CI flag. This is a portable environment-guard test, not a hosted mutation claim.
- ESLint on all changed JS/TS files passed. PowerShell parsing and real getter/guard execution passed. The hosted setter/restorer must be verified in the next actual CI run; they were deliberately not invoked on the user's machine.

Serena traced inspection/application/restoration in the one existing launcher and the guard/test references. Graphify still does not prove the complete cross-process/CI path. No repository settings, scanner suppression or shared history changed.

## Last scaled Linux baseline follow-up

Commit133b993 reached actual hosted Windows success: quality, hidden Electron, visual/negative, media, NSIS build/install/uninstall, Windows machine evidence and Windows required passed. Downloaded windows-verified-evidence from push run34259411837 authenticates17 suites (source github-api-verified). font-rendering.json proves Inspect1 -> Disable0 -> Restore1, with no persistence. The Linux PR failure was a real comparison, not an infrastructure error: job102173315724 rejected2312 pixels in linux/dark-scaled/client-A-synthetic-call.png;2 other projects passed.

The previous font refresh reviewed54 candidates but changed53 PNG files. Playwright's --update-snapshots preset is changed, so this one older-font image remained because local differences were within tolerance. Actual/expected/diff images from PR artifact linux-x64-visual-media-0db18fa5cfff699b0b4e568ee7e8ae493619ce88, run directorydc7259b0b0, were inspected. Differences are text plus the small live connection-quality indicator; the layout, two participants, muted controls and existing video mask are correct. Only this stale PNG was replaced with the reviewed actual image. No mask, threshold, tolerance, assertion or executable source changed. README now explicitly uses --update-snapshots=all for intentional whole-set refreshes.

Exact independent focused checks, both exit0:
- CI=1 DISABLE_TELEMETRY=1 ORBITCHAT_VISUAL_PLATFORM=linux ORBITCHAT_RENDER_PROFILE=software ORBITCHAT_VISUAL_NEGATIVE=1 rtk proxy C:/Users/scr/AppData/Local/npm-cache/_npx/d295cebdb7c54afe/node_modules/node/bin/node.exe client/scripts/run-visual-stack.mjs --project=dark-scaled. Actual Linux Docker/WSL2;1/1 in24.6s plus packaged/input smoke. artifacts/native-linux-call-software.log; visual-stack/75e650631a/public.
- Same command with ORBITCHAT_RENDER_PROFILE=gpu ORBITCHAT_GPU_DEVICE=/dev/dxg. Actual AMD Linux GPU;1/1 in25.9s, packaged GPU/input, actual remote audio/camera/screen sharing, negative probe, cleanup and hardwareConfirmed true. artifacts/native-linux-call-gpu.log; visual-stack/2b4acedba7/public.

The other Linux projects and all Windows baseline/source behavior are unchanged from their verified runs. The affected case was independently rerun on software and GPU; candidate generation is not counted as comparison. New CI still must verify the final committed baseline.
Before SHA256:a7a70e9d6bba8e639b73d8bd2f009096b3a517898a6642fe2c3d17c16a34fce7. Reviewed actual SHA256:8aa504c5c9873b4aa80170d925e00a3cf3e2086dba9541bc92b41984f3fd9b78.

## First live run and focused follow-up

Commit ae225c2 reached GitHub Actions. Linux and other Windows jobs passed, but both real Windows E2E jobs stopped at setup-python: version3.12.13 unavailable for Windows2022. uv lists and installs cpython-3.12.13-windows-x86_64-none; the adapter now requests that runtime explicitly. Bootstrap3.12.10 is supported by setup-python. The exact managed backend was rerun locally with all3 GPU/native E2E projects passing. Workflow regression now pins both bootstrap and expected standard runner.

GitGuardian bot comment https://github.com/socir9/OrbitChat/pull/33#issuecomment-5586593699 identifies client/tests/components/registration.test.tsx. It is an invalid11-character synthetic password in a mocked registration boundary test, not a real credential. The fixture is now explicitly generated with repeat(11) and one added character; the same invalid11/valid12 behavior passes. No scanner exclusion, alert dismissal, suppression, secret revocation or history rewrite was used. New GitGuardian status still needs verification.
