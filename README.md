# OrbitChat

OrbitChat retains its existing FastAPI/PostgreSQL backend. ScreenShare 0.2.0 is the new Rust/Slint desktop client in `screenshare/`.
The old client was removed at the owner's request. Android is deferred.

## Layout

- `server/`: API, services, migrations, locked dependencies and backend tests.
- `contracts/`: canonical OpenAPI 0.8.0, realtime v1 and permissions.
- `infra/` and `deploy/`: existing backend infrastructure and deployment examples.
- `screenshare/`: new client, native LiveKit transport, signed updater and packaging.
- `client/`: retirement instructions.
- `docs/NEW_CLIENT.md`: integration requirements for the same backend.

## Local backend

Use Git and Docker Desktop/Engine with Compose v2; set `DISABLE_TELEMETRY=1`.
If `.env` is absent, copy `.env.example` and replace its placeholders.
Preserve an existing `.env` and its project/port configuration.

```powershell
docker compose config --quiet
docker compose up --build --wait
Invoke-RestMethod http://127.0.0.1:8000/api/v1/health/ready
```

Migrations precede the API. `docker compose down` retains stored data.
Do not delete database/storage volumes during client development.

## Validation

```powershell
pwsh -NoProfile -File scripts/test-all.ps1
```

Linux: `sh scripts/test-all.sh`. Both run backend tests in a fresh Compose
project with the existing 90% coverage gate. Backend CI is retained. ScreenShare has separate Windows/Linux headless CI and local acceptance;
see [client build and limitations](screenshare/README.md).

See [development](docs/DEVELOPMENT.md), [building](docs/BUILDING.md),
[server installation](docs/SERVER_INSTALLATION.md),
[realtime](docs/REALTIME_PROTOCOL.md) and [new client](docs/NEW_CLIENT.md).

## License

**Proprietary — All Rights Reserved.** See [LICENSE](LICENSE).
Third-party software retains its own licenses and notices; see
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
