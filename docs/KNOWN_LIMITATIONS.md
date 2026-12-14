> Historical backend/shared report. Previous client references are retired;
> see [replacement integration](NEW_CLIENT.md). No acceptance of a new client is established here.

# Known limitations

Status: 2026-07-13, integration release-readiness candidate.

## Release blockers

- Docker Scout reports 0 critical/2 high Alpine SQLite findings in the production API and 1
  critical/2 high Debian Perl findings in the build-only client E2E image. All five remaining
  findings currently report no fixed distro package; none is waived.
- The project is licensed under AGPL-3.0, matching the pinned MinIO server/client (AGPL-3.0). Redis 8
  (RSALv2/SSPLv1/AGPLv3 choice) still needs a documented license choice, replacement, or commercial
  terms, and the remaining third-party obligations need a compliance record. See
  `THIRD_PARTY_NOTICES.md` and `LICENSING_ARCHITECTURE.md`.
- Development Windows installers are unsigned. A reviewer-gated, trusted-ref release signing path
  is implemented, but no production certificate or SmartScreen reputation exists and the signed
  path has not run.
- Normal sandboxed AppImage/deb launch was not verified in a representative Ubuntu VM. Hidden
  Electron E2E passes in the pinned container with its configured Chromium sandbox, but that does
  not validate the packaged app on target X11/Wayland kernels, portals, keyrings, or desktop menus.
- No real camera, microphone, desktop, system audio, notifications, screen reader, or physical
  device was accessed. All automated media is fake/synthetic.
- Performance lacks reference-VM startup/FPS/long-session/active-memory and media latency data.

## Product and operations

- Automated integration covers two users through real HTTP/realtime v1 messaging, a
  direct-conversation primary flow, refresh persistence, actual MinIO upload completion, and
  logout. It does not cover a service restart, every UI acceptance item, or a real two-party media
  track.
- LiveKit authorization is fully backend-tested and client adapters are unit-tested, but no real
  two-participant SFU track was published/received in this environment.
- Linux system-audio screen sharing is unsupported and must remain video-only. Windows system audio
  is implemented but unverified.
- Production needs operator-provided TLS/DNS/reverse proxy, ClamAV, routable LiveKit UDP/TURN,
  monitoring, backups, retention scheduling, and secret management. Root Compose is a loopback
  development/production-like stack, not an Internet-ready deployment.
- No default production seed is shipped. Tests create isolated accounts dynamically.
- The renderer has a 507.94 kB minified lazy LiveKit chunk and Vite emits a chunk-size warning.

Troubleshooting commands and supported startup paths are in `SERVER_INSTALLATION.md`,
`CLIENT_WINDOWS_INSTALLATION.md`, and `CLIENT_LINUX_INSTALLATION.md`.
