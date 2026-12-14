# Issue #37 — installed-package native Wayland screen sharing

2026-09-26. Branch `feat/issues-37-41`. Continues the source-runtime work in
[issues-37-41.md](issues-37-41.md); nothing there was reimplemented.

## What was added

- `client/scripts/run-wayland-stack.mjs`: disposable Compose backend (PostgreSQL,
  Redis, MinIO, LiveKit, API) plus the existing Arch image; builds and installs the
  pacman package, detaches the build network and runs four fresh scenarios, then
  removes the container, volumes and network.
- `client/scripts/wayland-installed-share.mjs`: two installed `/usr/bin/orbitchat`
  instances on headless Sway (`xwayland disable`), native Wayland pointer/keyboard
  input only, no CDP, no fake-media flags, production permission handling.
- `client/src/main/package-share-probe.ts`: passive observer gated by packaged
  mode, Linux, root-owned container marker, CI and isolated-Wayland environment.
  It reports control coordinates, security booleans, error presence and video
  counters/hashes; it accepts no commands.
- `arch-wayland-smoke.sh --screen-share` failure modes: chooser rejection
  (`denied`), no ScreenCast backend (`backend`) and no PipeWire server (`pipewire`).
- Client CI Arch job runs the stack and uploads `arch-screen-share.json` plus the
  per-scenario summaries; `swaybg` added to the Arch image.

## Acceptance mapping (evidence from the 2026-09-26 run)

| Criterion | Evidence |
| --- | --- |
| Installed, native Wayland, XWayland disabled | `installedPackage`, `nativeWayland` (xdg_shell surface + Wayland protocol traffic), `xwayland: "disabled"` (no DISPLAY, no xwayland surfaces) |
| Real portal session from OrbitChat | xdg-desktop-portal → xdg-desktop-portal-wlr spawned the slurp chooser after the in-app Start sharing click |
| Source via PipeWire | new PipeWire video node in `pw-dump` during sharing |
| Real LiveKit/WebRTC publication; remote decoding of changing frames | second installed client: live remote track, decoded counters 8→14, 5 distinct frame hashes while the compositor background alternated |
| Clean stop | remote video removed, PipeWire capture node released, local track ended |
| Denied/cancelled safely | Escape in chooser, chooser rejection, missing backend, missing PipeWire: actionable error, no remote track, no leaked node; sandbox/contextIsolation on, nodeIntegration off |
| Documentation | `client/docs/ARCH_LINUX.md` (PipeWire, WirePlumber, xdg-desktop-portal, KDE/GNOME/wlr/Hyprland backends, portals.conf) |

## Test Evidence

| Command | Platform | Result |
| --- | --- | --- |
| `node client/scripts/run-wayland-stack.mjs` | Windows 11 host, Docker 29.8.0 Linux engine, Arch container, headless Sway/pixman | PASS (exit 0), normal/denied/backend/pipewire each exit 0 |
| `docker run ... orbit-wayland-12300:latest` (default `arch-lifecycle.sh`) | same | PASS (exit 0): install, native Wayland + X11 smoke, uninstall |
| `npm test` (client) | Windows, Node 24 | PASS 27 files / 166 tests |
| `npm run typecheck`, `npm run lint`, `npm run format:check` | Windows | PASS |
| `python client/scripts/sanitize-artifacts.test.py` | Windows, Python 3.13 | PASS 2 tests |

Artifacts: `client/artifacts/arch/installed-share/*` (git-ignored),
`artifacts/issue-37-rerun/stack-2.log`. CI results are recorded in the PR.

## Limitations

- Only the wlroots backend (Sway + xdg-desktop-portal-wlr) was executed. KDE,
  GNOME and Hyprland backends are documented, not run.
- Software rendering only; no physical GPU, camera or microphone.
- The wlroots chooser has no separate permission dialog; "denied" is the chooser
  returning no source, which uses the portal's cancel/deny response path.
