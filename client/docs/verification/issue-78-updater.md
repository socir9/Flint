# Issue #78 — Signed Desktop Updater

## Scope and behavior

The desktop client now has a main-process-owned updater for Windows NSIS and Linux AppImage, deb, and Arch pacman distributions. The About page exposes check, download, progress, cancel, retry, and apply/handoff states. Renderer IPC accepts only empty command payloads and never accepts a renderer-provided URL, path, package name, or command. Electron holds a per-userData single-instance lock before startup cleanup so a second process cannot remove an active staging directory.

Update metadata is a strict Ed25519-signed envelope over canonical JSON. The manifest has bounded size and validity, a schema/version/channel/minimum-version contract, and SHA-256, SHA-512, and byte size for all four artifacts. Every URL must remain under the configured HTTPS origin and path. Downloads stream into private per-download directories under user data, enforce size and SHA-256, reverify the staged file before use, and clean crash-leftover updater-owned directories on startup without following redirected entries or touching unrelated files. A persisted version floor rejects rollback.

Windows uses only the NSIS updater adapter. It disables automatic download/install, web installers, differential downloads, and downgrade behavior; its feed metadata must match the signed manifest, and Electron verifies the configured `OrbitChat` Authenticode publisher before controlled restart/install. Missing, redirected, or mismatched `app-update.yml` publisher/cache configuration fails closed; the adapter wraps the installed electron-updater signature hook and always passes the fixed `OrbitChat` publisher to its default Authenticode verifier. The controller also rejects the unsigned `isAdminRightsRequired` field in `latest.yml`, preventing that feed metadata from requesting the library's elevation helper. Linux does not start a package manager or request privilege escalation: after verification, the UI reveals the package in its folder for an explicit user-managed handoff. Development and unsupported installs fail closed.

Distribution behavior is explicit: Windows NSIS uses the signed manifest plus `latest.yml`, verified Authenticode, and controlled restart; AppImage is discovered only from validated `APPIMAGE`/`APPDIR` runtime paths and remains a user-assisted replace/launch handoff; deb uses dpkg ownership metadata and hands off to the system package manager; pacman uses the local pacman database and hands off to pacman. The app never invokes `sudo`, `dpkg`, or `pacman` itself.

## Deployment and key lifecycle

Update checks are disabled by default. A build must provide both `ORBITCHAT_UPDATE_SOURCE_URL` and `ORBITCHAT_UPDATE_TRUSTED_KEYS_JSON`; partial configuration fails the build. The source must be credential-free HTTPS with no query or fragment. The updater uses only this configured source and embedded public keys; it does not call GitHub/private repository APIs or require a PAT. The generated app embeds the source and public keys, never a private key. Changing either requires rebuilding and distributing the desktop application.

The trusted-key JSON is a map of 1–64 character key IDs to canonical base64 DER/SPKI Ed25519 public keys. One to eight keys are accepted. Keep signing private keys offline or in an approved signing service; never put them in source control, client build logs, or the application. Publish `update-manifest.json` at the configured base URL, with all signed artifact URLs below that same base path. Windows also needs its generic-provider `latest.yml` feed; its version, artifact URL, size, and SHA-512 must exactly match the signed manifest. The release/deployment pipeline must generate and publish those files atomically; this change does not publish releases or create signing credentials.

For rotation, add the next public key alongside the current key and distribute an app build containing both before signing manifests with the new key ID. Keep the old key through the migration window. Removing a compromised key requires distributing a newer trusted app build; remote metadata alone cannot revoke a key already embedded in installed clients.

## Trust acceptance

The positive authorized-source test uses a deterministic fetcher for the configured HTTPS URL `https://updates.example.test/releases/`, a runtime-generated Ed25519 key pair, and a valid signed newer compatible manifest; the controller reports the version as available. Negative tests reject key-ID/key mismatch, payload substitution, malformed schema, cross-origin redirects, same-origin redirects that escape the configured base path, and unsigned NSIS `isAdminRightsRequired` metadata. A separate loopback HTTP server exercises actual manifest/artifact streaming only with `allowLocalHttpForTests`; production source parsing rejects HTTP. This is implementation evidence, not a live TLS service, production feed, or production signing operation.

## Test Evidence

All entries below are local self-reported process results, not authenticated GitHub Actions evidence. Windows commands ran in PowerShell on Windows 11 with Node 22.16.0/npm 11.6.3. Linux updater tests ran in the repository's disposable Debian Trixie Docker image with Node 22.23.1 and external networking disabled. No host GUI, camera, microphone, display capture, system audio, or notification service was accessed.

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "npm run test:release",
      "environment": "Windows 11 PowerShell; Node 22.16.0/npm 11.6.3; Electron 43.7.6; Vitest 4.1.11; final source",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/artifacts/coverage/; local terminal result",
      "reason": "Contracts, formatting, lint, both TypeScript projects, and coverage gate passed; 55 files / 522 tests; statements 91.07%, branches 85.36%, functions 90.85%, lines 94.30%. One earlier run hit the unrelated slowmode countdown timing race recorded below; the same gate passed on rerun."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "npm run test:updater",
      "environment": "Windows 11 PowerShell; Node 22.16.0; Vitest/jsdom; final source",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local terminal result",
      "reason": "9 files / 72 tests passed, including authorized HTTPS-equivalent signed-source discovery, wrong-key/payload/path negative checks, NSIS publisher enforcement and elevation rejection, all four distributions, IPC security, stale-stage restart cleanup, apply/handoff failure retry, and pacman handoff."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": ".\\node_modules\\.bin\\vitest.cmd run tests/unit/update-controller-flow.test.ts",
      "environment": "Windows 11 PowerShell; Node 22.16.0; signed manifest/fetch fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local terminal result",
      "reason": "17/17 controller tests passed, including unsigned NSIS elevation-metadata rejection, network retry, handoff retry, stale-artifact rejection, restart-before-apply, and pacman handoff."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "npm run test:security",
      "environment": "Windows 11 PowerShell; Node 22.16.0; Vitest/jsdom; final source",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local terminal result",
      "reason": "6 files / 42 tests passed, including trusted sender enforcement, strict updater payloads, no renderer-controlled URL/path/command, and IPC listener cleanup."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": ".\\node_modules\\.bin\\vitest.cmd run tests/unit/nsis-updater.test.ts",
      "environment": "Windows 11 PowerShell; Node 22.16.0; mocked upstream Authenticode verifier",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local terminal result",
      "reason": "4/4 tests passed: missing/wrong publisher or cache config blocks check/download, and valid config passes exactly the OrbitChat publisher to the upstream Authenticode verifier."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": ".\\node_modules\\.bin\\vitest.cmd run tests/unit/update-manifest.test.ts",
      "environment": "Windows 11 PowerShell; Node 22.16.0; deterministic HTTPS-source fetcher and loopback-only HTTP transfer fixture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local terminal result",
      "reason": "16/16 trust/version tests passed: valid signed newer release accepted; key/payload/schema/path/redirect/expiry failures rejected."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": ".\\node_modules\\.bin\\vitest.cmd run tests/unit/update-distribution.test.ts",
      "environment": "Windows 11 PowerShell; Node 22.16.0; injected filesystem fixtures",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local terminal result",
      "reason": "6/6 passed for NSIS, AppImage, deb, pacman, development, unsupported architectures/platforms, and conflicting package signals."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": ".\\node_modules\\.bin\\vitest.cmd run tests/unit/update-version-floor.test.ts",
      "environment": "Windows 11 PowerShell; Node 22.16.0; temporary userData profiles",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local terminal result",
      "reason": "2/2 rollback tests passed for monotonic version persistence and malformed/redirected state rejection."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "npm run test:packaging",
      "environment": "Windows 11 PowerShell; Node 22.16.0; final source",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local terminal result",
      "reason": "20 tests passed, including updater build defaults/key validation and Windows publisher/cache metadata."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "npm run build",
      "environment": "Windows 11 PowerShell; Electron 43.7.6; final production build; updater source unset",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/dist/renderer and client/dist/electron; local terminal result",
      "reason": "Production renderer, main, and preload builds passed. Vite emitted its existing large LiveKit chunk warning."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "$env:CI='1'; $env:ELECTRON_TEST_MODE='1'; $env:PLAYWRIGHT_HTML_OPEN='never'; $env:ORBITCHAT_RENDERER_E2E_PORT='4173'; npm run test:e2e:renderer",
      "environment": "Windows 11; headless Playwright Chromium; deterministic renderer adapters",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/artifacts/renderer-e2e/; local terminal result",
      "reason": "5/5 renderer E2E tests passed. Port 4173 avoids the host's Windows TCP exclusion range containing the default 5173."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "$env:CI='1'; $env:ELECTRON_TEST_MODE='1'; $env:PLAYWRIGHT_HTML_OPEN='never'; npm run test:e2e:electron",
      "environment": "Windows 11; hidden Electron 43.7.6; deterministic native adapters; no real media devices",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/artifacts/electron-e2e/; local terminal result",
      "reason": "3 passed, including the same-profile second-process lock regression; the separate Linux-only native D-Bus notification test was skipped on Windows."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "npm run test:e2e:electron (Linux-only native D-Bus notification test)",
      "environment": "Windows 11; hidden Electron E2E runner",
      "result": "SKIPPED",
      "source": "self-reported",
      "artifact": "client/artifacts/electron-e2e/; local terminal result",
      "reason": "The test requires the isolated Linux D-Bus notification service and is intentionally skipped on Windows."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "npm run icons; npm run build; node --input-type=module -e 'import { preparePackageOutput } from \"./scripts/package-output.mjs\"; await preparePackageOutput(\"windows\", \"../dist/issue-78-updater-verification-20260929\");'; $env:CSC_IDENTITY_AUTO_DISCOVERY='false'; $env:WIN_CSC_LINK=''; $env:WIN_CSC_KEY_PASSWORD=''; .\\node_modules\\.bin\\electron-builder.cmd --win nsis --publish never --config.directories.output=../dist/issue-78-updater-verification-20260929; node --input-type=module -e 'import { stagePackageOutput, verifyPackageOutput } from \"./scripts/package-output.mjs\"; const outputRoot = \"../dist/issue-78-updater-verification-20260929\"; await stagePackageOutput(\"windows\", outputRoot); console.log(JSON.stringify(await verifyPackageOutput(\"windows\", outputRoot)));'",
      "environment": "Windows 11 PowerShell; Electron 43.7.6; electron-builder 26.15.3; isolated output root; signing discovery disabled and no signing credentials",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "dist/issue-78-updater-verification-20260929/windows/OrbitChat-Setup-0.1.0-rc.0.exe (112,794,215 bytes); unpacked app and app.asar",
      "reason": "The unsigned NSIS installer and unpacked application passed package verification. Existing shared dist/windows and dist/win-unpacked outputs were not modified."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "$root='I:\\orbi chat\\dist\\issue-78-updater-verification-20260929'; Get-Content \"$root\\win-unpacked\\resources\\app-update.yml\"; Get-AuthenticodeSignature \"$root\\windows\\OrbitChat-Setup-0.1.0-rc.0.exe\" | Format-List Status,StatusMessage; Get-Item \"$root\\windows\\OrbitChat-Setup-0.1.0-rc.0.exe\" | Select-Object Length",
      "environment": "Windows 11 PowerShell; no installer execution",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "dist/issue-78-updater-verification-20260929/win-unpacked/resources/app-update.yml; local terminal result",
      "reason": "Publisher is OrbitChat, updater cache is updates, generated update source/key map is empty by default, and final installer Authenticode status is NotSigned as expected without credentials."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "npm audit --audit-level=high",
      "environment": "Windows 11 PowerShell; npm 11.6.3; full dependency tree",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local npm audit output",
      "reason": "0 vulnerabilities after same-major Electron/Vitest patches and semver-compatible transitive updates."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "node --test scripts/workflow-contract.test.mjs",
      "environment": "Windows 11 PowerShell; Node 22.16.0; js-yaml workflow parser",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local terminal result",
      "reason": "14/14 workflow contract tests passed, including exact Windows/Linux updater suite and machine-evidence policy alignment."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "git diff --cached --binary | docker run --rm --pull never --network none --read-only -i zricethezav/gitleaks:v8.24.2 stdin --no-banner --redact",
      "environment": "Windows 11; cached Gitleaks 8.24.2 image; network disabled; .tmp and .vscode excluded",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local terminal result",
      "reason": "Scanned the final staged updater changes with cached Gitleaks 8.24.2 offline; no leaks found."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker build --file Dockerfile.e2e --target e2e-build --tag orbitchat-issue-78-updater:linux-20260930 .",
      "environment": "Windows 11 host; Docker Desktop Linux engine; pinned Debian Trixie image; Node 22.23.1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local Docker image orbitchat-issue-78-updater:linux-20260930",
      "reason": "Disposable image built from the final client source and current lockfile; no host distribution output was mounted."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker run --rm --network none --env DISABLE_TELEMETRY=1 orbitchat-issue-78-updater:linux-20260930 npm run test:updater",
      "environment": "Debian Trixie container; Node 22.23.1; network disabled; loopback-only test HTTP server",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local terminal result",
      "reason": "9 files / 72 tests passed on final source, including the NSIS configuration and elevation guards, pacman handoff, and all recovery regressions."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "$env:CI='1'; $env:ELECTRON_TEST_MODE='1'; $env:PLAYWRIGHT_HTML_OPEN='never'; npm run test:e2e:renderer",
      "environment": "Windows 11 PowerShell; headless Playwright Chromium",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "local terminal result",
      "reason": "Vite preview received EACCES because Windows reserves TCP 5173 in an excluded range. The renderer E2E port is now configurable and the final run passed on 4173."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "npm run test:release",
      "environment": "Windows 11 PowerShell; initial controller rejection of isAdminRightsRequired metadata",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "local terminal result",
      "reason": "TypeScript declarations omit this electron-updater runtime field. An `in`-guard now narrows it safely; the final release gate passed with 522 tests."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "npm run test:release",
      "environment": "Windows 11 PowerShell; one final-gate attempt after NSIS elevation-metadata rejection",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "local terminal result",
      "reason": "An unrelated slowmode test expected 30 seconds but observed 31 at its countdown tick boundary. No unrelated code changed; the same gate passed on rerun with 522 tests."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "npm run test:release",
      "environment": "Windows 11 PowerShell; intermediate source before final formatting/lint corrections",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "local terminal result",
      "reason": "An intermediate run stopped at Prettier/ESLint findings in updater files. Those findings were fixed; the final release gate passed with 522 tests."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "npm run test:release",
      "environment": "Windows 11 PowerShell; intermediate final-guard test source before removing an unused fixture parameter",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "local terminal result",
      "reason": "ESLint flagged an unused test-spy parameter. The parameter was removed; the final release gate passed with 522 tests."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "npm run typecheck",
      "environment": "Windows 11 PowerShell; initial NSIS trust-guard and single-instance test patch",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "local terminal result",
      "reason": "The initial patch needed a YAML record narrowing and the Playwright testInfo callback argument; both were fixed and typecheck passed in the final release gate."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "npm run build",
      "environment": "Windows 11 PowerShell; first generated-config build attempt",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "local terminal result",
      "reason": "The generated trusted-key map was widened to unknown by a redundant Object.fromEntries conversion. Passing the generated string map directly fixed the type error; subsequent production and package builds passed."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "$env:CI='1'; $env:ELECTRON_TEST_MODE='1'; $env:PLAYWRIGHT_HTML_OPEN='never'; npm run test:e2e:electron",
      "environment": "Windows 11; hidden Electron; intermediate source",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "local Playwright output",
      "reason": "The secure-startup assertion expected the pre-updater preload API list. The allowlist was updated for the typed updater methods; the final rerun passed."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "npm audit --audit-level=high",
      "environment": "Windows 11 PowerShell; npm 11.6.3; before dependency remediation",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "local npm audit output",
      "reason": "Six advisories were reported in Electron, Vitest, brace-expansion, and fast-uri. Same-major and semver-compatible fixes were applied; the final audit reports zero vulnerabilities."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "npm run dist:linux; npm run dist:arch; sh scripts/linux-package-smoke.sh",
      "environment": "No disposable Linux package-lifecycle run in this task",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none — not run",
      "reason": "Linux updater logic was exercised on final source in Docker, but full distribution package builds/installation and package-manager handoff were not run locally."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "GitHub Actions Client run 36700836636: Windows quality, NSIS packaging, hidden Electron, and Windows machine evidence",
      "environment": "PR #95; source SHA d42f97a89a6a03f13bfdd0a345b7eaf6115c3659; one read on 2026-09-30",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "https://github.com/socir9/OrbitChat/actions/runs/36700836636",
      "reason": "All listed Windows jobs concluded failure with steps null/zero. GitHub Actions budget/quota prevented jobs from starting; no test process executed. No reruns were requested."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "GitHub Actions Client run 36700836636: Linux quality, AppImage/deb packaging, Electron E2E, Arch, and Linux machine evidence",
      "environment": "PR #95; source SHA d42f97a89a6a03f13bfdd0a345b7eaf6115c3659; one read on 2026-09-30",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "https://github.com/socir9/OrbitChat/actions/runs/36700836636",
      "reason": "All listed Linux jobs concluded failure with steps null/zero. GitHub Actions budget/quota prevented jobs from starting; no test process executed. No reruns were requested."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "GitGuardian Security Checks on PR #95",
      "environment": "GitHub Actions PR run 36700836636; source SHA d42f97a89a6a03f13bfdd0a345b7eaf6115c3659",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "https://github.com/socir9/OrbitChat/actions/runs/36700836636",
      "reason": "The GitGuardian check run completed successfully; this does not change the zero-step classification of platform test jobs."
    }
  ],
  "limitations": [
    "Production release feed: NOT CONFIGURED / NOT RUN. The HTTPS-equivalent signed source is a deterministic test fixture, not a live service.",
    "Production trusted private signing operation: NOT RUN. The Ed25519 test key pair is generated at runtime and no private key is stored in the repository.",
    "Unsigned local NSIS packaging: PASS. Production Authenticode: NOT RUN. The final local installer is NotSigned because production credentials are unavailable; it was verified but not installed or executed.",
    "Linux privileged installation: NOT RUN. No dpkg or pacman invocation, sudo path, or package-manager password prompt was implemented or executed.",
    "No Linux distribution package build/install or package-manager action was run; updater tests used a disposable container and deterministic package fixtures.",
    "GitHub Client run 36700836636, Integration run 36700836661, and Test evidence run 36700836652 all ended with failure conclusions but every job reported null/zero executed steps. GitHub CI: NOT RUN — Actions budget/quota prevented jobs from starting. GitGuardian Security Checks passed. No reruns were requested; this report remains self-reported local evidence."
  ]
}
```

## Acceptance status

Local implementation and Windows/Linux updater regression suites are complete. The release endpoint, private signing service, Authenticode credentials, full Linux package lifecycle, and hosted Actions provenance remain deployment/CI work; do not treat this report as a published update or a CI-produced acceptance claim.
