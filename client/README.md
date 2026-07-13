# OrbitChat desktop client

OrbitChat is an original Electron + React + strict TypeScript desktop client for Windows and Linux. Android is intentionally deferred. The runnable MVP is mock-first because the shared backend contract exposes only health checks and a minimal auth response; see `docs/coordination/client-contract-requests.md` for the exact integration gaps.

The deterministic workspace covers authentication and recovery states, profiles and relationships, direct/community messaging, uploads and recorded voice messages, voice/video rooms, device settings, source-selected screen sharing, themes, accessibility preferences, notifications, and resilient realtime state. Transport, native platform, media, and storage behavior stay behind typed adapters. Mock workflows are development/test evidence, not a claim that the corresponding backend endpoint is available.

## Process boundaries

- `src/main`: lifecycle, secure window policy, OS-protected session storage, validated IPC handlers, dialogs, notifications, external links, and screen-source discovery.
- `src/preload`: a bundled, frozen, typed API with named methods only. It does not expose `ipcRenderer`, Node, paths, or arbitrary invoke/send primitives.
- `src/renderer`: React UI with no Electron or Node imports.
- `src/shared`: transport-safe schemas and types shared by main/preload/renderer.
- Renderer services and portable domain/state modules are adapter-driven for later Android reuse.

The default build uses deterministic adapters. Set `VITE_MEDIA_ADAPTER=livekit` while building to select the production LiveKit/media-device adapter; a real join still requires CR-006 media-token support and a reachable LiveKit deployment.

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
docker create --name orbitchat-client-e2e orbitchat-client-e2e:local
docker start --attach orbitchat-client-e2e
```

No extra Linux capability, `--no-sandbox`, or `--privileged` mode is required. Do not mount X11/Wayland/PipeWire/PulseAudio sockets, `/dev/video*`, `/dev/snd`, USB, or the Docker socket. The image mounts nothing by default and uses deterministic native/media adapters.

## Packaging

`npm run dist:win` produces a signing-ready NSIS target on Windows. `npm run dist:linux` produces AppImage and deb targets on Linux. Publishing is disabled by command policy and no signing credentials are stored in the repository. Run `npm run icons` to deterministically regenerate the original placeholder icon set. See `docs/adr/001-packaging.md` for the electron-builder decision and `docs/PLATFORM_SUPPORT.md` for the exact executed support matrix, media limits, and AppImage sandbox caveat.

## Performance notes

Message and member lists are virtualized, settings/media code is route- or adapter-lazy, obsolete asynchronous work is cancelled, images use previews, and realtime replaces polling. The verified default renderer JavaScript totals 418.26 kB minified (134.09 kB gzip, excluding source maps), plus 56.45 kB CSS (10.95 kB gzip); its largest chunk is React at 231.99 kB (74.24 kB gzip). The workspace route is 23.05 kB, settings 17.40 kB, and call UI 13.74 kB, each loaded on demand. The optional LiveKit build adds one lazy 507.94 kB chunk (131.97 kB gzip) that is absent from the default mock-first build. Long-history virtualization and participant-grid behavior have automated coverage, but real-device profiling remains a dedicated-VM task.
