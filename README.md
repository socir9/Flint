# Flint

Flint (formerly OrbitChat) is an open-source, self-hostable chat and calling
platform: a FastAPI/PostgreSQL backend with realtime WebSocket sync and LiveKit
media, plus native clients for Windows, Linux and Android.

## Architecture

- **Backend** (`server/`): a modular FastAPI monolith that owns REST and WebSocket
  authorization, durable chat state, realtime fan-out, S3-compatible upload
  policy, and LiveKit token/webhook integration. Domain services are separated
  from the HTTP layer and from the PostgreSQL, Redis, MinIO and LiveKit
  adapters. LiveKit is the only media/SFU plane.
- **Contracts** (`contracts/`): the canonical OpenAPI, realtime and permission
  schemas, generated from the backend route graph and validated on their own.
- **Desktop clients** share the Rust/Slint UI in `screenshare/` with native
  LiveKit RTC, secure session storage, verified downloads and a signed updater.
- **Android client** (`screenshare/android/`) pairs a Kotlin/Compose UI with the
  shared Rust adapters and the native LiveKit Android SDK.
- **Infrastructure** (`infra/`, `deploy/`): Docker Compose stacks and
  deployment examples for the backend and its services.

See [architecture](docs/ARCHITECTURE.md), [product requirements](docs/PRODUCT_REQUIREMENTS.md)
and [data model](docs/DATA_MODEL.md) for details.

## Features

- Accounts, profiles, presence, friends and blocks; direct messages and
  communities with channels, roles and invites.
- Realtime messages with edit, delete, reply, reactions, typing and unread
  state, sequenced per recipient and resumable after reconnect.
- Streamed attachments with resumable large-file transfers, previews, and
  explicit length/SHA-256-verified downloads.
- Voice, video and screen share over LiveKit, with per-call consent for
  microphone, camera and screen capture.
- Windows and Linux desktop apps (Rust/Slint), an Android app (Kotlin), dark and
  light themes plus custom palettes, and signed auto-updates.

Some UI features (for example communities management, link previews, blocks,
avatar upload and account deletion) exist in the backend contracts before they
appear in every client. See [known limitations](docs/KNOWN_LIMITATIONS.md) and the
[client README](screenshare/README.md) for the current client scope.

## Supported platforms

| Component | Platforms |
| --- | --- |
| Backend | Linux and Windows containers (Docker Engine/Desktop with Compose v2), x86-64/arm64 Linux |
| Desktop client | Windows 10/11 (x86-64), Linux (x86-64, X11 and Wayland) |
| Android client | Android 9 (API 28) or newer, arm64 and x86_64 emulator |

## Installation

### Backend (self-hosting)

Requires Docker with Compose v2. If `.env` is absent, copy `.env.example` and
replace its placeholders; keep an existing `.env` and its project/port settings.

```powershell
docker compose config --quiet
docker compose up --build --wait
Invoke-RestMethod http://127.0.0.1:8000/api/v1/health/ready
```

The `migrate` service applies migrations before the API starts. `docker compose down` retains stored data;
never add `--volumes` for development or production data. See
[server installation](docs/SERVER_INSTALLATION.md) for production ports, secrets,
backups and hardening.

### Desktop client

Prebuilt packages are published as signed Flint releases: a Windows installer
(`Flint-Setup`) and an Arch Linux package (`flint-chat`, command `flint`).
Build from source with:

```sh
cargo build --workspace --locked --release --manifest-path screenshare/Cargo.toml
```

Windows needs MSVC/C++ tooling; Linux needs Clang 21+, Qt6 Widgets/Wayland,
D-Bus, GLib, X11/XKB, ALSA, OpenSSL and FFmpeg development packages. See
[building](docs/BUILDING.md) and the [client README](screenshare/README.md).

### Android client

JDK 17, Android SDK 35, NDK 27.2 and the `aarch64-linux-android` Rust target. See
the [Android README](screenshare/android/README.md).

## Testing

The backend suite runs in a fresh Compose project against real PostgreSQL,
Redis, MinIO and LiveKit services, with a 90% branch-aware coverage gate:

```powershell
pwsh -NoProfile -File scripts/test-all.ps1
```

```sh
sh scripts/test-all.sh
```

Client and contract checks:

```sh
cargo test --workspace --locked --manifest-path screenshare/Cargo.toml --all-targets
node --test .github/scripts/test-evidence.test.mjs .github/scripts/verify-machine-evidence.test.mjs
python -m unittest discover -s scripts/tests -v
```

CI runs backend, desktop (Windows/Linux headless), Android and integration
workflows; see [test strategy](docs/TEST_STRATEGY.md) and
[development](docs/DEVELOPMENT.md). Every pull request records structured Test
Evidence as described in [CONTRIBUTING.md](CONTRIBUTING.md).

## Repository layout

- `server/`: API, services, migrations, locked dependencies and backend tests.
- `contracts/`: OpenAPI, realtime and permission contracts.
- `screenshare/`: desktop and Android clients, packaging and release tooling.
- `infra/` and `deploy/`: infrastructure and deployment examples.
- `docs/`: architecture, security, operations and licensing documentation.

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md) and [AGENTS.md](AGENTS.md) before
opening a pull request. Changes target `integration`; `main` is release-only.
Report security issues privately as described in [SECURITY.md](SECURITY.md).

## License

Flint is free software licensed under the **GNU Affero General Public License,
version 3 (AGPL-3.0)**. See [LICENSE](LICENSE) and [LICENSE-NOTICE.md](LICENSE-NOTICE.md).
Third-party software keeps its own licenses and notices; see
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) and
[LICENSING_ARCHITECTURE.md](docs/LICENSING_ARCHITECTURE.md).

Copyright (C) 2026 Michał and contributors.
