# DDNS Production Endpoint — `ghostdrive.zapto.org`

## Status

**Client configuration: PASS. Public deployment: BLOCKED. Not merge-ready.** The production client
defaults to `https://ghostdrive.zapto.org/api/v1/`, derives
`wss://ghostdrive.zapto.org/api/v1/realtime`, and rejects production HTTP, localhost/loopback,
credentials, query strings, and fragments. Development/test remain on
`http://127.0.0.1:8000/api/v1/`. Packaged Electron uses the standard secure `orbitchat://app`
origin with `webSecurity`, sandbox, context isolation, and `nodeIntegration:false` unchanged.

This branch is `feat/ddns-production-endpoint`, based on integration SHA
`7725d3ff07e5f3d4a898d00359a0bee49306a0ac`. It does not change the #78 updater feed or keys.

## Client and Bundle Behavior

`client/src/shared/api-endpoint.ts` is the single source of truth. `VITE_API_BASE_URL` can override
the official endpoint for staging only when it is credential-free HTTPS in production.
`VITE_PUBLIC_CONNECT_ORIGINS_JSON` accepts only explicit HTTPS/WSS origins for confirmed external
LiveKit/storage listeners. Since those public origins/ports have not been selected, none were
guessed or embedded. The Vite CSP is generated from the validated API/origin config.

The hidden production-renderer smoke runs Electron against the actual production Vite bundle and
intercepts the login request locally. It verifies the `ApiClient` sends
`https://ghostdrive.zapto.org/api/v1/auth/login` with `Origin: orbitchat://app`; it does not contact
the public service. An unpacked Windows production build was created under
`dist/ddns-production-endpoint-final-20260930/win-unpacked`; its `app.asar` entry JS contains the
DDNS HTTPS API and its index CSP allows DDNS HTTPS/WSS without localhost API sources. The unpacked
app/installer was not launched. This is production-bundle evidence, not installed-app acceptance.

## Public DNS, TLS, and Service Probes

Observed from the Windows development host on 2026-09-30:

| Check                               | Result                                                                                                                                                                     |
| ----------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| DNS A                               | PASS: `ghostdrive.zapto.org` resolved to `83.10.148.204` at probe time; this IP is not embedded in the client.                                                             |
| DNS AAAA                            | No AAAA record returned.                                                                                                                                                   |
| TLS                                 | PASS: `curl` reported TLS verification result `0` for `https://ghostdrive.zapto.org`.                                                                                      |
| API readiness                       | FAIL / BLOCKED: `/api/v1/health/ready` returned HTTP 200 with body `JTF MCP gateway OK`, not OrbitChat readiness JSON.                                                     |
| CORS preflight                      | FAIL / BLOCKED: OPTIONS with `Origin: orbitchat://app` reached the same Caddy gateway and returned plain text without `Access-Control-Allow-Origin` or credential headers. |
| TCP 443                             | Reachable, but serves the unrelated gateway.                                                                                                                               |
| TCP 7880, 7882, 9000, 5349          | Not reachable from this host.                                                                                                                                              |
| TCP 7881                            | Reachable, but its service was not identified as LiveKit.                                                                                                                  |
| UDP media/TURN                      | NOT RUN. The deployed range is unknown and no external UDP probe was available.                                                                                            |
| Live OrbitChat auth/realtime/upload | NOT RUN; the public route does not reach the app API.                                                                                                                      |

The TLS listener is working, but the DDNS hostname currently points to a Caddy MCP gateway, not
OrbitChat. Do not use HTTP 200 alone as health acceptance.

## Port and Service Inventory

The root Compose file is development-only and binds its host ports to loopback. Internal service
addresses remain Docker DNS:

| Service           | Internal endpoint          | Public requirement/status                                                                                                   |
| ----------------- | -------------------------- | --------------------------------------------------------------------------------------------------------------------------- |
| API/REST/realtime | `api:8000`                 | TCP 443 at a TLS reverse proxy, forwarded internally to API 8000. Never expose 8000 directly. Current proxy route is wrong. |
| PostgreSQL        | `postgres:5432`            | Private only.                                                                                                               |
| Redis             | `redis:6379`               | Private only.                                                                                                               |
| ClamAV            | internal scanner, TCP 3310 | Private only.                                                                                                               |
| MinIO S3          | `minio:9000`               | Private internally; requires a confirmed client-reachable TLS S3 endpoint. Public TCP 9000 probe failed.                    |
| MinIO console     | `minio:9001`               | Private only; never expose.                                                                                                 |
| LiveKit signaling | `livekit:7880`             | Private internally; requires a confirmed public WSS listener/reverse-proxy topology. Public TCP 7880 probe failed.          |

Current LiveKit self-hosting guidance separates TLS-proxied signaling from ICE/TCP fallback
(commonly TCP 7881), a configured UDP mux (commonly UDP 7882) or UDP media range (commonly
50000–60000), and optional TURN. The repository's LiveKit command currently uses `--dev` and has
no production UDP range, TURN certificate, or public advertised address. These defaults are
candidates from current documentation, **not a final port inventory**. Do not map ports from the
unverified TCP 7881 result.

Automatic router/firewall management is **NOT IMPLEMENTED / NOT RUN** on this client branch.
`AGENTS.md` assigns root Compose/deployment to Bootstrap and `server/**`/backend infrastructure to
Backend. No port lease, host firewall rule, router UI, router credential, privileged container,
host networking, or Docker socket was used. Development/test automapping remains absent/disabled.

Before a manual fallback table can be finalized, Bootstrap/Backend must select the reverse proxy,
LiveKit public port/range/TURN config, and MinIO S3 TLS endpoint. Until then, open only the known
proxy port TCP 443 for its intended owner; do not use DMZ, wildcard rules, `0-65535`, direct API
8000, PostgreSQL 5432, Redis 6379, ClamAV 3310, or MinIO console 9001.

## Backend and Deployment Blockers

- Production `ORBITCHAT_ALLOWED_HOSTS` must include exactly the DDNS host (plus only required proxy
  health names), and `TrustedHostMiddleware` must remain enabled.
- Production credentialed CORS must allow exact origin `orbitchat://app`; development/test must
  retain the Vite loopback origin. No wildcard CORS.
- Backend refresh currently sets `SameSite=Strict`. Since the packaged custom origin is cross-site
  from the HTTPS API, confirm refresh behavior and add/test an Origin or CSRF-token defense before
  changing to `SameSite=None; Secure`.
- Keep internal `ORBITCHAT_LIVEKIT_URL` and `ORBITCHAT_MINIO_ENDPOINT` on Docker DNS. Configure
  public WSS and S3 endpoints only after the real proxy/port/CORS policy is chosen.
- Root `compose.yaml`, `deploy/server.env.example`, `server/**`, `infra/**`, and production Caddy
  configuration were not modified because they belong to Bootstrap/Backend owners. CR-015 records
  the requested CORS/session/public-endpoint work; CR-016 records the network-manager handoff.

## Test Evidence

All local results are self-reported. No secrets, router credentials, certificate private keys,
tokens, host GUI/media devices, router mappings, or firewall rules were used.

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "npm run test:release",
      "environment": "Windows 11; Node 22.16.0/npm 11.6.3; Electron 43.7.6; Vitest 4.1.11",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/artifacts/coverage/",
      "reason": "56 files / 534 tests; statements 91.01%, branches 85.47%, functions 90.93%, lines 94.16%."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "npm run test:security",
      "environment": "Windows 11; Node 22.16.0; Vitest/jsdom",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local terminal",
      "reason": "6 files / 43 tests passed."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "npm run typecheck",
      "environment": "Windows 11; Node 22.16.0; TypeScript 6.0.3",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local terminal",
      "reason": "Renderer and Electron projects passed."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "npm run build",
      "environment": "Windows 11; Vite 8.1.4; Electron 43.7.6; production",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/dist/renderer and client/dist/electron",
      "reason": "Production build passed; existing >500 kB LiveKit chunk warning remains."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "node_modules/.bin/vitest.cmd run tests/unit/api-endpoint.test.ts",
      "environment": "Windows 11; Vitest",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local terminal",
      "reason": "11/11 passed for local dev/test, HTTPS production default, unsafe production URL rejection, staging HTTPS override, trailing slash, WSS derivation, and CSP origins."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "node --test scripts/workflow-contract.test.mjs",
      "environment": "Windows 11; Node 22.16.0; js-yaml",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local terminal",
      "reason": "15/15 workflow contract tests passed."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "CI=1 ELECTRON_TEST_MODE=1 PLAYWRIGHT_HTML_OPEN=never ORBITCHAT_RENDERER_E2E_PORT=4173 npm run test:e2e:renderer",
      "environment": "Windows 11; headless Chromium; deterministic test mode",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/artifacts/renderer-e2e/",
      "reason": "5/5 passed; 4173 avoids the host's excluded port range around 5173."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "CI=1 ELECTRON_TEST_MODE=1 PLAYWRIGHT_HTML_OPEN=never npm run test:e2e:electron",
      "environment": "Windows 11; hidden Electron; test renderer",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/artifacts/electron-e2e/",
      "reason": "4 passed; 2 expected skips (Linux D-Bus and production-renderer-only DDNS smoke)."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "npm run build; CI=1 ELECTRON_TEST_MODE=1 PLAYWRIGHT_HTML_OPEN=never ORBITCHAT_E2E_PRODUCTION_RENDERER=1 npm run test:e2e:electron:production-endpoint",
      "environment": "Windows 11; hidden Electron; production renderer; local intercepted fixture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/artifacts/electron-e2e/",
      "reason": "1/1 passed; actual ApiClient login used https://ghostdrive.zapto.org/api/v1/auth/login with Origin orbitchat://app. No public server was contacted."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker build --file Dockerfile.e2e --target e2e-runtime --tag orbitchat-ddns-production-e2e:20260930 .",
      "environment": "Windows 11 host; Docker Desktop Linux engine; pinned Debian Trixie; Node 22.23.1; client directory context",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local Docker image orbitchat-ddns-production-e2e:20260930",
      "reason": "Hardened non-root Electron/Xvfb/D-Bus runtime image built from the current client source."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "client",
      "command": "docker run --rm --network none --security-opt seccomp=client/scripts/chromium-seccomp.json --init --shm-size=1g --memory 2g --cpus 2 --env CI=1 --env ELECTRON_TEST_MODE=1 --env PLAYWRIGHT_HTML_OPEN=never --env ORBITCHAT_E2E_PRODUCTION_RENDERER=1 orbitchat-ddns-production-e2e:20260930 sh -lc 'set -e; node ./scripts/clean.mjs; node ./node_modules/vite/bin/vite.js build; node ./scripts/build-electron.mjs; dbus-run-session -- xvfb-run --auto-servernum --server-args=\"-screen 0 1920x1080x24 -ac +extension RANDR\" node node_modules/@playwright/test/cli.js test --config playwright.electron.config.ts tests/e2e/electron/production-endpoint.spec.ts'",
      "environment": "Debian Trixie container; Node 22.23.1; Xvfb/D-Bus; external network disabled; sandbox enabled",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local container test output",
      "reason": "1/1 production-renderer smoke passed; local interception observed the DDNS HTTPS login path and orbitchat://app origin without egress."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "node_modules/.bin/asar list/extract inspection of dist/ddns-production-endpoint-final-20260930/win-unpacked/resources/app.asar",
      "environment": "Windows 11; electron-builder 26.15.3; no package launch",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "dist/ddns-production-endpoint-final-20260930/win-unpacked/resources/app.asar",
      "reason": "Production bundle embeds the DDNS API; CSP allows DDNS HTTPS/WSS and has no localhost API source. The app was unpacked but not launched as an installer."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "npm audit --audit-level=high",
      "environment": "Windows 11 PowerShell; npm 11.6.3; full client dependency tree",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local terminal output",
      "reason": "0 vulnerabilities."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "git diff --cached --binary | docker run --rm --pull never --network none --read-only -i zricethezav/gitleaks:v8.24.2 stdin --no-banner --redact",
      "environment": "Windows 11; cached Gitleaks 8.24.2; network disabled; .tmp/.vscode excluded",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local terminal output",
      "reason": "The final staged DDNS change set was scanned; no leaks found."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "npm audit --audit-level=high",
      "environment": "Windows 11 PowerShell; npm 11.6.3; full client dependency tree",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local npm audit output",
      "reason": "0 vulnerabilities."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "git diff --cached --binary | docker run --rm --pull never --network none --read-only -i zricethezav/gitleaks:v8.24.2 stdin --no-banner --redact",
      "environment": "Windows 11; cached Gitleaks 8.24.2; network disabled; only explicitly staged task files",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local terminal output",
      "reason": "The exact staged patch was scanned; no leaks found."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "Resolve-DnsName ghostdrive.zapto.org -Type A; Resolve-DnsName ghostdrive.zapto.org -Type AAAA",
      "environment": "Windows 11; 2026-09-30",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local terminal",
      "reason": "A resolved to 83.10.148.204 at probe time; no AAAA returned; IP is not embedded in the client."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "curl.exe -sS --max-time 20 -o NUL -w health_status=%{http_code};remote_ip=%{remote_ip};tls_verify=%{ssl_verify_result} https://ghostdrive.zapto.org/api/v1/health/ready",
      "environment": "Windows 11; curl with certificate verification enabled",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local terminal",
      "reason": "TLS verify result 0 and HTTP 200; this only proves TLS/hostname, not OrbitChat health."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "curl.exe -sS --max-time 20 https://ghostdrive.zapto.org/api/v1/health/ready",
      "environment": "Windows 11; public HTTPS",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "local terminal",
      "reason": "Response body was JTF MCP gateway OK, not OrbitChat readiness JSON; production API route is blocked/misrouted."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "curl.exe -sS --max-time 20 -i -X OPTIONS -H Origin:orbitchat://app -H Access-Control-Request-Method:POST -H Access-Control-Request-Headers:content-type https://ghostdrive.zapto.org/api/v1/auth/login",
      "environment": "Windows 11; public endpoint; no credentials sent",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "local terminal",
      "reason": "Caddy gateway returned plain text without Access-Control-Allow-Origin/Allow-Credentials; backend CORS is not reached."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "PowerShell Test-NetConnection checks for TCP 443, 7880, 7881, 7882, 9000, 5349",
      "environment": "Windows 11; TCP only",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "local terminal",
      "reason": "443 reachable; 7880/7882/9000/5349 unreachable; 7881 reachable but service identity unverified. UDP was not probed."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "External UDP probe for configured LiveKit media/TURN range",
      "environment": "No external UDP probe host/tool and no production range configured",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none - not run",
      "reason": "Current Compose uses LiveKit --dev and declares no production media range or TURN listener."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "Installed packaged-client authentication/upload smoke against public OrbitChat API",
      "environment": "Public DDNS currently routes to Caddy gateway; unpacked package GUI was not launched",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none - not run",
      "reason": "The hidden production-renderer fixture passed, but live packaged auth/upload cannot pass until public API/CORS routes to OrbitChat."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "backend",
      "command": "Backend production host/CORS/refresh-cookie configuration tests",
      "environment": "No server/** changes on this client-owned branch",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none - not run",
      "reason": "Backend configuration was not modified; Backend owns TrustedHost, CORS, cookie/CSRF, LiveKit and MinIO settings."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "PCP/NAT-PMP/UPnP lease and host firewall manager tests/real gateway smoke",
      "environment": "No manager implemented; no explicit real-router opt-in",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none - not run",
      "reason": "No router mapping or firewall rule was created. Host-side network automation belongs to Bootstrap/Backend ownership and requires final service port configuration."
    }
  ],
  "limitations": [
    "Production client config and local production-renderer smoke PASS, but public API/CORS/auth/realtime/upload are BLOCKED because DDNS returns a Caddy MCP gateway response instead of OrbitChat.",
    "Backend CR-015 must set exact TrustedHost/CORS and resolve SameSite=Strict refresh-cookie behavior with CSRF protection before production session refresh is accepted.",
    "Public LiveKit WSS/UDP/TCP/TURN and MinIO S3 endpoints/ports are not configured or verified; TCP 7881 was reachable but not identified.",
    "Production release feed: NOT CONFIGURED / NOT RUN. The client points at the official DDNS URL, but that public route is not serving OrbitChat.",
    "Production trusted private signing operation: NOT RUN. No private signing key was created or used for this client endpoint task.",
    "Production Authenticode: NOT RUN. No signed installer was produced; only the unpacked production directory was inspected.",
    "Linux privileged package installation: NOT RUN. No dpkg/pacman install or removal was attempted.",
    "No automatic router mapping or host firewall manager was added. No ports or rules were changed. Final port inventory awaits the real proxy/LiveKit/MinIO config and Bootstrap/Backend implementation.",
    "The build output is unpacked and inspected; no installer/package GUI was launched. Production endpoint remains not merge-ready until public-service probes pass."
  ]
}
```

## Merge Status

**BLOCKED / DO NOT MERGE.** Merge only after the hostname serves OrbitChat, exact CORS and refresh
CSRF are validated, public LiveKit/storage endpoints and port inventory are finalized, and the
required deployment owner work is complete.
