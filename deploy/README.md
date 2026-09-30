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

The production-like example is `compose.production.example.yaml`. It binds the API, LiveKit
signaling, and MinIO S3 upstreams to loopback for the existing host Caddy, publishes only the
LiveKit TCP/UDP media and TURN ports from [the typed inventory](../infra/network/README.md), and
does not publish PostgreSQL, Redis, ClamAV, or MinIO console port 9001. The repository has no access
to the live Caddy configuration, certificate files, router, host firewall, or current service
deployment; inspect the target host before installing anything.

Copy `server.env.example` to an ignored local env file and populate secrets using the host secret
manager. Generate the separate non-secret port values and LiveKit config from the typed inventory
with `orbitchat-network render-compose-env` and `orbitchat-network render-livekit`. Merge the
generated values with operator secrets into `/etc/orbitchat/production.env`; never commit that
file. Set `LIVEKIT_TURN_CERT_FILE` and `LIVEKIT_TURN_KEY_FILE` to a CA-issued certificate/key for
`ghostdrive.zapto.org`. The LiveKit config uses internal `redis:6379`, advertises the public hostname,
sets a UDP mux on 7882, TCP fallback on 7881, TURN/UDP 3478, TURN/TLS 5349, and the generated UDP
relay range. It does not use default media ranges from memory.

The host Caddy operator must inspect the existing Caddyfile, add `import orbitchat_api` inside its
existing `ghostdrive.zapto.org` site block, and import
[`infra/caddy/orbitchat.caddy`](../infra/caddy/orbitchat.caddy) at top level. This preserves existing
routes while adding `/api/*` to loopback API port 8000, a dedicated TLS LiveKit signaling listener
on 8443, and a root-path S3 proxy on 9443. MinIO presigned S3 URLs must not use a path prefix.
Validate the combined Caddy configuration before a controlled reload.

Install the dedicated host units `infra/network/orbitchat-network.service` and
`infra/network/orbitchat-production.service` after building the pinned native helpers and supplying
the ignored environment/certificates. The network service prepares before the Compose stack starts,
keeps leases renewed, and releases only owned state on shutdown. The FastAPI container stays
non-root and receives no `NET_ADMIN`, host networking, or Docker socket. Host-firewall management is
explicit opt-in and currently supports only firewalld; UFW and nftables are detected but not
modified.

Build the desktop package with
`VITE_PUBLIC_CONNECT_ORIGINS_JSON='["wss://ghostdrive.zapto.org:8443","https://ghostdrive.zapto.org:9443"]'`
so the packaged renderer CSP includes LiveKit signaling and S3 without adding wildcard sources.
Do not include No-IP credentials, a public IP literal, or signing keys in build configuration.

Validate configuration without starting services:

```sh
docker compose --env-file /etc/orbitchat/production.env -f compose.production.example.yaml config
```

After installation, verify the certificate chain and hostname on 443/8443/9443, API readiness JSON,
an authenticated public WebSocket handshake, a real presigned upload/download, LiveKit signaling,
and direct UDP/TURN reachability from an external network. A local mapping or a TLS 200 response
from the unrelated Caddy gateway does not satisfy these gates.

Back up the PostgreSQL volume with `pg_dump` and the object bucket with the storage provider's
versioned backup mechanism as one consistency set. Test restore and `alembic upgrade head` before
upgrading production. Schedule both `python -m orbitchat.uploads.cleanup --limit 100` and
`python -m orbitchat.maintenance.cleanup --limit 1000` inside the trusted service network.

Back up the PostgreSQL volume with `pg_dump` and the object bucket with the storage provider's
versioned backup mechanism as one consistency set. Test restore and `alembic upgrade head` before
upgrading production. Schedule both `python -m orbitchat.uploads.cleanup --limit 100` and
`python -m orbitchat.maintenance.cleanup --limit 1000` inside the trusted service network.
