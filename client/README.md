# OrbitChat desktop client

OrbitChat is an original Electron + React + strict TypeScript desktop client for Windows and Linux. Android is intentionally deferred. The client is currently mock-first because the shared backend contract exposes only health checks and a minimal auth response; see `docs/coordination/client-contract-requests.md` for the exact integration gaps.

## Process boundaries

- `src/main`: lifecycle, secure window policy, OS-protected session storage, validated IPC handlers, dialogs, notifications, external links, and screen-source discovery.
- `src/preload`: a bundled, frozen, typed API with named methods only. It does not expose `ipcRenderer`, Node, paths, or arbitrary invoke/send primitives.
- `src/renderer`: React UI with no Electron or Node imports.
- `src/shared`: transport-safe schemas and types shared by main/preload/renderer.
- Renderer services and portable domain/state modules are adapter-driven for later Android reuse.

## Local headless checks

```powershell
npm ci
npm run format:check
npm run lint
npm run typecheck
npm test
npm run test:coverage
$env:CI='1'; $env:ELECTRON_TEST_MODE='1'; $env:PLAYWRIGHT_HTML_OPEN='never'; npm run test:e2e:renderer
```

Do not run visible Electron, headed Playwright, UI mode, Inspector, real media prompts, or native dialogs in the active host session.

## Linux Electron E2E

The image uses a Docker Hub-verified digest-pinned Node 22.16.0 Debian base, deterministic fonts/locale/timezone, a non-root runtime user, a correctly configured Chromium setuid sandbox, D-Bus session, and Xvfb at 1920×1080×24. Electron 43 requires an explicit `install-electron` cache step.

```powershell
docker build --file Dockerfile.e2e --tag orbitchat-client-e2e:local .
docker run --name orbitchat-client-e2e --cap-add=SYS_ADMIN orbitchat-client-e2e:local
```

`SYS_ADMIN` is added only to permit Chromium namespace creation while retaining the Electron sandbox; `--no-sandbox` and `--privileged` are prohibited. Do not mount X11/Wayland/PipeWire/PulseAudio sockets, `/dev/video*`, `/dev/snd`, USB, or the Docker socket. The image mounts nothing by default and uses deterministic native/media adapters.

## Packaging

`npm run dist:win` produces a signing-ready NSIS target on Windows. `npm run dist:linux` produces AppImage and deb targets on Linux. Publishing is disabled by command policy and no signing credentials are stored in the repository. Run `npm run icons` to deterministically regenerate the original placeholder icon set. See `docs/adr/001-packaging.md` for the electron-builder decision.
