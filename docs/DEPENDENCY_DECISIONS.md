> Historical backend/shared report. Previous client references are retired;
> see [replacement integration](NEW_CLIENT.md). No acceptance of a new client is established here.

# Dependency decisions

Checked 2026-07-13. Exact application package patches are intentionally resolved into lockfiles by owning agents after compatibility testing; ranges below prevent unreviewed major upgrades.

| Component | Selected | Reason / compatibility | Official source |
|---|---|---|---|
| Python | 3.12 | locally installed supported stable baseline | https://www.python.org/downloads/ |
| FastAPI | `>=0.138,<0.139` | current official release notes; Pydantic v2 | https://fastapi.tiangolo.com/release-notes/ |
| Pydantic | `>=2.9,<3` | FastAPI compatible v2 baseline | https://docs.pydantic.dev/ |
| SQLAlchemy | `>=2.0,<2.1` | async ORM APIs | https://docs.sqlalchemy.org/ |
| Alembic | `>=1.14,<2` | SQLAlchemy migration tool | https://alembic.sqlalchemy.org/ |
| React | `^19.2.7` | latest stable listed by official React versions | https://react.dev/versions |
| Node | 22 LTS image | available locally; Electron build tooling | https://nodejs.org/en/about/previous-releases |
| PostgreSQL | `17-alpine` | verified official Docker tag | https://www.postgresql.org/docs/ |
| Redis | `8-alpine` | verified official Docker tag | https://redis.io/docs/latest/ |
| MinIO | `RELEASE.2025-04-22T22-12-26Z` | verified tag; S3-compatible local store | https://min.io/docs/ |
| LiveKit | `livekit/livekit-server` | official self-hosting image naming; exact tag pending tool correction | https://docs.livekit.io/transport/self-hosting/vm/ |
| Compose | Specification/no `version` | `version` is obsolete | https://docs.docker.com/reference/compose-file/version-and-name/ |

Platform limitations: full Electron E2E is Linux/Xvfb in containers; Windows GUI/media tests require a hosted runner or dedicated VM. LiveKit production requires DNS, TLS, TURN and UDP networking planning.
