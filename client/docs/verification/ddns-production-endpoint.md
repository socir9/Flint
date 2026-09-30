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

The root development Compose still uses LiveKit `--dev` and remains loopback-only. The separate
production-like Compose example and typed host-network inventory now describe candidate TLS
signaling, TCP/UDP media, TURN, and a 100-port relay range. They are configuration/build evidence,
not production reachability proof or a final owner-approved public inventory.

A separate Linux host-side manager now exists under `infra/network`; it is not part of FastAPI or
the desktop client. Automapping and managed firewall remain disabled by default and require
explicit production opt-in. Its PCP/NAT-PMP/IGD2 helpers use finite leases, exact owner/target
checks, bounded create/delete verification, and never replace a foreign mapping. The only managed
firewall is exact firewalld runtime rules with finite expiry; unsupported active firewalls fail
closed. Fake-gateway/firewall tests pass. No real gateway discovery, router mapping, or host
firewall change was performed in this Windows/Docker Desktop workspace.

The code inventory rejects PostgreSQL 5432, Redis 6379, ClamAV 3310, MinIO console 9001, SSH,
Docker administration, internal API/LiveKit/MinIO ports, and relay ranges above 100 ports. Do not
use DMZ, wildcard rules, `0-65535`, direct API 8000, or any of the denied service ports.

## Backend and Deployment Blockers

- The local backend configuration now requires the exact production host/origin, keeps
  `TrustedHostMiddleware`, and uses `SameSite=None; Secure` only with exact Origin enforcement for
  cookie-authenticated mutations. Focused backend configuration/health tests pass 21/21. This code
  has not been deployed to the public host.
- Internal `ORBITCHAT_LIVEKIT_URL` and `ORBITCHAT_MINIO_ENDPOINT` remain Docker DNS endpoints. The
  production example sets TLS public LiveKit/S3 endpoints and
  `MINIO_API_CORS_ALLOW_ORIGIN=orbitchat://app`; Compose interpolation passes, but public CORS,
  presigned upload/download, WebSocket, and LiveKit media have not been verified.
- The production-like Compose/deploy examples and generated Caddy fragment are present and validate
  locally. The live host Caddyfile, certificates, firewall, router, and service deployment were
  not inspected or changed. The public hostname still returns the unrelated Caddy MCP gateway, so
  production auth/realtime/upload acceptance remains blocked.

## Host Network Manager Records

All real gateway rows remain NOT RUN. The host is Windows 11 with a Docker Desktop Linux VM; the
Linux production helper has no safe direct access to a Linux host's LAN/default route or SSDP
multicast here. The opt-in router command was not invoked, and no real router API or firewall rule
was touched.

| Record | Result | Evidence |
| --- | --- | --- |
| `NATIVE_HELPER_BUILD` | PASS | Clean pinned Alpine 3.21 builder; both helpers compile; PCP and MiniUPnP resolved commits are asserted. Initial missing-`git` attempt is recorded separately as superseded. |
| `NATIVE_HELPER_UNIT` | PASS | CTest fake adapter covers 16 lifecycle/input cases, including immediate/delayed/persistent delete, delayed/missing/mismatched create, finite lease cleanup, renewal, and foreign mapping protection. |
| `ROUTER_DISCOVERY` | NOT RUN | No safe Linux production-host LAN/default-route access from this workstation. |
| `ROUTER_CREATE` | NOT RUN | No temporary router mapping was created. |
| `ROUTER_CREATE_VERIFY` | NOT RUN | Native/fake verification passed; no live gateway response exists. |
| `ROUTER_DELETE` | NOT RUN | No real mapping was created or deleted. |
| `ROUTER_DELETE_VERIFY` | NOT RUN | UPnP bounded GET verification and PCP/NAT-PMP delete acknowledgments are unit/build validated only. |
| `ROUTER_LEASE` | NOT RUN | Fake smoke requests 120 seconds; no real lease was granted. |
| `PROTOCOL_FALLBACK` | NOT RUN | Auto-mode fallback is fake-tested; real PCP/NAT-PMP/UPnP support and selected protocol are unknown. |
| `CGNAT` | NOT RUN | Unit classification covers `100.64.0.0/10` and RFC1918; no real gateway WAN IPv4 was available. |
| `DDNS_MATCH` | NOT RUN | The observed A record is `83.10.148.204`; no gateway WAN IPv4 was available for comparison. |
| `FIREWALL` | PASS (tests only) | firewalld exact-rule fake tests pass; no host firewall rules were changed. |
| `SECURITY` | PASS | Internal/external denylist, bounded range, subprocess argv, exact owner checks, foreign mapping preservation, and local Gitleaks are covered. |
| `WINDOWS_NATIVE_BUILD` | NOT APPLICABLE | Native helpers/systemd manager target Linux production servers, not the Windows Electron client. |

## Real Deployment Acceptance Records

| Record | Result | Evidence |
| --- | --- | --- |
| `REAL_HOST_ACCESS_BLOCKED` | BLOCKED | No already-authorized Linux production shell/session is available in this Windows workspace. No SSH/config/credential discovery was attempted. |
| `DNS_A` | PASS | `ghostdrive.zapto.org` resolved to `83.10.148.204` on 2026-09-30. |
| `DNS_AAAA` | PASS | Resolver returned `ENODATA`; no AAAA record was present. |
| `TLS` | FAIL | 443 authorized: CN `ghostdrive.zapto.org`, Let's Encrypt YE2, valid 2026-08-25 through 2026-11-23. 8443 failed trusted-chain validation (`SEC_E_UNTRUSTED_ROOT` / `UNABLE_TO_GET_ISSUER_CERT_LOCALLY`). 9443 authorized with the same CN/issuer/expiry, but its response was an empty Caddy 200, not proven S3. |
| `CADDY_EXISTING_ROUTE` | PASS | Public `GET /` still returns `JTF MCP gateway OK`; the existing root service was not changed. |
| `CADDY_HOST_CONFIG` | BLOCKED | The active host Caddyfile cannot be inspected or merged without authorized production-host access. No reload was attempted. |
| `CADDY_FRAGMENT_VALIDATION` | PASS | The standalone OrbitChat Caddy fragment validates in isolated Caddy 2.10.2; this does not validate the host's merged config. |
| `CADDY_ORBITCHAT_API` | FAIL | `GET /api/v1/health/ready` still routes to `JTF MCP gateway OK`, not OrbitChat. |
| `PUBLIC_HEALTH` | FAIL | HTTP 200 body is the JTF gateway string, not the OrbitChat readiness payload/schema. |
| `CORS` | FAIL | Credential-free OPTIONS preflight reaches JTF and returns no expected `Access-Control-Allow-Origin`/credentials headers. |
| `CORS_UNEXPECTED_ORIGIN` | BLOCKED | Cannot verify rejection on the OrbitChat app because the request path is routed to JTF. |
| `PUBLIC_AUTH` | BLOCKED | Not attempted: `/api` is misrouted and no production test credentials were supplied. |
| `PUBLIC_REALTIME` | BLOCKED | Not attempted: no OrbitChat API/session route or access token; no token was created or logged. |
| `PUBLIC_UPLOAD` | BLOCKED | Not attempted: no OrbitChat prepare endpoint is reachable; no fixture was uploaded. |
| `PACKAGED_PUBLIC_CLIENT` | BLOCKED | Existing hidden smoke uses local interception and passes; no real-service packaged-client smoke was run because the public API is misrouted. |
| `STORAGE` | BLOCKED | Port 9443 has verified TLS but returns an empty Caddy 200 at `/`; no MinIO/S3 identity or presigned flow was verified. |
| `LIVEKIT_PUBLIC_URL` | BLOCKED | Real `/etc/orbitchat/production.env` is unavailable; checked-in example values are not evidence of deployed configuration. |
| `LIVEKIT_SIGNALING` | BLOCKED | 8443 certificate chain is untrusted, so no WSS handshake was attempted. |
| `LIVEKIT_MEDIA` | NOT RUN | No real LiveKit config/advertised address or external UDP/TURN vantage was available. |
| `REAL_GATEWAY_DISCOVERY` | BLOCKED | No production host access. Also, `orbitchat-network status` only reads saved state; it does not discover protocols. `prepare` is not a safe substitute because it may create mappings. |
| `REAL_ROUTER_TEMP_MAPPING` | NOT RUN | No mapping was created; the opt-in smoke command was not invoked. |
| `REAL_FIREWALL_TEMP_RULE` | NOT RUN | No production host/firewall was accessed or modified. |
| `DDNS_WAN_MATCH` | NOT RUN | Router WAN IPv4 is unavailable, so it cannot be compared with A=`83.10.148.204`. |
| `SYSTEMD_LIFECYCLE` | NOT RUN | No production Linux systemd host was available. |
| `EXTERNAL_VANTAGE` | NOT RUN | No independent external probe host was available; this workstation is not independent reachability evidence. |
| `DEPENDENCY_ALERTS` | PASS | 16 open alerts (11 high, 5 moderate) are in existing client/server manifests: Electron, js-yaml, Vitest/@vitest/mocker, httpx2, and httpcore2. None targets `infra/network`; PyYAML 6.0.3 and Hatchling 1.27.0 advisory lookups returned 0 known vulnerabilities. |
| `GITHUB_CI` | NOT RUN | The inspected required Windows/Linux/evidence jobs reported no runner and zero steps; no hosted code-test result is available. Recheck after this documentation-only push; no cause is inferred. |

### REAL_HOST_ACCESS_BLOCKED Handoff

An operator must provide an already-authorized shell/session on the actual Linux production host;
do not send credentials through chat. On that host, the minimum initial read-only checks are:

```sh
sudo systemctl status caddy orbitchat-network orbitchat-production --no-pager
sudo systemctl show -p ExecStart caddy
sudo caddy validate --config /etc/caddy/Caddyfile --adapter caddyfile
ip -j route show default
sudo firewall-cmd --state
```

Inspect and preserve the live Caddy routes locally; do not overwrite/reload until the operator
approves a change that adds only `/api/*` and verifies `/` still serves JTF. Populate
`/etc/orbitchat/production.env` from the secret manager without sharing its values. Before the
router smoke, a read-only PCP/NAT-PMP/UPnP discovery-only command is required: the current `status`
command is persisted-state-only, and `prepare` may map ports. The existing native command
`/usr/local/bin/orbitchat-upnpctl discover <gateway-ip> <internal-ip>` is UPnP-only; PCP/NAT-PMP
read-only capability discovery is not currently exposed. After discovery and explicit operator
approval, run the separately gated short-lease smoke and then perform public API/TLS/media checks.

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
      "platform": "Windows",
      "kind": "automated",
      "area": "backend",
      "command": "$env:DISABLE_TELEMETRY='1'; Push-Location server; uv run --locked pytest tests/unit/test_config.py tests/test_health.py -q; $testExitCode=$LASTEXITCODE; Pop-Location; exit $testExitCode",
      "environment": "Windows 11 PowerShell; Python 3.12; uv locked backend environment",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local terminal output",
      "reason": "21 passed; production host/origin, cookie attributes, exact Origin checks, and health configuration. Not a live deployment test."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "Push-Location infra/network; ..\\..\\server\\.venv\\Scripts\\python.exe -m pytest tests -q; $testExitCode=$LASTEXITCODE; Pop-Location; exit $testExitCode",
      "environment": "Windows 11 PowerShell; Python 3.12; network package root",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local terminal output",
      "reason": "74 passed, including manager lifecycle, auto fallback, fake gateway/firewall, inventory denylist, finite range, and render parity. No real router or firewall calls."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "Push-Location infra/network; ..\\..\\server\\.venv\\Scripts\\python.exe -m pytest tests/test_inventory.py tests/test_firewall.py tests/test_settings_render.py -q; $testExitCode=$LASTEXITCODE; Pop-Location; exit $testExitCode",
      "environment": "Windows 11 PowerShell; Python 3.12; network package root",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local terminal output",
      "reason": "45 passed for internal/external denylist, finite TURN range, firewalld ownership/expiry, and Compose/Caddy render parity."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "docker build --no-cache --file infra/network/native/Dockerfile.build --tag orbitchat-network-native-build:local infra/network/native",
      "environment": "Windows 11; Docker Desktop Linux engine; pinned Alpine 3.21 x86_64 build image",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local image orbitchat-network-native-build:local",
      "reason": "Clean Release build, CTest, and immutable PCP/MiniUPnP HEAD assertions passed. Final Linux native helper build status is PASS."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "docker run --rm --volume \"${PWD}:/workspace\" --workdir /workspace/infra/network/native alpine:3.21 sh -c 'apk add --no-cache build-base cmake linux-headers miniupnpc-dev && cmake -S . -B /tmp/orbitchat-network-build -G \"Unix Makefiles\" && cmake --build /tmp/orbitchat-network-build'",
      "environment": "Alpine 3.21 x86_64 ephemeral container via Docker Desktop",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "terminal output; superseded by the PASS builder record",
      "reason": "Superseded prerequisite failure: the ephemeral container lacked git for CMake FetchContent. Installing git and rerunning the native build passed; this is not the final helper-build status."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "docker run --rm --network none orbitchat-network-native-build:local ctest --test-dir /build --output-on-failure",
      "environment": "Alpine 3.21 x86_64; Docker Desktop; container network disabled",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local terminal output",
      "reason": "1 CTest executable passed; 16 fake native lifecycle/input scenarios; no router access."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "docker run --rm --network none orbitchat-network-native-build:local /bin/sh -ec 'check_error() { expected=\"$1\"; shift; if \"$@\" >/tmp/helper-stdout 2>/tmp/helper-stderr; then exit 10; else result=$?; fi; test \"$result\" -eq 2; grep -qx \"$expected\" /tmp/helper-stderr; }; check_error INVALID_EXTERNAL_PORT /build/orbitchat-upnpctl map 192.168.1.1 192.168.1.42 0 TCP 8443 120 smoke; check_error INVALID_EXTERNAL_PORT /build/orbitchat-upnpctl map 192.168.1.1 192.168.1.42 65536 TCP 8443 120 smoke; check_error INVALID_PROTOCOL /build/orbitchat-upnpctl map 192.168.1.1 192.168.1.42 62001 SCTP 62001 120 smoke; check_error FORBIDDEN_PORT /build/orbitchat-upnpctl map 192.168.1.1 192.168.1.42 62001 TCP 5432 120 smoke; check_error INVALID_INTERNAL_PORT /build/orbitchat-pcpctl map 192.168.1.1 auto tcp 0 120 aaaaaaaaaaaaaaaaaaaaaaaa 0.0.0.0 443; echo invalid inputs rejected before network discovery'",
      "environment": "Alpine 3.21 x86_64; container network disabled",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local terminal output",
      "reason": "Port 0, port 65536, unsupported protocol, forbidden internal 5432, and invalid PCP port all failed with expected codes before gateway discovery."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "$env:DISABLE_TELEMETRY='1'; uv run --project server --locked ruff check infra/network; uv run --project server --locked pyright infra/network/orbitchat_network",
      "environment": "Windows 11; repository-locked Ruff and Pyright",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local terminal output",
      "reason": "Ruff passed; Pyright reported 0 errors, 0 warnings, 0 informations."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "$env:ORBITCHAT_SERVER_ENV_FILE='deploy/server.env.example'; docker compose --env-file deploy/server.env.example --env-file deploy/network.env.example --file compose.production.example.yaml config --quiet; $composeExitCode=$LASTEXITCODE; Remove-Item Env:ORBITCHAT_SERVER_ENV_FILE; exit $composeExitCode",
      "environment": "Windows 11 PowerShell; Docker Compose; placeholders only; no services started",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local terminal output",
      "reason": "Production-like Compose interpolated successfully using the placeholder server template and generated network env."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "docker compose --env-file deploy/server.env.example --env-file deploy/network.env.example --file compose.production.example.yaml config --quiet",
      "environment": "Windows 11 PowerShell; Docker Compose; placeholders only",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "terminal output; superseded by the PASS Compose config record",
      "reason": "The generated env pointed ORBITCHAT_SERVER_ENV_FILE to /etc/orbitchat/production.env, absent on this workstation. Retried with a process-only override to the placeholder template; config passed."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "docker run --rm --network none --volume \"${PWD}/infra/caddy:/etc/caddy:ro\" caddy:2.10.2-alpine caddy validate --config /etc/caddy/orbitchat.caddy --adapter caddyfile",
      "environment": "Windows 11; Docker Desktop Linux container; Caddy 2.10.2; network disabled",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local terminal output",
      "reason": "Formatted Caddy fragment reports Valid configuration. No live host Caddyfile was loaded or reloaded."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "Push-Location client; $env:CI='1'; $env:ELECTRON_TEST_MODE='1'; $env:PLAYWRIGHT_HTML_OPEN='never'; $env:ORBITCHAT_E2E_PRODUCTION_RENDERER='1'; npm run build; npm run test:e2e:electron:production-endpoint",
      "environment": "Windows 11; Node 22; hidden Electron; local intercepted production endpoint fixture",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/artifacts/electron-e2e/ and local build output",
      "reason": "Production build succeeded and 1/1 packaged-renderer DDNS/cookie transport test passed. Existing LiveKit chunk-size warning remains."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "ORBITCHAT_NETWORK_REAL_ROUTER_SMOKE=true orbitchat-network router-smoke",
      "environment": "Windows 11; Docker Desktop Linux VM; no Linux production host LAN/default-route access",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none — not run",
      "reason": "The Linux helper cannot safely reach the host LAN/SSDP gateway from this workstation. No router API, mapping, or host firewall operation was attempted."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "Windows native C helper build",
      "environment": "Windows 11 desktop client; production host manager is Linux-only",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none — not applicable",
      "reason": "Native helpers and systemd units target Linux production servers; a Windows server/helper build is not part of this architecture."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "$stagedContent = foreach ($stagedPath in (git diff --cached --name-only)) { git show (':{0}' -f $stagedPath) }; $stagedContent | docker run --rm --pull never --network none --read-only -i zricethezav/gitleaks:v8.24.2 stdin --no-banner --redact",
      "environment": "Windows 11; Gitleaks 8.24.2; Docker network disabled; only current staged file blobs",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local terminal output",
      "reason": "No leaks found in staged file contents. The initial diff scan matched a deleted token-shaped placeholder; the current example field is blank."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "mcp_github_mcp_se_run_secret_scanning on deploy/server.env.example",
      "environment": "GitHub secret-scanning MCP; repository socir9/OrbitChat",
      "result": "SKIPPED",
      "source": "self-reported",
      "artifact": "MCP response: repository does not have GitHub Advanced Security enabled",
      "reason": "The GitHub scanner is unavailable because GHAS is not enabled; local Gitleaks over staged file contents passed."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "curl.exe -sS --max-time 15 -o NUL -w \"LIVEKIT_TLS code=%{http_code} remote=%{remote_ip} tls_verify=%{ssl_verify_result}\\n\" https://ghostdrive.zapto.org:8443/",
      "environment": "Windows 11 PowerShell; curl Schannel; certificate validation enabled",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "local terminal output",
      "reason": "Schannel reported SEC_E_UNTRUSTED_ROOT; no insecure TLS override was used and no WSS handshake was attempted."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "curl.exe -sS --max-time 15 -o NUL -w \"STORAGE_TLS code=%{http_code} remote=%{remote_ip} tls_verify=%{ssl_verify_result}\\n\" https://ghostdrive.zapto.org:9443/",
      "environment": "Windows 11 PowerShell; curl Schannel; certificate validation enabled",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local terminal output",
      "reason": "TLS verification passed and HTTP 200 returned; a separate header/body probe showed an empty Caddy response, not verified MinIO/S3."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "curl.exe -sS --max-time 15 --max-filesize 4096 -i https://ghostdrive.zapto.org:9443/",
      "environment": "Windows 11 PowerShell; no credentials",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "local terminal output",
      "reason": "Caddy returned HTTP 200 with an empty body; storage service identity and S3 behavior are not established."
    },
    {
      "platform": "Other",
      "kind": "automated",
      "area": "integration",
      "command": "GitHub REST GET /repos/socir9/OrbitChat/commits/{PR head SHA}/check-runs and /repos/socir9/OrbitChat/actions/jobs/{id}",
      "environment": "GitHub Actions metadata for the inspected PR #96 head; queried 2026-09-30",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "GitHub check/job metadata; required jobs had no runner and 0 steps",
      "reason": "Hosted Windows/Linux/evidence/deployment jobs did not execute test steps; there is no hosted code-test result. Recheck after later pushes; cause is not guessed."
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "infrastructure",
      "command": "Use an independent external network vantage to probe 443, API, WSS, LiveKit signaling, UDP and TURN after deployment",
      "environment": "Windows 11 workstation only; no independent external probe host available",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none — not run",
      "reason": "LAN/hairpin probes are not a substitute, and no external vantage point was available."
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "infrastructure",
      "command": "Obtain an already-authorized Linux production shell/session; do not discover credentials or SSH configuration",
      "environment": "Windows 11 workstation; no Linux production host session was provided",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none — not run",
      "reason": "REAL_HOST_ACCESS_BLOCKED; no host, credentials, or alternate endpoint were guessed."
    },
    {
      "platform": "Other",
      "kind": "automated",
      "area": "infrastructure",
      "command": "mcp_github_mcp_se_list_dependabot_alerts(owner=socir9, repo=OrbitChat, state=open, perPage=100); mcp_github_mcp_se_check_dependency_vulnerabilities(PyYAML 6.0.3, Hatchling 1.27.0)",
      "environment": "GitHub MCP; 2026-09-30",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "MCP alert list and advisory lookup responses",
      "reason": "16 open alerts are in existing client/server manifests; none targets infra/network. Both newly locked Python packages returned 0 known vulnerabilities."
    },
    {
      "platform": "Other",
      "kind": "automated",
      "area": "integration",
      "command": "GitHub REST GET /repos/socir9/OrbitChat/commits/a6b1dd684d704c74e18d2840121e123715588503/check-runs and /repos/socir9/OrbitChat/actions/jobs/{id}",
      "environment": "GitHub Actions metadata for PR #96 head a6b1dd6; 2026-09-30",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "GitHub check/job metadata; required jobs had no runner and 0 steps",
      "reason": "Hosted Windows/Linux/evidence/deployment jobs did not execute test steps; no code-test result is available and no cause is inferred."
    }
  ],
  "limitations": [
    "Production client config and local production-renderer smoke PASS, but public API/CORS/auth/realtime/upload are BLOCKED because DDNS returns a Caddy MCP gateway response instead of OrbitChat.",
    "Backend production-origin/cookie protections pass focused local tests but are not deployed to the public host; production session acceptance remains blocked until the real OrbitChat route is verified.",
    "Public LiveKit WSS/UDP/TCP/TURN and MinIO S3 endpoints/ports are not configured or verified; TCP 7881 was reachable but not identified.",
    "Production release feed: NOT CONFIGURED / NOT RUN. The client points at the official DDNS URL, but that public route is not serving OrbitChat.",
    "Production trusted private signing operation: NOT RUN. No private signing key was created or used for this client endpoint task.",
    "Production Authenticode: NOT RUN. No signed installer was produced; only the unpacked production directory was inspected.",
    "Linux privileged package installation: NOT RUN. No dpkg/pacman install or removal was attempted.",
    "The host network manager and firewalld adapter are implemented and fake-tested, but real router discovery/create/delete, WAN/CGNAT classification, DDNS comparison, and host firewall changes remain NOT RUN. The proposed port inventory still needs deployment-owner review and external reachability probes.",
    "The initial Alpine build attempt without git is a superseded prerequisite failure; the final clean Linux native helper build and CTest are PASS. GitHub Advanced Security scanning is unavailable; local Gitleaks passed. GitHub Actions CI was not run; all local evidence is self-reported.",
    "The build output is unpacked and inspected; no installer/package GUI was launched. Production endpoint remains not merge-ready until public-service probes pass."
  ]
}
```

## Merge Status

**BLOCKED / DO NOT MERGE.** Merge only after the hostname serves OrbitChat, exact CORS and refresh
CSRF are validated, public LiveKit/storage endpoints and port inventory are finalized, and the
required deployment owner work is complete.
