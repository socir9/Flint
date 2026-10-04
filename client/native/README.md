# OrbitChat native development client

**2026-10-04: Rust/Cargo is the active native entry point. API, protected sessions, WebSocket and multimedia have moved to Rust. Read [Rust client build and verification](docs/RUST_CLIENT.md) and [executed native runtime evidence](../docs/verification/rust-native-runtime.md). The TypeScript/Node instructions below are preserved historical reference; they do not describe the new executable. Physical-device, updater and broader parity/legacy-removal gates remain separate.**

Slint 1.18.1 with TypeScript in a single Node process. Electron remains the supported reference client. **This migration is not feature-complete and is not ready to replace Electron.**

The native presentation calls `NativeController`, which uses the existing API client, realtime implementation, models, workspace reducer, optimistic reconciliation, drafts, typing throttle and upload reducer. There is no hidden Chromium process or local HTTP/IPC bridge. Native LiveKit media loads only when joining a call.

## Build and run

Use Node 22.12–22.x. The parent client dependencies provide TypeScript and shared development dependencies; install those if absent, then:

```sh
cd client/native
npm ci
npm run typecheck
npm run build
npm start
```

Normal launch connects to the existing hosted API at `https://ghostdrive.zapto.org/api/v1/`. Set `NODE_ENV=development` explicitly to use the local backend at `http://127.0.0.1:8000/api/v1/`. `ORBITCHAT_API_BASE_URL` overrides the endpoint; normal launches require HTTPS. `ORBITCHAT_PUBLIC_CONNECT_ORIGINS_JSON` supplies the existing media allowlist configuration. No credentials are embedded and no mock fallback occurs on network failure.

The OS keyring stores session cookies. If protected storage is unavailable, login can remain in memory but persistence is unavailable. Drafts use a separate `orbitchat-native/preferences.json` under the platform data directory, overridable with `ORBITCHAT_NATIVE_DATA_DIR`; writes are batched for 300 ms and flushed on orderly shutdown. Electron storage is not altered or imported.

Linux file dialogs require `zenity`; the experimental Linux audio driver requires `pw-cat` and a working PipeWire session. Windows file dialogs use PowerShell's system file dialog, but have not been run on Windows. Native microphone/playback is currently Linux-only. Camera, screen capture and recordings are unfinished. Direct-call signaling is shared with Electron and fixture-tested; real two-account calls are unverified.

## Verification

```sh
npm test
npm run check:ui
npm run smoke -- /path/to/Xvfb
```

The smoke script requires Xvfb and ImageMagick's `import`. It creates its own display and never uses the host display or real microphone. It uses deterministic mock data, tests login/send and actual Slint composer keyboard input, creates a community/channel/invitation through presentation callbacks, captures `artifacts/native-smoke.png`, records a short idle sample, and checks shutdown. These are fixture tests, not live backend or media verification.

`ORBITCHAT_SMOKE_BACKEND` can select an installed renderer. The tested 1.18.1 Linux binary supports FemtoVG but **does not include the software renderer**: requesting it logs a fallback. The Slint development binary is deliberately not a dependency.

See [migration inspection, verification, and remaining gates](../docs/SLINT_MIGRATION.md) before using this client for real data or removing Electron.
