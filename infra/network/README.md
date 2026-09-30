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
orbitchat-network prepare
orbitchat-network serve
orbitchat-network release
ORBITCHAT_NETWORK_REAL_ROUTER_SMOKE=true orbitchat-network router-smoke
```

The real-router smoke is separately gated by `ORBITCHAT_NETWORK_REAL_ROUTER_SMOKE=true`; it creates
and deletes one TCP mapping in the temporary high-port range 61000-65535, does not add a firewall
rule, and reports public reachability as `NOT_RUN`.

`prepare` calculates the typed inventory, detects the active default gateway and firewall, ensures
finite mappings and owned firewall rules, then reports reachability as **not run**. A local mapping
is never reported as public Internet success. `serve` prepares once and renews leases; clean shutdown
releases only state stored with the OrbitChat owner identifier. If the process is killed, PCP,
NAT-PMP, UPnP, and firewalld runtime leases are finite and expire without a cleanup command.

The production inventory is the only source for TCP/UDP listener ports. Caddy keeps the public
API/realtime/download route on 443/TCP and uses dedicated TLS listeners 8443/TCP for LiveKit
signaling and 9443/TCP for the MinIO S3 API. LiveKit media uses the documented UDP mux 7882/UDP,
TCP fallback 7881/TCP, TURN 3478/UDP and 5349/TCP, and a configured relay UDP range. No API 8000,
PostgreSQL, Redis, ClamAV, MinIO console, Docker, SSH, or metrics port is in the inventory.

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

`compose.production.example.yaml` is production-like and requires an operator-owned ignored
`deploy/.env` populated from a secret manager. Generate its network values and LiveKit YAML from the
inventory:

```sh
uv run --project infra/network --locked orbitchat-network render-compose-env
uv run --project infra/network --locked orbitchat-network render-livekit
```

Install the generated LiveKit YAML at `/etc/orbitchat/livekit.yaml`; include the generated port
variables alongside secret references in the local Compose env file. The API and S3 upstreams bind
to `127.0.0.1:8000` and `127.0.0.1:9000`; LiveKit signaling binds to loopback `7880`. UDP mux,
WebRTC TCP fallback, TURN, and relay UDP listeners are the only Compose ports published to the host.
PostgreSQL, Redis, ClamAV, and the MinIO console have no host bindings.

`orbitchat-network render-caddy` emits only an importable OrbitChat snippet. First inspect the
existing host Caddy configuration. Add `import orbitchat_api` inside the existing
`ghostdrive.zapto.org` site block, preserving every existing route, and import the generated file at
the top level to add dedicated LiveKit TLS 8443 and S3 TLS 9443 listeners. Validate the merged
configuration with `caddy validate` before a controlled reload. Do not overwrite the existing
Caddyfile. The Caddy host must have a working CA-issued certificate for `ghostdrive.zapto.org` and
certificate renewal via the existing 443 listener.

Install `orbitchat-network.service` and `orbitchat-production.service` only after supplying the
ignored production env and the two built native helpers. The network service runs before production
Compose and renews leases continuously; systemd clean stop invokes release, while finite gateway
leases expire after a crash. The service is not in Compose and does not grant privileges to FastAPI.
