# OrbitChat desktop client

**License:** Proprietary — All Rights Reserved. See the repository root `LICENSE`. Third-party
dependencies retain their own licenses as documented in `THIRD_PARTY_NOTICES.md`.

Electron 43 + React 19 + strict TypeScript desktop client for Windows and Linux. The production
renderer uses the real OpenAPI 0.7.0 HTTP service and realtime v1 WebSocket service by default.
Deterministic mocks and fake media are restricted to explicit test/development modes.

## Install and generate contracts

```powershell
Set-Location "I:\orbi chat\client"
npm ci --no-audit --no-fund
npm run contracts:generate
npm run contracts:check
```

`scripts/generate-contracts.mjs` invokes exact `openapi-typescript@7.13.0` and the repository's
deterministic realtime-schema generator. Generated files under `src/renderer/generated/` must not
be hand-edited. `contracts:check` fails if committed output is stale.

## Service configuration

`VITE_API_BASE_URL` defaults to `http://127.0.0.1:8000/api/v1/`. The client derives realtime from
that URL unless `VITE_REALTIME_URL` is supplied. Set `VITE_SERVICE_MODE=mock` only for an explicit
non-production demo; production rejects it. A missing/unreachable real server produces a visible
configuration/network error instead of silently loading fixtures.

The realtime browser handshake offers `orbitchat.v1` and `orbitchat.token.<access-token>`
subprotocols, reconnects with `?after=<last-sequence>`, validates v1 frames, deduplicates event IDs,
and sends correlated `op` commands. See `docs/REALTIME_PROTOCOL.md` in the repository root.

## Headless checks

```powershell
npm run test:release
npm run test:e2e:renderer
$env:CI='1'; $env:ELECTRON_TEST_MODE='1'; $env:PLAYWRIGHT_HTML_OPEN='never'
npm run test:e2e:electron
```

The digest-pinned `Dockerfile.e2e` uses Node 22.23.1 on Debian 13, a non-root user, D-Bus, Xvfb,
fake media, no host mounts, and a configured Chromium sandbox. A hardened invocation is:

```powershell
docker build --pull --no-cache -f Dockerfile.e2e -t orbitchat-client-e2e:local .
docker run --rm --security-opt no-new-privileges:true --cap-drop ALL --memory 2g --cpus 2 orbitchat-client-e2e:local
```

Do not attach X11/Wayland/PipeWire/PulseAudio sockets, `/dev/video*`, `/dev/snd`, USB, or the Docker
socket. Do not run visible Electron on the user's active session.

## Packaging

`npm run dist:win` builds unsigned NSIS on Windows. Repository scripts never receive production
signing credentials. The dedicated Windows release-signing workflow signs the unpacked application,
packages it without credentials, verifies the installed `OrbitChat.exe`, and signs the outer
installer. Its credential-bearing jobs do not check out or execute repository code. `npm run dist:linux` builds Linux AppImage and
deb targets in Linux. Publishing is disabled. The release
artifact templates are:

- `../dist/windows/OrbitChat-Setup-${version}.exe`
- `../dist/linux/orbitchat_${version}_${arch}.deb`

The Linux post-pack hook sets the bundled Chromium sandbox to root ownership and mode 4755 before
FPM creates the package. Signing credentials are deliberately absent and must be resolved before
release. The proprietary `LICENSE` and `THIRD_PARTY_NOTICES.md` are copied into packaged resources;
Electron/Chromium and operating-system third-party notices must also remain intact.
