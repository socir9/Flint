# OrbitChat

OrbitChat is an original Discord-like desktop MVP with a FastAPI/PostgreSQL backend and an
Rust/Slint client. This repository is the single source of truth: it builds and runs without
`I:\OrbitChat-backend` or `I:\OrbitChat-client`. Android remains deferred.

## Release status

Native verification and release boundaries are in
[release operations](client/docs/verification/rust-production-release.md) and
[platform testing](client/PLATFORM_TESTING.md). Older Electron release reports are
historical evidence. Source tests do not establish signing, hardware or deployment
acceptance. `main` remains release-only; this audit does not change release policy.

## Repository layout

- `server/`: FastAPI source, migrations `0001`-`0003`, locked Python dependencies, tests, and
  production/test Dockerfiles.
- `client/native/`: Rust workspace, Slint UI, media, updater, tests and Windows/Arch packaging.
- `client/scripts/` and `client/contracts/`: shared service/development tools and generated schemas.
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
```

The application uses native Rust services. Development tooling is not packaged into the client.

## Validation and packaging

```powershell
Set-Location "I:\orbi chat"
pwsh -NoProfile -File scripts/test-all.ps1
```

The complete backend test command and isolated Compose procedure are in
[development instructions](docs/DEVELOPMENT.md). This runs backend and native source quality;
installed-platform/API acceptance is separate. See [building](docs/BUILDING.md) and
[the audit](docs/verification/test-suite-audit.md). Native packages are produced under
`client/native/artifacts/distribution`; historical evidence is preserved.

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
