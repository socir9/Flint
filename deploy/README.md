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

Alembic commits schema changes per revision. If a downgrade stops at the zero-byte
attachment constraint, inspect the current revision and recover with `alembic upgrade head`.
Keep the API and multipart workers stopped during the downgrade. Revision 0019 refuses
to roll back while any multipart completion still needs reconciliation. If it refuses,
use the [multipart forward recovery procedure](multipart-recovery.md) to restore service
on 0019 with the matching API and worker. Repeated negative HEAD responses cannot
prove that an earlier completion has settled. The guard can remain active indefinitely.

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
secret manager. The checked-in `livekit.production.example.yaml` matches the pinned LiveKit 1.14.0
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

### Backend remediation example (2026-10-13)

`compose.production.example.yaml` mounts a dedicated disk-backed `upload_spool`
volume at `/var/lib/orbitchat/upload-spool`. A fresh named volume inherits the image's
UID/GID 10001 and mode 0700; existing volumes must have those permissions verified
by the operator. Apply a filesystem quota and disk alerts to its backing storage.
`ORBITCHAT_UPLOAD_SPOOL_MAX_CONCURRENT` bounds completions; optional
`ORBITCHAT_UPLOAD_SPOOL_MAX_BYTES` bounds aggregate reservations per API process;
`ORBITCHAT_UPLOAD_SPOOL_MIN_FREE_BYTES` keeps a free-space reserve. Multiple workers
need divided budgets and a shared filesystem quota. These budgets do not establish
a new application attachment size ceiling. Temporary files remain unlinked on
close/cancellation, and anonymous open files disappear on process exit.

The example now matches the backend's documented default scanner policy `disabled`:
attachments report `not_scanned`. ClamAV is explicitly enabled with `--profile scanner`
and `ORBITCHAT_MALWARE_SCANNER_MODE=clamav`. Before setting `LIMITS_VERIFIED=true`,
verify the running daemon's StreamMaxLength, MaxFileSize, MaxScanSize and
AlertExceedsMax, mirror those byte values into API settings and run readiness,
clean-file, EICAR and oversize probes. Unverified ClamAV remains fail-closed; this
change does not attest to any running scanner. See `server/README.md` for the
large-file policy. The one-shot MinIO initializer provisions a bucket-scoped API
user; see `infra/minio/README.md`. Review example changes before applying them to
an existing installation. No running production stack is changed by this work.

## Object storage on a fresh host

The Compose definitions build two local images from `infra/minio/Dockerfile`. The inputs
are digest-pinned Chainguard MinIO and mc images plus a BusyBox health/bootstrap executable.
MinIO is still AGPLv3. The distribution change does not add commercial support or attest
to production's custom builds. See [the licensing architecture](../docs/LICENSING_ARCHITECTURE.md).

Test the exact builds and scoped bucket credentials on a new stack before a deployment.
New named volumes inherit UID/GID 65532 from the storage image. An existing data volume
may use a different owner. Take a recoverable, verified backup and test a restored copy
with the candidate image. Start the new image against the copied volume and validate
multipart, Range and access policy before scheduling any cutover. Retain the old image
and unchanged volume as the fallback. The example alone is not a storage migration.

## Message mutation budget

The default is `ORBITCHAT_MESSAGE_BUDGET_MODE=off`. Set `observe` to count operations
using a PostgreSQL window per account without enforcing the limit. During contention,
`observe` lets the mutation commit and records the sample as unmetered. Set `enforce` to return
429 for exceeded budgets or 503 if a concurrent mutation owns the account budget reservation.
Both errors include `Retry-After` and `error.details.retry_after_seconds`. The fixed
window begins at the first counted mutation. `ORBITCHAT_MESSAGE_BUDGET_ATTEMPTS` and
`ORBITCHAT_MESSAGE_BUDGET_WINDOW_SECONDS` both default to 60. These values establish a
testable starting configuration for observation. Select deployment settings from observed
traffic. The three `orbitchat_message_budget_observe_*` counters report committed, unmetered
and known-exceeded operations. Compare the unmetered and committed rates before using
the observed exceedance to choose a threshold. A high unmetered rate leaves the per-account
threshold unqualified. Exact idempotent replays, duplicate reactions and moderator deletes do not
consume slots. A committed mutation and its budget reservation use one transaction across devices and workers.

When metrics are enabled, use `histogram_quantile(0.95, sum by (le, method, route)
(rate(orbitchat_http_route_duration_seconds_bucket[5m])))` for route percentiles.
Track `orbitchat_outbox_oldest_pending_seconds` with the pending count and alert
according to the actual service objective.

### Isolated relay qualification

The embedded LiveKit TURN server rejects private peers by default. For a test network
with an RFC 1918 SFU address, a fixture can allow its single node IP as a /32 under
`turn.allow_restricted_peer_cidrs`. Keep that fixture on an internal network with no
published TURN ports. Do not copy the fixture allowlist into a deployment. The same
relay-only audio and reconnect checks can use a separate coturn test instance.

The backend test image copies the Node executable from a digest-pinned Node image
for local Pyright. npm and its package tree are not part of that image. To run Pyright
outside Docker, install a compatible Node runtime separately.

### Flint LiveKit DDNS monitor

The optional Linux user timer in `deploy/livekit-ddns` checks the current LiveKit
startup address against the single public IPv4 record of ghostdrive.zapto.org.
Use Python 3.11+, an existing Docker operator account with a persistent user
manager, and the production service names used in `watch.py`. Do not grant the
application container access to the Docker socket. Keep state outside Git.

Install watch.py in a private directory `~/.local/share/flint-livekit-ddns`
and the service and timer in `~/.config/systemd/user`. Preserve existing units
and the state file before changing versions. Run
`python3 -I ~/.local/share/flint-livekit-ddns/watch.py` to check without restarting.
After verifying the deployment, use `systemctl --user daemon-reload` and
`systemctl --user enable --now flint-livekit-ddns.timer`. Check the service
journal. To revert, disable the timer with `systemctl --user disable --now
flint-livekit-ddns.timer`, restore any previous units and reload the user manager.

Only --apply permits a restart. Two observations at least 30 seconds apart,
a successful HTTPS response on 9447, no live participants and no ringing or
accepted calls are required. The check is not a call-admission lock. A new
call could arrive during handoff. A failed refresh has a 30-minute cooldown.
Keep rtc.use_external_ip enabled. DNS changes alone cannot repair missing
port forwards or provide relay service.
