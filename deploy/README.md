# Deployment files

The canonical local, production-like stack is the root `compose.yaml`. It starts PostgreSQL,
Redis, MinIO initialization, LiveKit, migration, and API services with health-based ordering and
persistent database/object volumes. Copy the root `.env.example` to an ignored `.env`, replace all
placeholder credentials, and run from the repository root:

```powershell
Set-Location "I:\orbi chat"
docker compose up --build --wait
Invoke-RestMethod http://127.0.0.1:8000/health/ready
```

Stop it without deleting data with `docker compose down`. Add `--volumes` only for an explicitly
disposable test project. Migration jobs run `alembic upgrade head`; rerunning that command is safe.

`compose.integration.yaml` is only a local host-to-container test override. It changes the CORS
origin and network reachability for the headless production-renderer test and must not be used as
an Internet deployment definition.

`server.env.example` documents production inputs. Keep Docker-internal service names (`postgres`,
`redis`, `minio`, `livekit`, `clamav`) separate from public DDNS URLs. The production API accepts
only `ghostdrive.zapto.org` as Host and `orbitchat://app` as CORS/refresh Origin; internal MinIO and
LiveKit may use HTTP only at their exact private service endpoints. Public storage and LiveKit
URLs remain TLS-only.

The production-like example uses the fixed static port plan. API and realtime use existing Matrix
Caddy on 443/TCP; S3 uses existing Caddy SNI on 9443/TCP; LiveKit signaling uses the new Caddy
listener 9447/TCP; direct LiveKit RTC uses 7883/TCP and 7882/UDP. The LiveKit service publishes
exactly `7883:7883/tcp` and `7882:7882/udp`. API 8000, signaling 7880, MinIO 9000/9001, PostgreSQL,
Redis, and ClamAV remain private. API, LiveKit, and MinIO use unique aliases on the external
`orbitchat-proxy`; details are in the [Caddy guide](../infra/caddy/README.md).

Copy `server.env.example` to an ignored production env file and populate secrets using the host
secret manager. The checked-in `livekit.production.example.yaml` matches the pinned LiveKit 1.13.3
image: `rtc.tcp_port: 7883`, `rtc.udp_port: 7882`, no UDP range, and `turn.enabled: false`. TURN
remains `TURN_TLS_BLOCKED`; do not share the existing coturn service. Do not configure 8443, 7881,
3478, 49160-49259, 50000-50100, or 9445 for OrbitChat.

This deployment does not automatically open firewall ports or create router mappings. After separate
operator review, manually configure UFW for new ports 9447/TCP, 7883/TCP, and 7882/UDP, then create
router forwards to the server's actual LAN address. Inspect existing 443/TCP and 9443/TCP forwards;
do not add duplicates. Docker-published ports can bypass UFW's normal input chain, so UFW rules and
`ufw status` alone are not proof of the Docker exposure boundary. Inspect the host's Docker firewall
path and verify externally; instructions and the caveat are in
[`infra/network/README.md`](../infra/network/README.md). No host commands are executed by OrbitChat.

The host Caddy operator must merge the persistent `orbitchat-proxy` network, `9447:9447/tcp`
publication, and routes from [`infra/caddy/README.md`](../infra/caddy/README.md). Import
`orbitchat_api` inside the existing `ghostdrive.zapto.org` site before JTF's fallback; it preserves
`/api/v1` and all current MCP routes. S3 stays on the root path. Validate the complete merged Caddy
config before an operator-approved reload. Never overwrite the existing Caddyfile or change
unrelated services.

The packaged production CSP allows the API/realtime origins plus exactly
`wss://ghostdrive.zapto.org:9447` for LiveKit and `https://ghostdrive.zapto.org:9443` for S3. A
staging API override does not inherit these production origins. Do not include No-IP credentials,
signing keys, or wildcard connect sources in build configuration.

Validate configuration without starting services:

```sh
ORBITCHAT_SERVER_ENV_FILE=deploy/server.env.example docker compose \
	--env-file deploy/server.env.example \
	--env-file deploy/network.env.example \
	--file compose.production.example.yaml config --quiet
```

After all code is reviewed and the operator manually configures the host/router, verify the
certificate chain and hostname on 443, S3 SNI and LiveKit WSS on 9443/9447, then verify OrbitChat
readiness JSON, authenticated realtime, presigned upload/download, and RTC 7883/TCP plus 7882/UDP
from an independent network. TURN remains disabled. A local mapping or a TLS 200 response from the
unrelated Caddy gateway does not satisfy these gates.

Back up the PostgreSQL volume with `pg_dump` and the object bucket with the storage provider's
versioned backup mechanism as one consistency set. Test restore and `alembic upgrade head` before
upgrading production. Schedule both `python -m orbitchat.uploads.cleanup --limit 100` and
`python -m orbitchat.maintenance.cleanup --limit 1000` inside the trusted service network.

Back up the PostgreSQL volume with `pg_dump` and the object bucket with the storage provider's
versioned backup mechanism as one consistency set. Test restore and `alembic upgrade head` before
upgrading production. Schedule both `python -m orbitchat.uploads.cleanup --limit 100` and
`python -m orbitchat.maintenance.cleanup --limit 1000` inside the trusted service network.
