# Known limitations

Status: 2026-07-13, source checkpoint `169786b`.

## Release blockers

- Docker Scout reports 1 critical/2 high findings in the production API and 1 critical/17 high in
  the build-only client test image. `CVE-2026-12087` has no fixed Debian Perl version reported.
- The proprietary OrbitChat license is declared, but the pinned MinIO server/client (AGPL-3.0) and
  Redis 8 (RSALv2/SSPLv1/AGPLv3 choice) still require documented legal approval, replacement, or a
  commercial license before a proprietary release. See `THIRD_PARTY_NOTICES.md`.
- The Windows installer is unsigned. No code-signing certificate or SmartScreen reputation exists.
- There is no Git remote, PR, or remote CI state, so required hosted Windows/Linux gates are absent.
- Normal sandboxed Ubuntu package launch was not verified in a VM. Docker Desktop blocked nested
  Chromium namespaces; only the explicitly `--no-sandbox` container smoke passed.
- No real camera, microphone, desktop, system audio, notifications, screen reader, or physical
  device was accessed. All automated media is fake/synthetic.
- Performance lacks reference-VM startup/FPS/long-session/active-memory and media latency data.

## Product and operations

- Automated integration covers real HTTP, realtime v1 messaging, a direct-conversation primary
  flow, refresh persistence, actual MinIO upload completion, restart recovery, and logout. It does
  not cover every UI acceptance item listed in the product requirements.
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
