# Server installation

## Requirements and ports

Use a supported Docker Engine/Desktop with Compose v2, x86-64/arm64 Linux containers, at least 4
CPU cores, 8 GB RAM, and durable storage. The local stack binds API 8000, PostgreSQL 5432, Redis
6379, MinIO 9000/9001, and LiveKit 7880 to loopback by default. Production must expose only the
TLS reverse proxy, S3 public endpoint, and required LiveKit WebSocket/UDP/TURN paths.

## Start, migrate, health, and stop

```powershell
Set-Location <repository-root>
Copy-Item .env.example .env
# Replace all placeholders. The populated .env is ignored and must not be committed.
docker compose config --quiet
docker compose up --build --wait
docker compose run --rm migrate alembic upgrade head
Invoke-RestMethod http://127.0.0.1:8000/health/ready
docker compose down
```

`up` creates persistent PostgreSQL and MinIO volumes; `down` retains them. Never use `--volumes`
for development/production data. The migration chain is `0001 initial`, `0002 upload inspection`,
and `0003 LiveKit authorization`; repeated `upgrade head` is safe. There is no production default
seed. Integrated tests register unique Alice/Bob accounts through the real API.

For a direct server run, copy `server/.env.example` to ignored `server/.env`, install the locked
environment with `uv sync --frozen`, run `alembic upgrade head`, then
`uvicorn orbitchat.app:app --host 127.0.0.1 --port 8000 --no-access-log`.

## Production configuration

See `deploy/server.env.example`. Production mode fails closed unless independent secrets are at
least 32 characters, object storage is TLS internally and publicly, malware scanning is ClamAV,
and LiveKit is HTTPS/WSS. Place TLS/DNS/TURN/reverse-proxy configuration outside this repository's
local Compose stack. Do not expose database, Redis, ClamAV, or administrative storage ports.

Schedule `python -m orbitchat.uploads.cleanup --limit 100` and
`python -m orbitchat.maintenance.cleanup --limit 1000`. Back up PostgreSQL with `pg_dump` and the
object bucket as one tested restore set before migrations. Readiness identifies the failing
component; inspect `docker compose logs api migrate minio-init` with credential redaction if startup
fails.
