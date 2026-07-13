# Known limitations

Status: 2026-07-13. These limitations block release unless explicitly classified otherwise in a
later reviewed checkpoint.

## Release blockers

- Client M1-M5 is mock-first and is not merged into `integration`. Default services use
  `DeterministicMockClient`; there is no production REST service composition.
- The candidate realtime client sends `type`-based in-band auth/resume/ping/typing/ack frames.
  Backend realtime v1 requires bearer authentication during the HTTP upgrade, `?after=N`, and
  `op`-based commands. Browser `WebSocket` cannot add the required Authorization header.
- `client/src/renderer/generated/contract.ts` is a hand-written permissive subset, not generated
  OpenAPI 0.7.0/realtime v1 output. Auth identity, outgoing-request cancellation, uploads, media
  tokens, event payloads, errors, close codes, and resync behavior are not jointly proven.
- The integration workflow intentionally reports two-user, migration, LiveKit, and Electron E2E
  gates as pending. No remote CI result exists because this repository has no configured remote.
- Clean Compose lacks the required deterministic seed job, integrated client runner,
  Electron/Xvfb runner, ClamAV worker, and scheduled cleanup worker.
- Docker Scout reports unresolved critical/high findings in both reviewed application images. See
  `docs/SECURITY_REVIEW.md`.
- The Windows package is unsigned and was not built/smoke-tested on a hosted runner or dedicated
  VM. Linux packages were built in Debian 12 and structurally inspected, not tested on Ubuntu 24.04.

## Media and platform limits

- No real camera, microphone, desktop capture, system audio, notifications, dialogs, or physical
  media device was accessed. All automated media evidence is synthetic.
- LiveKit token issuance passed backend tests and the client adapter passed unit tests, but a real
  two-client LiveKit room/track session was not executed.
- Color bars passed synthetic source/received checks. This does not validate physical compositor,
  driver, codec, Wayland, PipeWire, or Windows capture behavior.
- Linux system audio is unsupported in the reviewed path; screen sharing truthfully falls back to
  video-only. Windows loopback/system audio is implemented but unverified.
- AppImage runtime sandbox support depends on the target kernel's user-namespace configuration.
- The installer, Start-menu entry, uninstaller, updater, and package startup were not exercised.

## Quality limits

- Accessibility automation and keyboard flows passed on the client candidate. No real screen
  reader, OS high-contrast environment, 200% text scaling, or physical-device media accessibility
  review was performed.
- Bundle sizes were measured and structural performance safeguards were inspected. Cold startup,
  frame rate, latency, memory growth, long-session behavior, and main-process responsiveness were
  not measured on reference hardware.
- Dependency-manager audits reported no known Python/npm vulnerabilities, but container scanning
  is red and no complete license approval has occurred. `LICENSE-NOTICE.md` still records that the
  project license is pending.
- The limited Git history secret-pattern scan found no candidate files, but Gitleaks or an
  equivalent reviewed dedicated scanner was unavailable.

## Operational limits and troubleshooting

- Upload scanning uses validated state transitions and test doubles; production ClamAV integration
  and operational scheduling remain deployment work.
- Production requires TLS, public networking, TURN configuration, secret management, durable
  retention/cleanup scheduling, backups, and monitoring.
- If the API is healthy but backend tests fail around outbox rows, do not run the API publisher
  concurrently with tests that assert unpublished outbox state. Recreate only the disposable test
  project and volumes, then use health checks instead of sleeps.
- If MinIO tests cannot resolve `minio:9000`, verify the isolated fixture network alias before
  rerunning. Do not point tests at a development bucket or database.
- If Electron reports fail in CI, preserve the Playwright report, screenshot, trace on failure,
  and main-process log. Keep `PLAYWRIGHT_HTML_OPEN=never`; never open a host GUI to diagnose it.

