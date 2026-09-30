# DDNS Production Endpoint — `ghostdrive.zapto.org`

## Status

**PR #96 remains DRAFT / BLOCKED / DO NOT MERGE. Nothing was deployed.** The production client now
uses the fixed endpoint plan, but the public `/api/*` route still reaches the unrelated JTF Caddy
gateway. UFW, Docker forwarding, router mappings, the real Matrix Caddyfile, and the new public
LiveKit path have not been configured or probed by this task.

## Client and CSP

The production API is `https://ghostdrive.zapto.org/api/v1/`; realtime derives as
`wss://ghostdrive.zapto.org/api/v1/realtime`. The selected LiveKit URL is
`wss://ghostdrive.zapto.org:9447`; public storage is `https://ghostdrive.zapto.org:9443`. The
packaged Electron CSP includes these two additional exact origins; staging API overrides do not
inherit them. `contextIsolation`, `webSecurity`, sandboxing, and `nodeIntegration: false` remain
unchanged.

## Static Port Plan

| Service                  | Selected port | Host path                                             | Host listener snapshot  | Firewall/router status                                                 |
| ------------------------ | ------------- | ----------------------------------------------------- | ----------------------- | ---------------------------------------------------------------------- |
| API and realtime         | TCP 443       | Existing `matrix-caddy-1` to `orbitchat-api:8000`     | Existing Caddy listener | Existing infrastructure; inspect current rules, do not claim ownership |
| S3 storage               | TCP 9443      | Existing Caddy SNI to `orbitchat-minio:9000`          | Existing Caddy listener | Existing infrastructure; preserve `ghostdrive.dynamic-dns.net:9443`    |
| LiveKit signaling        | TCP 9447      | New Matrix Caddy listener to `orbitchat-livekit:7880` | `HOST_FREE_CONFIRMED`   | Manual UFW and router forwarding required                              |
| LiveKit RTC TCP fallback | TCP 7883      | Direct Docker publication                             | `HOST_FREE_CONFIRMED`   | Manual UFW and router forwarding required                              |
| LiveKit UDP mux          | UDP 7882      | Direct Docker publication                             | `HOST_FREE_CONFIRMED`   | Manual UFW and router forwarding required                              |
| TURN                     | Disabled      | None                                                  | `TURN_TLS_BLOCKED`      | Do not use or share existing coturn                                    |

The production Compose example publishes only `7883:7883/tcp` and `7882:7882/udp` from LiveKit.
Port 7880 stays private behind Caddy. API 8000, MinIO 9000/9001, PostgreSQL 5432, Redis 6379, and
ClamAV 3310 are not published.

## Operator-Supplied Host Facts

These facts came from the operator's read-only production-host inspection on 2026-09-30; they were
not independently rediscovered by this Windows workstation:

| Record                            | Value                                                                      |
| --------------------------------- | -------------------------------------------------------------------------- |
| `REAL_GATEWAY`                    | `192.168.1.1`                                                              |
| `REAL_INTERFACE`                  | `enp5s0`                                                                   |
| `REAL_FIREWALL`                   | UFW active                                                                 |
| `FIREWALLD`                       | Not installed                                                              |
| `UFW_DEFAULT_INCOMING`            | Deny                                                                       |
| `UFW_DEFAULT_OUTGOING`            | Allow                                                                      |
| `UFW_DEFAULT_ROUTED`              | Deny                                                                       |
| `PORT_9447_TCP`                   | `HOST_FREE_CONFIRMED` by `ss` snapshot                                     |
| `PORT_7883_TCP`                   | `HOST_FREE_CONFIRMED` by `ss` snapshot                                     |
| `PORT_7882_UDP`                   | `HOST_FREE_CONFIRMED` by `ss` snapshot                                     |
| `PORT_9445_TCP`                   | `FOREIGN_RESERVED` for Technolutions WordPress; not an OrbitChat candidate |
| `COTURN_3478`                     | Foreign TCP and UDP reservation                                            |
| `COTURN_RELAY_49160_49259`        | Foreign UDP reservation                                                    |
| `MATRIX_LIVEKIT_7881_50000_50100` | Foreign TCP 7881 and UDP 50000-50100 reservations                          |
| `N8N_8443`                        | Foreign TCP reservation                                                    |

The host listener commands supplied by the operator were:

```sh
sudo ss -lntp | grep -E ':(9447|7883)\b' || echo "TCP ports free"
sudo ss -lnup | grep -E ':(7882)\b' || echo "UDP port free"
```

`HOST_FREE_CONFIRMED` is not proof of UFW policy, Docker forwarding, a router mapping, or public
reachability. The server's LAN address was not supplied; `192.168.1.1` is the gateway, not the
OrbitChat server.

## Caddy and Docker

The existing container is `matrix-caddy-1`, attached to `matrix_default` and
`technolutions-proxy`. It publishes TCP 80, 443, 8448, and 9443-9446. Active Caddy listeners reported
by the operator are 443, 8448, 9443, 9444, and 9446; 9445 remains reserved for Technolutions even
though it is not an active Caddy site listener. The selected persistent addition is
`9447:9447/tcp`; no existing publication is to be changed.

OrbitChat API, LiveKit, and MinIO join the external `orbitchat-proxy` network with aliases
`orbitchat-api`, `orbitchat-livekit`, and `orbitchat-minio`. The Caddy fragment routes API `/api/*`
with `handle` (prefix preserved), storage SNI on 9443, and a dedicated LiveKit TLS site on 9447.
The fixture validates same-port SNI coexistence for `ghostdrive.dynamic-dns.net:9443` and
`ghostdrive.zapto.org:9443` and retains the JTF `/clarity/*`, `/ga/*`, `/gsc/*`, and fallback routes.
This validates only the synthetic fixture, not the live Matrix Caddyfile.

Docker documents that published-port DNAT may divert traffic before UFW's normal INPUT/OUTPUT
chains. Therefore UFW `allow` rules and `ufw status` alone do not prove the Docker exposure boundary.
The repository installs no UFW or DOCKER-USER rules and changes no Docker daemon settings. The
operator must inspect the actual Docker firewall path and test IPv4/IPv6 externally.

## Manual Operator Actions

`AUTOMATIC_ROUTER_MAPPING=REMOVED_FROM_SCOPE` and `AUTOMATIC_FIREWALL=REMOVED_FROM_SCOPE`.
`MANUAL_UFW_CONFIGURATION=REQUIRED` and `MANUAL_ROUTER_FORWARDING=REQUIRED`. No command below has
been executed on production.

After review, the operator must manually permit the new host ports:

```sh
sudo ufw allow 9447/tcp comment 'OrbitChat LiveKit signaling'
sudo ufw allow 7883/tcp comment 'OrbitChat LiveKit RTC TCP fallback'
sudo ufw allow 7882/udp comment 'OrbitChat LiveKit UDP mux'
sudo ufw status verbose
```

UFW's IPv4/IPv6 behavior follows `/etc/default/ufw` (`IPV6=yes`). The operator must verify that
setting and the effective Docker forwarding path; this repository does not change UFW defaults or
foreign rules.

Manually forward these ports to the production server's actual LAN address:

| Port     | Router target                    |
| -------- | -------------------------------- |
| TCP 9447 | `<ORBITCHAT_SERVER_LAN_IP>:9447` |
| TCP 7883 | `<ORBITCHAT_SERVER_LAN_IP>:7883` |
| UDP 7882 | `<ORBITCHAT_SERVER_LAN_IP>:7882` |

Inspect existing 443/TCP and 9443/TCP forwards; do not create duplicates if Matrix Caddy already
has working forwards. Separately, merge the 9447 publication and persistent `orbitchat-proxy`
network patch into Matrix Compose, merge the Caddy fragment while preserving every existing route,
validate the complete real config, and reload Caddy only after operator approval.

After configuration, use an independent external vantage to verify TLS/SNI on 443, 9443, and 9447;
API readiness, credentialed CORS, authenticated realtime, S3 presigned upload/download, and RTC
7883/TCP plus 7882/UDP. TURN remains disabled / `TURN_TLS_BLOCKED`. Do not merge until these
production acceptance checks pass.

## Secret Scanning Status

At remote PR head `7eb4fc2`, GitGuardian reported six findings. Sanitized check metadata associates
each with the same path, category, and commit, but no line/value context is available. GitHub Secret
Scanning is disabled and the GitGuardian dashboard requires an authenticated session. The operator
independently inspected commit `a6b1dd684d704c74e18d2840121e123715588503` and reports that credential
fields in `compose.production.example.yaml` use environment-variable references rather than
intentionally hard-coded production secrets. This does not identify each finding or resolve it.
No finding has been dismissed or resolved; all six remain **UNKNOWN**. No secret values are
reproduced.

| Finding | Path                              | Type/category    | Commit                                     | Classification |
| ------- | --------------------------------- | ---------------- | ------------------------------------------ | -------------- |
| 1       | `compose.production.example.yaml` | Generic Password | `a6b1dd684d704c74e18d2840121e123715588503` | UNKNOWN        |
| 2       | `compose.production.example.yaml` | Generic Password | `a6b1dd684d704c74e18d2840121e123715588503` | UNKNOWN        |
| 3       | `compose.production.example.yaml` | Generic Password | `a6b1dd684d704c74e18d2840121e123715588503` | UNKNOWN        |
| 4       | `compose.production.example.yaml` | Generic Password | `a6b1dd684d704c74e18d2840121e123715588503` | UNKNOWN        |
| 5       | `compose.production.example.yaml` | Generic Password | `a6b1dd684d704c74e18d2840121e123715588503` | UNKNOWN        |
| 6       | `compose.production.example.yaml` | Generic Password | `a6b1dd684d704c74e18d2840121e123715588503` | UNKNOWN        |

## Hosted CI at Code Head

At code head `b8ced1f`, the required Windows/Linux, machine-evidence, Compose, integration, and
evidence-format Actions checks concluded `failure`, but their job objects had no runner and zero
steps. No hosted code tests ran. The GitGuardian check also concluded `failure`; it is reported
separately and is not a test result. Recheck the exact PR head before merge:

- [Windows/Linux workflow](https://github.com/socir9/OrbitChat/actions/runs/36768621663)
- [Compose/integration workflow](https://github.com/socir9/OrbitChat/actions/runs/36768621690)
- [Backend workflow](https://github.com/socir9/OrbitChat/actions/runs/36768621662)
- [Evidence-format workflow](https://github.com/socir9/OrbitChat/actions/runs/36768621650)

At the later test-only head `9d0d54a`, both machine-evidence jobs were queued when inspected;
`compose-validation` and `evidence-format` were completed as failure. Other completed Actions jobs
also had no runner and zero steps, so no hosted tests ran. GitGuardian concluded failure. These are
workflow/check statuses, not code-test results:

- [Actions jobs at 9d0d54a](https://github.com/socir9/OrbitChat/actions/runs/36769001475)
- [Compose/integration at 9d0d54a](https://github.com/socir9/OrbitChat/actions/runs/36769001350)
- [Backend at 9d0d54a](https://github.com/socir9/OrbitChat/actions/runs/36769001256)
- [Evidence-format at 9d0d54a](https://github.com/socir9/OrbitChat/actions/runs/36769001275)

At current remote head `7eb4fc2`, Windows/Linux required, machine-evidence, Compose, and
evidence-format checks concluded `failure`; all inspected Actions jobs had no runner and zero steps.
GitGuardian also concluded `failure`. No hosted code tests ran:

- [Windows/Linux jobs at 7eb4fc2](https://github.com/socir9/OrbitChat/actions/runs/36769182342)
- [Compose/integration at 7eb4fc2](https://github.com/socir9/OrbitChat/actions/runs/36769182288)
- [Evidence-format at 7eb4fc2](https://github.com/socir9/OrbitChat/actions/runs/36769182319)

## Removed Scope

The previous router/firewall lifecycle is removed from this PR: no PCP, NAT-PMP, UPnP, lease
renewal, gateway discovery, firewalld/UFW adapter, systemd network unit, native helper, `prepare`,
`serve`, `release`, or `router-smoke`. `infra/network` now contains only typed static port
validation and Caddy/LiveKit rendering. Its runtime dependency is PyYAML; Hatchling remains the
package build backend. PCP/NAT-PMP/MiniUPnP native build dependencies were removed. Native helper
tests are no longer applicable because the helpers no longer exist.

## Test Evidence

All PR text is self-reported; it is not proof of hosted execution. The evidence validator requires
both Windows and Linux to be represented. No production service, router, firewall, or real Caddy
configuration was changed.

```json
{
  "version": 1,
  "tests": [
    {
      "platform": "Other",
      "kind": "manual",
      "area": "infrastructure",
      "command": "Operator supplied: sudo ss -lntp | grep -E ':(9447|7883)\\b' || echo \"TCP ports free\"; sudo ss -lnup | grep -E ':(7882)\\b' || echo \"UDP port free\"; read-only gateway/UFW inspection",
      "environment": "Operator-provided Linux production host snapshot, 2026-09-30; not run by this workstation",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "Host values transcribed in Operator-Supplied Host Facts and infra/network/tests/fixtures/matrix-port-conflicts.yaml"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "..\\..\\server\\.venv\\Scripts\\python.exe -m pytest tests -q (cwd infra/network)",
      "environment": "Windows 11 PowerShell; Python 3.12.13; isolated static network tests",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local terminal output",
      "reason": "42 passed, including exact selected ports, foreign reservations, operator host fixture, static Compose publications, Caddy routes/SNI fixture, and rejection of removed lifecycle commands."
    },
    {
      "platform": "Linux",
      "kind": "automated",
      "area": "infrastructure",
      "command": "python -m pytest tests -q (cwd infra/network)",
      "environment": "No Linux workstation or hosted runner executed this branch's tests",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none — not run",
      "reason": "This task ran locally on Windows; final Linux Actions jobs did not assign a runner or execute steps."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "uv run --project infra/network --locked orbitchat-network validate",
      "environment": "Windows 11 PowerShell; Python 3.12.13; DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local terminal output",
      "reason": "Static production port plan is valid. The CLI only exposes validate/render commands."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "uv run --project server --locked ruff check infra/network",
      "environment": "Windows 11 PowerShell; repository Ruff via server environment; DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local terminal output"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "uv run --project server --locked pyright infra/network/orbitchat_network",
      "environment": "Windows 11 PowerShell; strict Pyright; DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local terminal output",
      "reason": "0 errors, 0 warnings, 0 informations."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "backend",
      "command": "uv run --locked pytest -q -W error -p no:cacheprovider tests/contract tests/unit/test_config.py tests/test_health.py (cwd server)",
      "environment": "Windows 11 PowerShell; Python 3.12.13; DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local terminal output",
      "reason": "27 backend contract, configuration and health tests passed."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "backend",
      "command": "uv run --project server --locked ruff check server/tests/unit/test_config.py server/tests/test_health.py server/tests/integration/test_foundation.py",
      "environment": "Windows 11 PowerShell; Python 3.12.13; DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local terminal output"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "backend",
      "command": "uv run --locked pyright (cwd server)",
      "environment": "Windows 11 PowerShell; strict Pyright; DISABLE_TELEMETRY=1",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local terminal output",
      "reason": "0 errors, 0 warnings, 0 informations."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "backend",
      "command": "docker compose --project-name orbitchat-pr96-backend-final-7225b2f6 --file compose.test.yaml --profile test build --no-cache backend-test; docker compose --project-name orbitchat-pr96-backend-final-7225b2f6 --file compose.test.yaml --profile test up --no-build --detach backend-test; docker wait orbitchat-pr96-backend-final-7225b2f6-backend-test-1",
      "environment": "Windows 11; isolated Compose internal network; digest-pinned PostgreSQL, Redis, MinIO and LiveKit test services; no host ports published",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "backend-test container logs; isolated project and volumes removed after run",
      "reason": "257 passed in 124.56 seconds. Production HSTS test now uses base_url=https://ghostdrive.zapto.org; production allowed_hosts was not weakened."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "npm run test:release (cwd client)",
      "environment": "Windows 11; Node 22.16.0; Vitest 4.1.11",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "client/artifacts/coverage/ and local terminal output",
      "reason": "Contracts, Prettier, ESLint and TypeScript passed; 56 files / 535 tests passed. Coverage: statements 91.01%, branches 85.50%, functions 90.93%, lines 94.16%."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "npm run test:security (cwd client)",
      "environment": "Windows 11; Node 22.16.0; Vitest 4.1.11",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local terminal output",
      "reason": "6 files / 43 tests passed, including the production CSP and staging-origin isolation."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "client",
      "command": "node_modules/.bin/vite.cmd build --outDir $outDir (cwd client; $outDir is a unique %TEMP% directory)",
      "environment": "Windows 11 PowerShell; Vite 8.1.4; production mode; output outside client/dist",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "E:/Temp/orbitchat-ddns-csp-a0835074716c4d07918a206b077aafb4/index.html",
      "reason": "Emitted CSP contains https://ghostdrive.zapto.org:9443 and wss://ghostdrive.zapto.org:9447, with no loopback, 8443, or 9445 origins. Existing LiveKit chunk-size warning remains."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "$env:ORBITCHAT_SERVER_ENV_FILE='deploy/server.env.example'; docker compose --env-file deploy/server.env.example --env-file deploy/network.env.example --file compose.production.example.yaml config --quiet",
      "environment": "Windows 11 PowerShell; Docker Compose; no services started",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local terminal output"
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "$stale = 'ghostdrive.zapto.org:' + '8443'; git grep -n -F $stale -- .",
      "environment": "Windows 11 PowerShell; tracked working tree",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local terminal output",
      "reason": "No tracked OrbitChat production references remain; foreign n8n TCP/8443 documentation and reservations are unchanged."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "docker run --rm --network none --volume \"${PWD}/infra:/repo/infra:ro\" caddy:2.10.2-alpine caddy validate --config /repo/infra/network/tests/fixtures/matrix-caddyfile.caddy --adapter caddyfile",
      "environment": "Windows 11; Caddy 2.10.2 Alpine container; network disabled; read-only fixture mount",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local terminal output",
      "reason": "Synthetic fixture validates SNI coexistence on TCP 9443 and the new 9447 signaling listener; live Matrix config was not loaded."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "docker run --rm --network none --volume \"${PWD}/deploy/livekit.production.example.yaml:/etc/livekit.yaml:ro\" livekit/livekit-server@sha256:483b8b7b5b0654f91f1e8bdc7b46fcd37fd9911612ecf627f97e3185a89825bd --config /etc/livekit.yaml ports",
      "environment": "Windows 11 Docker Desktop; pinned LiveKit v1.13.3; network disabled",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "local terminal output",
      "reason": "The config requests rtc.use_external_ip and the ports command could not resolve STUN with network disabled. This was an environment limitation; the bridge-network config check passed."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "docker run --rm --network bridge --volume \"${PWD}/deploy/livekit.production.example.yaml:/etc/livekit.yaml:ro\" livekit/livekit-server@sha256:483b8b7b5b0654f91f1e8bdc7b46fcd37fd9911612ecf627f97e3185a89825bd --config /etc/livekit.yaml ports",
      "environment": "Windows 11 Docker Desktop; pinned LiveKit v1.13.3; bridge network; no published host ports; ports subcommand only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local terminal output",
      "reason": "Image parsed config and reported HTTP 7880, ICE/TCP 7883 and ICE/UDP 7882; no TURN ports. The SFU was not started."
    },
    {
      "platform": "Other",
      "kind": "automated",
      "area": "infrastructure",
      "command": "GitHub Advisory Database check for PyYAML 6.0.3 and Hatchling 1.27.0 (pip)",
      "environment": "GitHub MCP; 2026-09-30",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "GitHub Advisory Database response",
      "reason": "0 known vulnerabilities in the two retained packages; no native router/firewall dependencies remain."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "$stagedContent = foreach ($stagedPath in (git diff --cached --name-only --diff-filter=ACMRT)) { git show (':{0}' -f $stagedPath) }; $stagedContent | docker run --rm --pull never --network none --read-only -i zricethezav/gitleaks:v8.24.2 stdin --no-banner --redact",
      "environment": "Windows 11 PowerShell; Gitleaks 8.24.2; network disabled; staged blobs only",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local terminal output",
      "reason": "Scanned approximately 171 KB of staged content; no leaks found."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "$diff = git diff --no-ext-diff --binary HEAD; $diff | docker run --rm --pull never --network none --read-only -i zricethezav/gitleaks:v8.24.2 stdin --redact=100 --report-format=json --report-path=/dev/stdout --no-banner --log-level=fatal",
      "environment": "Windows 11 PowerShell; Gitleaks v8.24.2; current tracked diff; 100% redaction",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local terminal output",
      "reason": "0 current-content findings; scanner exit 0. No values were emitted."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "docker run --rm --pull never --network none --read-only --volume \"${PWD}:/repo:ro\" --workdir /repo zricethezav/gitleaks:v8.24.2 git --log-opts='integration..HEAD' --redact=100 --report-format=json --report-path=/dev/stdout --no-banner --log-level=fatal",
      "environment": "Windows 11; Gitleaks v8.24.2; committed range integration..HEAD; 100% redaction",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local terminal output",
      "reason": "0 historical findings; scanner exit 0. This does not classify the separate GitGuardian alerts."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "node --input-type=module -e \"import { readFile } from 'node:fs/promises'; import { validateReport } from './.github/scripts/test-evidence.mjs'; const report = await readFile('client/docs/verification/ddns-production-endpoint.md', 'utf8'); const errors = validateReport(report); if (errors.length) { console.error(errors.join('\\\\n')); process.exit(1); } console.log('Test Evidence structure valid');\"",
      "environment": "Windows 11 PowerShell; Node 22.16.0; repository Test Evidence validator",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local terminal output",
      "reason": "The version-1 evidence block passed validateReport with no structural errors."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "node --test .github/scripts/test-evidence.test.mjs",
      "environment": "Windows 11; Node 22.16.0",
      "result": "PASS",
      "source": "self-reported",
      "artifact": "local terminal output",
      "reason": "13/13 report-validator regression tests passed."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "Build/CTest for PCP, NAT-PMP and MiniUPnP native helpers",
      "environment": "Windows 11; native helper code was removed from this static-network PR",
      "result": "SKIPPED",
      "source": "self-reported",
      "artifact": "none — helpers removed",
      "reason": "The operator selected static manual networking; native router helpers and their tests no longer exist."
    },
    {
      "platform": "Windows",
      "kind": "manual",
      "area": "infrastructure",
      "command": "Configure UFW, Docker forwarding policy, router forwards, Matrix Caddy Compose/network, and production Caddy routes; then perform external probes",
      "environment": "Production Linux host/router; operator approval required",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "none — no production operation performed",
      "reason": "This task is repository adaptation only. No UFW rule, router mapping, proxy network, production service, or Caddy reload was made."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "integration",
      "command": "GitHub REST check-runs and Actions job metadata for the final PR #96 head",
      "environment": "GitHub Actions metadata for PR #96 code head b8ced1f; queried 2026-09-30",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "Required check conclusions were failure; Actions job objects had no runner and 0 steps; GitGuardian concluded failure",
      "reason": "Required Windows/Linux, machine-evidence, Compose, integration, and evidence-format checks concluded failure, but their Actions jobs had no runner and zero steps, so no hosted code tests ran. GitGuardian also concluded failure. Recheck the exact PR head before merge."
    },
    {
      "platform": "Other",
      "kind": "automated",
      "area": "integration",
      "command": "GitHub REST GET /repos/socir9/OrbitChat/commits/9d0d54a/check-runs and /repos/socir9/OrbitChat/actions/jobs/{id}",
      "environment": "PR #96 head 9d0d54a; queried 2026-09-30",
      "result": "NOT RUN",
      "source": "self-reported",
      "artifact": "Machine-evidence jobs queued; Compose/evidence checks failure; completed Actions job objects had no runner and 0 steps; GitGuardian failure",
      "reason": "No hosted test steps ran on this head. Recheck all required jobs after the next push and before merge."
    },
    {
      "platform": "Windows",
      "kind": "automated",
      "area": "infrastructure",
      "command": "GitHub REST GET /repos/socir9/OrbitChat/commits/7eb4fc2bb163e3f6ec17e1b8eb70e7993028837d/check-runs and GET /repos/socir9/OrbitChat/check-runs/{id}; GitGuardian dashboard requires authenticated login",
      "environment": "Windows 11 PowerShell/integrated browser; PR #96 remote head 7eb4fc2; 2026-09-30",
      "result": "FAIL",
      "source": "self-reported",
      "artifact": "GitGuardian check 110070889856; six finding rows correlate to compose.production.example.yaml / Generic Password / commit a6b1dd684d704c74e18d2840121e123715588503; no line/value metadata available",
      "reason": "All six classifications remain UNKNOWN because per-finding line/value metadata requires authenticated dashboard access. The operator independently reports credential fields in the identified Compose commit are environment-variable references, not intentionally hard-coded production secrets. No values were printed and no alerts were dismissed or resolved."
    }
  ],
  "limitations": [
    "No Linux workstation run; current remote head 7eb4fc2 Linux Actions jobs concluded failure without a runner or executed steps, so there is no hosted Linux test evidence.",
    "The complete backend Compose suite now passes 257/257; focused contract/config/health subset passes 27/27.",
    "UFW/Docker forwarding, router mappings, Caddy host configuration, and public LiveKit/storage/API acceptance remain unverified and require manual operator actions.",
    "The public API path was previously observed returning the unrelated JTF gateway response; public auth, realtime, uploads, storage identity and LiveKit connectivity remain blocked/not run.",
    "Six GitGuardian Generic Password findings remain UNKNOWN/open at remote head 7eb4fc2. The operator reports the identified Compose fields use environment references, but per-finding classifications still require authenticated GitGuardian review; no alert has been dismissed or resolved.",
    "TURN remains disabled / TURN_TLS_BLOCKED."
  ]
}
```

## Merge Status

**BLOCKED / DO NOT MERGE.** Merge only after the operator configures the fixed host/router ports,
reviews Docker/UFW packet handling, applies the persistent Matrix Caddy network/9447 patch, and
public health/auth/realtime/storage/LiveKit probes pass. Do not deploy or merge from this task.
