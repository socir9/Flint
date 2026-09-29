# Issue #17 Platform Pipelines and Startup Smoke

## Pipeline contract

`.github/workflows/client.yml` already had independent Windows and Linux job graphs, platform artifacts, machine-evidence gates, and stable terminal checks. This change keeps that structure and makes the installer lifecycle jobs build their own opt-in smoke packages instead of consuming release packages. `Windows required` depends only on Windows jobs; `Linux required` depends only on Linux and Arch jobs. `Both platforms release readiness` requires both terminal checks to succeed.

Normal release artifacts remain separate: `windows-x64-package-{sha}`, `linux-x64-package-{sha}`, and `arch-x86_64-{sha}`. Startup-smoke installers are built and consumed only inside their platform lifecycle jobs. Only startup evidence is uploaded as `windows-x64-installer-{sha}` and `linux-x64-installed-{sha}`; smoke packages are not uploaded or consumed by release/signing jobs.

## Startup-smoke security

- Ordinary builds embed `packageStartupSmokeBuildId = null`; only an explicit `ORBITCHAT_PACKAGE_STARTUP_SMOKE=1` build embeds a fresh UUID and adds its matching read-only resource marker in `afterPack`.
- Runtime requires a packaged app, matching UUID marker opened read-only without following links where supported, explicit `--orbitchat-package-startup-smoke`, and a fresh empty profile created under the canonical temp root. It rejects links/reparse redirects, reused profiles, production-profile overlap, and an `ELECTRON_TEST_MODE=1` request.
- The profile filesystem identity is rechecked after `app.setPath` and again before normal startup. Smoke mode is distinct from full `test` mode and does not enable deterministic services, tray commands, synthetic media, extra IPC, or renderer privileges.
- The smoke window stays hidden, keeps production sandbox/context isolation/Node and web security settings, reports readiness only after loading the trusted packaged renderer, and exits through a smoke-only bounded `app.quit()` timer. The runner has hard readiness/shutdown timeouts, kills the owned process tree on failure, and removes only the original isolated profile.
- Default package verification rejects a smoke marker. The Windows signing workflow independently rejects any non-null build identity or marker before the unsigned payload is uploaded. Normal Windows NSIS, Linux AppImage/deb, and Arch package outputs were built/verified without the marker.

## Local reproduction

Run client commands from `client/`.

Windows normal release package:

```powershell
npm ci --no-audit --no-fund
npm run contracts:install
npm run dist:win
node scripts/verify-package-output.mjs windows
```

Windows opt-in startup smoke package:

```powershell
$env:ORBITCHAT_PACKAGE_STARTUP_SMOKE = '1'
$env:CSC_IDENTITY_AUTO_DISCOVERY = 'false'
$env:WIN_CSC_LINK = ''
$env:WIN_CSC_KEY_PASSWORD = ''
npm run dist:win
pwsh -NoProfile -File scripts/windows-installer-smoke.ps1
```

Linux normal package and opt-in lifecycle (use a disposable Ubuntu runner/container because the lifecycle installs/removes the deb package):

```sh
npm ci --no-audit --no-fund
npm run contracts:install
npm run dist:linux
node scripts/verify-package-output.mjs linux
ORBITCHAT_PACKAGE_STARTUP_SMOKE=1 npm run dist:linux
sudo apt-get update
sudo apt-get install --yes xvfb dbus-x11 libnss3 libgtk-3-0 libasound2t64
sh scripts/linux-package-smoke.sh
```

Arch package lifecycle:

```powershell
Set-Location ..
docker build -f client/Dockerfile.arch -t orbitchat-arch .
docker run --rm --init --shm-size=1g --security-opt seccomp=client/scripts/chromium-seccomp.json orbitchat-arch
```

The Arch lifecycle verifies the ordinary package first, installs the opt-in package only for the smoke, runs native Wayland and Xvfb/X11 checks as the unprivileged `orbit` user, then restores the ordinary package for upload.

## Test Evidence

All local results are self-reported process results; they are not GitHub Actions provenance. Windows commands ran in PowerShell on Windows with Node 22.16.0/npm 11.6.3. Linux commands ran in Docker Desktop Linux containers with Node 22.23.1; packaged apps ran as unprivileged users under Xvfb or a headless Wayland compositor. No host GUI, camera, microphone, screen, audio device, or host notification service was accessed.

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "npm run test:release",
      "environment": "Windows PowerShell; Node 22.16.0; DISABLE_TELEMETRY=1; final code",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local console output",
      "reason": "Contracts, format, lint, and typecheck passed; 48 test files and 465 tests passed; statements 91.21%, branches 85.32%, functions 91.49%, lines 94.47%"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "npm run test:security",
      "environment": "Windows PowerShell; Node 22.16.0; Vitest/jsdom; final code",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local console output",
      "reason": "6 test files and 41 security tests passed, including no additional preload/IPC capability in packaged startup smoke"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "npm run test:packaging",
      "environment": "Windows PowerShell; Node 22.16.0; final code",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local console output",
      "reason": "16 tests passed: normal Windows/Linux/Arch hook outputs omit the marker; explicit smoke outputs have one build-ID-bound marker; release verification rejects smoke packages; profile creation and cleanup checks pass"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "node_modules/.bin/vitest.cmd run tests/unit/foundation-logic.test.tsx",
      "environment": "Windows PowerShell; Node 22.16.0; Vitest/jsdom; final code",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local console output",
      "reason": "10 focused tests passed, including packaged full-test-mode rejection, build-ID mismatch, marker junction rejection, profile symlink/reuse rejection, and post-validation profile replacement detection"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "node --test scripts/workflow-contract.test.mjs ../.github/scripts/test-evidence.test.mjs",
      "environment": "Windows PowerShell; Node 22.16.0; js-yaml parser; final workflow and evidence policy",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local console output",
      "reason": "27 tests passed; workflow YAML parsed, Windows/Linux checks remain independent, release readiness requires both, smoke builds are isolated, and evidence wrapper contracts pass"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "$env:CI = '1'; $env:ELECTRON_TEST_MODE = '1'; $env:PLAYWRIGHT_HTML_OPEN = 'never'; $env:DISABLE_TELEMETRY = '1'; npm run test:e2e:electron",
      "environment": "Windows PowerShell; hidden Electron; deterministic test adapters; final code",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local Playwright output",
      "reason": "2 passed; 1 existing Linux-only native D-Bus notification test skipped"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "$env:ORBITCHAT_PACKAGE_STARTUP_SMOKE='1'; $env:CSC_IDENTITY_AUTO_DISCOVERY='false'; $env:WIN_CSC_LINK=''; $env:WIN_CSC_KEY_PASSWORD=''; npm run icons; npm run build; node --input-type=module -e 'import { preparePackageOutput } from \"./scripts/package-output.mjs\"; await preparePackageOutput(\"windows\", \"../dist/issue-17-smoke-windows-final-20260929\");'; .\\node_modules\\.bin\\electron-builder.cmd --win nsis --publish never --config.directories.output=../dist/issue-17-smoke-windows-final-20260929; node --input-type=module -e 'import path from \"node:path\"; import { pathToFileURL } from \"node:url\"; import { stagePackageOutput, verifyPackageOutput } from \"./scripts/package-output.mjs\"; const root = \"../dist/issue-17-smoke-windows-final-20260929\"; await stagePackageOutput(\"windows\", root); const build = await import(pathToFileURL(path.resolve(\"dist/electron/main/package-startup-smoke-build.generated.js\")).href); await verifyPackageOutput(\"windows\", root, { allowStartupSmoke: true, expectedStartupSmokeBuildId: build.packageStartupSmokeBuildId });'",
      "environment": "Windows PowerShell; Electron 43.1.0; electron-builder 26.15.3; no production signing credentials; silent per-user NSIS install",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "../dist/issue-17-smoke-windows-final-20260929/windows/OrbitChat-Setup-0.1.0-rc.0.exe; ../dist/issue-17-smoke-windows-final-20260929/win-unpacked/resources/orbitchat-package-startup-smoke",
      "reason": "Embedded UUID matched the single packaged marker and opt-in package verification passed. No production signing credentials were provided; final app and NSIS installer Authenticode status was NotSigned"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -File scripts/windows-installer-smoke.ps1 -OutputRoot ../dist/issue-17-smoke-windows-final-20260929 -EvidenceOutput artifacts/package-smoke/issue-17-windows-cleanup-guard",
      "environment": "Windows PowerShell; silent per-user NSIS install; final hardened cleanup script",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/artifacts/package-smoke/issue-17-windows-cleanup-guard/startup.json",
      "reason": "Installed process started, loaded the trusted renderer hidden with production security preferences, exited cleanly, and the fresh profile was cleaned; installer uninstalled and the invocation-owned directory cleanup completed. Cleanup validates the generated direct-child GUID path and rejects reparse redirects before removal"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "Remove-Item Env:ORBITCHAT_PACKAGE_STARTUP_SMOKE; npm run icons; npm run build; node --input-type=module -e 'import { preparePackageOutput } from \"./scripts/package-output.mjs\"; await preparePackageOutput(\"windows\", \"../dist/issue-17-normal-windows-final-20260929\");'; .\\node_modules\\.bin\\electron-builder.cmd --win nsis --publish never --config.directories.output=../dist/issue-17-normal-windows-final-20260929; node --input-type=module -e 'import { stagePackageOutput, verifyPackageOutput } from \"./scripts/package-output.mjs\"; const root = \"../dist/issue-17-normal-windows-final-20260929\"; await stagePackageOutput(\"windows\", root); await verifyPackageOutput(\"windows\", root);'",
      "environment": "Windows PowerShell; smoke opt-in unset; isolated output directory",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "../dist/issue-17-normal-windows-final-20260929/win-unpacked and windows installer",
      "reason": "Compiled build identity was null, marker was absent, and default package verification passed"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "pwsh -NoProfile -File scripts/windows-installer-smoke.ps1 -OutputRoot ../dist/issue-17-smoke-windows-20260929 -EvidenceOutput artifacts/package-smoke/issue-17-local",
      "environment": "Windows PowerShell; first packaged-smoke runner revision",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "client/artifacts/package-smoke/issue-17-local/startup.json",
      "reason": "Readiness and hidden/security evidence succeeded, but Windows GUI executable did not deliver the piped stdin shutdown signal; the runner timed out, then cleaned its profile/process and the harness uninstalled the package. Replaced with bounded smoke-only app.quit timer and revalidated successfully above"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "ORBITCHAT_PACKAGE_STARTUP_SMOKE=1 npm run dist:linux; dbus-run-session -- xvfb-run -a node scripts/package-startup-smoke.mjs /tmp/orbit17final-appimage/squashfs-root/orbitchat /tmp/orbit17final-appimage-evidence; dbus-run-session -- xvfb-run -a node scripts/package-startup-smoke.mjs /tmp/orbit17final-deb-root/opt/OrbitChat/orbitchat /tmp/orbit17final-deb-evidence",
      "environment": "Docker Desktop; orbitchat-client-e2e:issues-72-75; Node 22.23.1; Electron 43.1.0; electron-builder 26.15.3; Xvfb and D-Bus session; packaged app run as unprivileged node user",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/artifacts/package-smoke/issue-17-linux-final-20260929/appimage-startup.json; client/artifacts/package-smoke/issue-17-linux-final-20260929/deb-startup.json",
      "reason": "Both actual AppImage and deb were built and package-verified; marker present in each payload; both reported hidden=true, production sandbox/security settings, trusted renderer/resources, clean exit, fresh profile, and cleanup"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker build -f client/Dockerfile.arch -t orbitchat-arch:issue-17-smoke-final .; docker run --name orbitchat-arch-issue17-final --init --shm-size=1g --security-opt seccomp=client/scripts/chromium-seccomp.json orbitchat-arch:issue-17-smoke-final",
      "environment": "Docker Desktop Linux; pinned Arch base; package build/install as unprivileged orbit user; native headless Sway Wayland plus Xvfb/X11",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/artifacts/package-smoke/issue-17-arch-final-20260929/x11-startup.json; client/artifacts/package-smoke/issue-17-arch-final-20260929/wayland-startup.json; client/artifacts/package-smoke/issue-17-arch-final-20260929/lifecycle.txt",
      "reason": "Normal Arch package verified marker-absent before smoke; UUID-marked package built, verified, installed, launched under both X11 and native Wayland paths, and removed; ordinary package restored; Docker exit code 0. X11 startup passed hidden/fresh-profile/cleanup; Wayland passed with testMode=false and production sandbox settings"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "unset ORBITCHAT_PACKAGE_STARTUP_SMOKE; npm run dist:linux; AppImage --appimage-extract; dpkg-deb --extract package.deb",
      "environment": "Docker Desktop; orbitchat-client-e2e:issues-72-75; Node 22.23.1; final normal production build in a fresh container",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local Docker console output",
      "reason": "Embedded build identity was null; normal unpacked app, AppImage resources, and deb resources all had no startup-smoke marker; npm run dist:linux package verification passed"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "GitHub Actions Client pull_request run 36630823615, Windows required and Windows machine evidence jobs",
      "environment": "GitHub-hosted PR run for fb89b74de628f8e224cf076bc29a49b89100dbd9; inspected once after push",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "https://github.com/socir9/OrbitChat/actions/runs/36630823615; no platform artifacts",
      "reason": "GitHub CI: NOT RUN — GitHub Actions budget/quota prevented jobs from starting. Windows validation and machine-evidence jobs each executed zero steps; not rerun"
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "GitHub Actions Client pull_request run 36630823615, Linux required and Linux machine evidence jobs",
      "environment": "GitHub-hosted PR run for fb89b74de628f8e224cf076bc29a49b89100dbd9; inspected once after push",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "https://github.com/socir9/OrbitChat/actions/runs/36630823615; no platform artifacts",
      "reason": "GitHub CI: NOT RUN — GitHub Actions budget/quota prevented jobs from starting. Linux validation and machine-evidence jobs each executed zero steps; not rerun"
    }
  ],
  "limitations": [
    "The PR run's platform jobs executed zero steps due the Actions budget/quota; no CI rerun was requested. The separate GitGuardian Security Checks completed successfully.",
    "actionlint is not installed; workflow YAML parsing and dependency/artifact/status contracts passed through js-yaml-based tests.",
    "Local Linux startup logs contain expected D-Bus/FUSE warnings in containers without host system services or /dev/fuse; readiness and clean shutdown passed without connecting host devices.",
    "No production Authenticode credentials were used; Windows smoke app and NSIS installer were NotSigned.",
    "The host already contained about 1.3 GB of dist output. Local Windows packages used electron-builder's output-directory override and custom package verifier paths instead of running npm run dist:win, which clears the default Windows package directories. The workflow still runs npm run dist:win on a fresh runner.",
    "One isolated Linux Docker attempt with --network none could not resolve github.com for the public pinned Electron download. The actual AppImage/deb builds then passed with Docker bridge networking; no credentials or private repository access were used."
  ]
}
```

## Branch rules and CI status

The workflow defines independent terminal checks `Windows required` and `Linux required`, with a separate AND-gated `Both platforms release readiness` job. A live GitHub REST check on 2026-09-29 returned HTTP 403 for both `GET /repos/socir9/OrbitChat/branches/integration/protection` and `GET /repos/socir9/OrbitChat/rulesets?includes_parents=true`, with the message “Upgrade to GitHub Pro or make this repository public to enable this feature.” Therefore the platform check names exist in Actions, but neither is configured as an enforced required status check. This is a GitHub plan/repository-feature blocker; issue #17 must remain open until enforcement is available. GitHub-hosted execution is not represented as PASS by this report.
