# OrbitChat

OrbitChat is an original Discord-like desktop MVP for Windows and Linux. Android is deferred until
the desktop product and contracts are stable.

## Release status

The current `integration` implementation baseline is **not a release candidate**. Backend M1-M6
and client M0 are integrated, but client M1-M5 remain on `agent/client` because the real
REST/WebSocket adapter does not match OpenAPI 0.7.0 and realtime protocol v1. The final review also
found unresolved critical/high container-image findings. See the
[release report](docs/RELEASE_REPORT.md) and [known limitations](docs/KNOWN_LIMITATIONS.md).

Do not merge `integration` to `main` or distribute the preserved unsigned packages while the
release recommendation is blocked.

## Development

Prerequisites are Git, Docker Desktop or Docker Engine with Compose v2, and enough resources for
PostgreSQL, Redis, MinIO, LiveKit, the API, and isolated test runners. Application development is
Docker-first. Do not attach host camera, microphone, screen, audio, display sockets, or the Docker
socket to test containers.

1. Copy `.env.example` to a local ignored environment file and replace every development-only
   value. Never commit credentials.
2. Validate Compose with `docker compose config --quiet`.
3. Follow [Docker development](docs/DOCKER_DEVELOPMENT.md) and
   [headless testing](docs/HEADLESS_TESTING.md).
4. Run the relevant backend/client commands from [the test strategy](docs/TEST_STRATEGY.md).

The current clean integration environment is incomplete: a deterministic seed job and a composed
real-client/Electron acceptance runner still need implementation. The existing tests must not be
described as full-system E2E.

## Packaging

Client packaging is configured for unsigned Windows x64 NSIS, Linux x86_64 AppImage, and amd64
Debian packages. Required release validation must run on a GitHub-hosted Windows runner or a
dedicated Windows VM and on the supported Ubuntu runner. Never launch GUI/package smoke tests in
the user's active desktop session. Current candidate package evidence and checksums are recorded in
the [release report](docs/RELEASE_REPORT.md); those files came from the unmerged client branch.

## Documentation

- [Product requirements](docs/PRODUCT_REQUIREMENTS.md)
- [Architecture](docs/ARCHITECTURE.md)
- [Data model](docs/DATA_MODEL.md)
- [Realtime protocol](docs/REALTIME_PROTOCOL.md)
- [Media architecture](docs/MEDIA_ARCHITECTURE.md)
- [Security and threat model](docs/SECURITY_AND_THREAT_MODEL.md)
- [Security review](docs/SECURITY_REVIEW.md)
- [Performance report](docs/PERFORMANCE_REPORT.md)
- [Manual media checklist](docs/MANUAL_MEDIA_TESTS.md)
- [Troubleshooting and known limitations](docs/KNOWN_LIMITATIONS.md)
- [Android roadmap](docs/MOBILE_PLAN.md)
