# OrbitChat Host Network Manager

This is a host-side helper. It is not part of FastAPI and must not run in an API container.
Automapping, router access, and firewall management are disabled by default. Production requires
explicit `ORBITCHAT_NETWORK_AUTOMAP_ENABLED=true`; required-mode is a separate opt-in.

## Build

The CMake project uses `git` to fetch immutable upstream commits and builds the two Linux protocol
helpers. Install `build-essential`, `cmake`, `git`, and `linux-libc-dev` on a Debian-family host;
the native builder fixture pins its Alpine image and package versions, including `miniupnpc-dev`.
`git` is required at configure time by CMake `FetchContent`, not just at runtime.

For a clean, reproducible build and fake-gateway test run from the repository root:

```sh
docker build --no-cache --file infra/network/native/Dockerfile.build \
	--tag orbitchat-network-native-build:local infra/network/native
docker run --rm --network none orbitchat-network-native-build:local
```

The fixture checks out PCP/NAT-PMP commit `866d283da99f5e98eecff702a8df63e2ae57ffca` and
MiniUPnP commit `bf4215a7574f88aa55859db9db00e3ae58cf42d6` and verifies both resolved `HEAD`s.
Neither dependency is fetched by a moving branch, tag alias, or `latest` reference.

For a Debian-family native build:

```sh
sudo apt-get install --no-install-recommends build-essential cmake git linux-libc-dev
cmake -S infra/network/native -B build/orbitchat-network -DCMAKE_BUILD_TYPE=Release
cmake --build build/orbitchat-network --parallel
cmake --install build/orbitchat-network --prefix /usr/local
uv sync --project infra/network --locked --no-dev --no-editable
```

Native helpers are `orbitchat-pcpctl` and `orbitchat-upnpctl`. The former uses the pinned
`libpcpnatpmp` library (PCP v2 first, NAT-PMP compatibility negotiation) and stores a random PCP
nonce per OrbitChat mapping so a restart can renew/delete only that PCP mapping. The latter uses
MiniUPnP 2.3.3, requires an IGD v2 WANIPConnection service, pins SSDP description and control URLs
to the host's default gateway, uses finite `AddAnyPortMapping` leases, and verifies the owner
description before renewing or deleting. IGD v1 is refused because it cannot atomically choose a
free port and may overwrite a foreign mapping.

`libpcpnatpmp` is BSD-2-Clause, tag v1.0.0 / commit
`866d283da99f5e98eecff702a8df63e2ae57ffca`; no published GitHub advisory was found.
MiniUPnP is BSD-3-Clause, tag miniupnpc 2.3.3 / commit
`bf4215a7574f88aa55859db9db00e3ae58cf42d6`; its Python 2.3.3 package had no known advisory in the
GitHub advisory check. The separately evaluated `async-upnp-client` was not selected: versions
through 0.47.0 are affected by GHSA-94v4-2fvf-ff8p / CVE-2026-75515; version 0.48.2 is patched,
but the native MiniUPnP API provides IGD v2 AddAnyPortMapping and exact mapping lookup directly.

## Operations

With `infra/network` installed in the manager's Python environment:

```sh
orbitchat-network status
orbitchat-network discover
orbitchat-network prepare
orbitchat-network serve
orbitchat-network release
ORBITCHAT_NETWORK_REAL_ROUTER_SMOKE=true orbitchat-network router-smoke
```

The real-router smoke is separately gated by `ORBITCHAT_NETWORK_REAL_ROUTER_SMOKE=true`; it creates
and deletes one TCP mapping in the temporary high-port range 61000-65535, does not add a firewall
rule, and reports public reachability as `NOT_RUN`.

The CLI `status` and `discover` commands perform read-only PCP ANNOUNCE, NAT-PMP external-address,
and IGD2 external-address probes, report protocol status/WAN address/CGNAT/DDNS comparison, and do
not create mappings or firewall rules. `status` also includes persisted manager state. The underlying
`NetworkManager.status()` method reads saved state only. `prepare` requires explicit host-verified
listener assignments and can create leases, so it is not a discovery command. Missing assignments
fail closed. On the reported host, the read-only inventory reserves Caddy TCP
80/443/8448/9443-9446, n8n TCP 8443, Matrix LiveKit TCP 7881, and Matrix UDP 50000-50100. No
production assignment is selected in this repository.

The only direct OrbitChat RTC mappings are generated from `ORBITCHAT_LIVEKIT_RTC_TCP_PORT` and
`ORBITCHAT_LIVEKIT_UDP_MUX_PORT`; LiveKit uses `rtc.tcp_port` plus one `rtc.udp_port` mux. The
signaling TLS listener must use a selected existing Matrix Caddy TLS slot from 9444-9446 after the
complete active Caddy config is inspected. TCP 8443, TCP 7881, and UDP 50000-50100 are conflicts,
never fallback candidates. API 8000 and S3 9000 are Docker-internal aliases, not public bindings.

TURN is disabled and reports **TURN_TLS_BLOCKED**. LiveKit's self-hosted guidance requires a
separate TURN domain and trusted certificate for TURN/TLS; without an L4 load balancer its TLS port
must be 443, which cannot be claimed from a separate OrbitChat listener here. Do not configure TURN
or a relay range until dedicated DNS/certificates and host-verified ports are available. Sources
reviewed 2026-09-30: [LiveKit ports and firewall](https://docs.livekit.io/transport/self-hosting/ports-firewall/)
and [LiveKit deployment/TURN](https://docs.livekit.io/transport/self-hosting/deployment/).

The only implemented firewall adapter is firewalld. It adds runtime rich rules with a finite
timeout and `OrbitChat:<entry>` owner prefix. UFW and direct nftables are detected but deliberately
not mutated because this manager does not yet have an equally safe exact-owner/finite-lease API for
them. `ufw disable`, firewall resets/flushes, privileged containers, host networking, Docker socket
access, router UI, SSH, Telnet, and router passwords are not used.

No real gateway, firewall, Caddy host configuration, DNS credential, or external media path is
available in CI. Fake-gateway and fake-firewall tests cover lifecycle and conflicts; a real router
smoke remains an explicit operator action using a temporary high port and finite lease.
The native C helpers and systemd host manager target Linux production servers only; a Windows native
C helper build is not applicable to the Electron desktop client.

## Production deployment

`compose.production.example.yaml` requires an operator-owned ignored production env populated from
a secret manager. First inspect the host and active Caddy config, then provide the host-verified
signal/TCP/UDP assignments. Generate the network values and LiveKit YAML only after those values
are set:

```sh
uv run --project infra/network --locked orbitchat-network render-compose-env
uv run --project infra/network --locked orbitchat-network render-livekit
```

Install generated LiveKit YAML at `/etc/orbitchat/livekit.yaml`. API, LiveKit, and MinIO join the
private OrbitChat backend network and external `orbitchat-proxy`, with unique aliases
`orbitchat-api`, `orbitchat-livekit`, and `orbitchat-minio`. Existing Matrix Caddy must persistently
join `orbitchat-proxy` through its own Compose file; the exact minimal patch is in
[`infra/caddy/README.md`](../caddy/README.md). Postgres, Redis, ClamAV, minio-init, and MinIO
Console stay on the private backend network. MinIO's embedded Console is disabled by
`MINIO_BROWSER=off`.

Only the explicitly assigned LiveKit RTC TCP fallback and UDP mux are host-published by the
OrbitChat stack. API 8000, LiveKit signaling 7880, and MinIO S3 9000 are not published. Caddy
connects over Docker DNS, never to `127.0.0.1` inside its own container.

`orbitchat-network render-caddy` emits snippets using `orbitchat-api`, `orbitchat-livekit`, and
`orbitchat-minio`. Preserve the JTF routes and fallback; import `orbitchat_api` inside the existing
`ghostdrive.zapto.org` site before its fallback. Use `handle /api/*` (not `handle_path`) to preserve
FastAPI's prefix. Import the LiveKit listener snippet only after selecting and reviewing a free
existing Caddy TLS slot from 9444-9446. The 9443 S3 site may share the Caddy process by SNI, but
the complete active config must be inspected/validated first. Never overwrite the Matrix Caddyfile.

Install `orbitchat-network.service` and `orbitchat-production.service` only after the real host port
assignments, Caddy routing, and firewall ownership are reviewed. The manager is separate from
Compose and FastAPI. Do not run `prepare` until a discovery-only operator review confirms all
selected ports are unowned. TURN remains disabled until its own hostname/certificate and ports are
available.
