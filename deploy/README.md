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

`server.env.example` documents production inputs. A production API deliberately refuses to start
unless it has strong independent secrets, TLS internal/public object-storage endpoints, ClamAV,
and HTTPS/WSS LiveKit endpoints. The repository does not contain certificates, public DNS, a TURN
deployment, backup storage, or a production reverse proxy. Operators must provide those items and
must not expose PostgreSQL, Redis, MinIO administration, ClamAV, or LiveKit administration ports.

Back up the PostgreSQL volume with `pg_dump` and the object bucket with the storage provider's
versioned backup mechanism as one consistency set. Test restore and `alembic upgrade head` before
upgrading production. Schedule both `python -m orbitchat.uploads.cleanup --limit 100` and
`python -m orbitchat.maintenance.cleanup --limit 1000` inside the trusted service network.
