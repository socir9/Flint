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

The production-like example is `compose.production.example.yaml`. It joins API, LiveKit, and MinIO
to the external `orbitchat-proxy` Docker network with unique aliases for the existing containerized
Matrix Caddy; it does not use host loopback upstreams and does not publish API 8000, signaling
7880, S3 9000, PostgreSQL, Redis, ClamAV, or Console 9001. The dedicated Matrix Caddy Compose patch
is documented in [the Caddy operator guide](../infra/caddy/README.md). Do not start this stack until
host-verified RTC port assignments are set.

Copy `server.env.example` to an ignored local env file and populate secrets using the host secret
manager. Generate network values only after inspecting the complete host/Caddy port ownership with
`orbitchat-network render-compose-env` and `orbitchat-network render-livekit`. Missing assignments
fail closed. LiveKit uses internal `redis:6379`, a single RTC UDP mux, and a configured TCP fallback.
TURN is disabled (`TURN_TLS_BLOCKED`) until a separate TURN domain/certificate and non-conflicting
ports are verified. Matrix-owned 7881/TCP and 50000-50100/UDP are forbidden.

The host Caddy operator must inspect the existing Caddyfile and merge the exact minimal Matrix
Compose network patch and Caddy handler from
[`infra/caddy/README.md`](../infra/caddy/README.md). Import `orbitchat_api` inside the existing
`ghostdrive.zapto.org` site before JTF's fallback; it preserves `/api/v1` and all MCP routes. Route
API, LiveKit, and S3 to Docker aliases. MinIO presigned S3 URLs remain root-path and must not use a
path prefix. Validate the combined Caddy config before a controlled reload. Never overwrite the
existing Caddyfile.

Do not start either host unit yet. The typed network env assignments remain blank until an operator
inspects the actual host and Caddy configuration. After the persistent Caddy proxy network, route,
TLS endpoint, and free RTC port assignments are approved, install the dedicated units
`infra/network/orbitchat-network.service` and `infra/network/orbitchat-production.service` with the
ignored environment/certificates. Before any `prepare`, use `orbitchat-network status` or
`orbitchat-network discover` for read-only discovery; these commands do not create mappings.
`prepare` is mutating and must wait for a separate operator approval. The FastAPI container stays
non-root and receives no `NET_ADMIN`, host networking, or Docker socket. Host-firewall management
is opt-in and supports only firewalld; UFW and nftables are not modified.

Build the desktop package with host-selected values in
`VITE_PUBLIC_CONNECT_ORIGINS_JSON` so the packaged renderer CSP includes the verified LiveKit
signaling TLS URL and S3 endpoint without wildcard sources. Do not use 8443 (n8n-owned) or assume
any 9444-9446 Matrix Caddy listener is free without inspecting the complete Caddy config.
Do not include No-IP credentials, a public IP literal, or signing keys in build configuration.

Validate configuration without starting services:

```sh
docker compose --env-file /etc/orbitchat/production.env -f compose.production.example.yaml config
```

After operator-approved installation, verify the certificate chain and hostname on 443, the
host-selected Matrix Caddy signaling slot, and S3 SNI on 9443. Then verify OrbitChat readiness JSON,
an authenticated public WebSocket handshake, a real presigned upload/download, and the LiveKit RTC
TCP/UDP assignments from an external network. TURN remains disabled (`TURN_TLS_BLOCKED`) until a
dedicated TURN domain/certificate and non-conflicting ports are provisioned. A local mapping or a
TLS 200 response from the unrelated Caddy gateway does not satisfy these gates.

Back up the PostgreSQL volume with `pg_dump` and the object bucket with the storage provider's
versioned backup mechanism as one consistency set. Test restore and `alembic upgrade head` before
upgrading production. Schedule both `python -m orbitchat.uploads.cleanup --limit 100` and
`python -m orbitchat.maintenance.cleanup --limit 1000` inside the trusted service network.

Back up the PostgreSQL volume with `pg_dump` and the object bucket with the storage provider's
versioned backup mechanism as one consistency set. Test restore and `alembic upgrade head` before
upgrading production. Schedule both `python -m orbitchat.uploads.cleanup --limit 100` and
`python -m orbitchat.maintenance.cleanup --limit 1000` inside the trusted service network.
