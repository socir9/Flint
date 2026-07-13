# OrbitChat

OrbitChat is an original Discord-like desktop MVP with a FastAPI/PostgreSQL backend and an
Electron/React client. This repository is the single source of truth: it builds and runs without
`I:\OrbitChat-backend` or `I:\OrbitChat-client`. Android remains deferred.

## Release status

Release candidate `0.1.0-rc.0` is integrated and functionally validated, but is **not releasable**.
The real production-mode renderer passed HTTP, realtime v1 messaging, upload, refresh persistence,
restart recovery, and logout against the isolated server. The remaining blockers are recorded in
[the release report](docs/RELEASE_REPORT.md), notably unresolved critical/high container findings,
unresolved MinIO/Redis third-party licensing review, unsigned Windows code, absent remote CI, and
unperformed real-device media/manual accessibility tests. Do not merge to `main` or distribute the
artifacts yet.

## Repository layout

- `server/`: FastAPI source, migrations `0001`-`0003`, locked Python dependencies, tests, and
  production/test Dockerfiles.
- `client/`: Electron main/preload, React renderer, generated OpenAPI/realtime types, tests, icons,
  and Windows/Linux packaging configuration.
- `contracts/`: canonical OpenAPI 0.7.0 and realtime v1 JSON Schemas.
- `deploy/`: deployment examples and the isolated real-stack test override.
- `docs/`: architecture, development, installation, security, performance, and release evidence.
- `dist/windows` and `dist/linux`: ignored local package outputs.

## Quick local stack

Prerequisites: Git, Docker Desktop/Engine with Compose v2, Node 22.23.1 for host client work, and
enough resources for PostgreSQL, Redis, MinIO, LiveKit, and the API. No host media/display devices
are required for automated tests.

```powershell
Set-Location "I:\orbi chat"
Copy-Item .env.example .env
# Replace every placeholder in .env before continuing.
docker compose config --quiet
docker compose up --build --wait
Invoke-RestMethod http://127.0.0.1:8000/health/ready
```

The migration job runs before the API. Stop while retaining data with `docker compose down`.
Never add `--volumes` unless the selected Compose project is disposable.

## Client development and contracts

```powershell
Set-Location "I:\orbi chat\client"
npm ci --no-audit --no-fund
npm run contracts:generate
npm run contracts:check
npm run dev
```

Production builds default to real services. Mocks are available only in test mode or an explicit
non-production `VITE_SERVICE_MODE=mock`; a production build configured for mocks fails.

## Validation and packaging

```powershell
Set-Location "I:\orbi chat\client"
npm run test:release
npm run test:e2e:renderer
$env:CI='1'; $env:ELECTRON_TEST_MODE='1'; $env:PLAYWRIGHT_HTML_OPEN='never'
npm run test:e2e:electron
npm run dist:win
```

The complete backend test command and isolated Compose procedure are in
[development instructions](docs/DEVELOPMENT.md). Linux packaging must run in Linux/WSL/Docker;
see [building](docs/BUILDING.md). Artifacts are placed at
`dist/windows/OrbitChat-Setup-0.1.0-rc.0.exe` and
`dist/linux/orbitchat_0.1.0-rc.0_amd64.deb`.

## Documentation

- [Server installation](docs/SERVER_INSTALLATION.md)
- [Windows client installation](docs/CLIENT_WINDOWS_INSTALLATION.md)
- [Linux client installation](docs/CLIENT_LINUX_INSTALLATION.md)
- [Development](docs/DEVELOPMENT.md) and [building](docs/BUILDING.md)
- [Realtime protocol](docs/REALTIME_PROTOCOL.md)
- [Security review](docs/SECURITY_REVIEW.md)
- [Performance report](docs/PERFORMANCE_REPORT.md)
- [Known limitations](docs/KNOWN_LIMITATIONS.md)
- [Manual media checklist](docs/MANUAL_MEDIA_TESTS.md)
- [Android roadmap](docs/MOBILE_PLAN.md)

## License

**Proprietary — All Rights Reserved.** OrbitChat is proprietary and confidential; no open-source
license is granted for this project. See [LICENSE](LICENSE) for the controlling terms.

Third-party dependencies retain their own licenses and notices. The inventory, attribution, and
strong-copyleft release blockers are documented in
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
