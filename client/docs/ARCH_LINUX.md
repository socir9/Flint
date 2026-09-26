# Standalone Arch package and Wayland

Build on x86_64 Arch with Node 22 and the lockfile: `npm ci --no-audit --no-fund`,
then `npm run dist:arch`. The isolated builder is `client/Dockerfile.arch` (build
from the repository root). The installed application bundles Electron 43.1.0;
end users need neither Node/npm nor Electron, Git, build tools or repository access.

The sole release package is `dist/arch/orbitchat_<package.json version>_x86_64.pkg.tar.zst`.
`SHA256SUMS.txt` accompanies it. In the download directory:

```sh
sha256sum -c SHA256SUMS.txt
sudo pacman -U ./orbitchat_0.1.0-rc.0_x86_64.pkg.tar.zst
pacman -Q orbitchat
orbitchat
sudo pacman -R orbitchat
```

The version above is an example; build and verification derive it from package.json.
Pacman's internal version is `0.1.0_rc.0-1` for this prerelease: FPM normalizes the
hyphen and supplies pkgrel 1. The download filename retains the application version.
Pinned electron-builder 26.15.3/FPM 1.17.0 produces actual zstd-compressed pacman
archives with `.PKGINFO` and compressed `.MTREE`; FPM does not generate `.BUILDINFO`.
An explicit FPM description override avoids the builder's Debian-style multiline
description in Arch metadata. FPM's Ruby requires build-only `libxcrypt-compat`.
AppImage, deb and Windows NSIS commands remain available. The package includes
the existing proprietary LICENSE and THIRD_PARTY_NOTICES. UNLICENSED is not an
open-source grant: public redistribution requires the copyright holder's written
permission. This task does not publish a release or change repository visibility.
The current configured homepage is `https://orbitchat.example`, a placeholder.

## Display selection

Electron 38+ defaults Ozone to auto and uses native Wayland when
`XDG_SESSION_TYPE=wayland`. OrbitChat relies on that behavior. For launchers that
only supply `WAYLAND_DISPLAY`, main supplies `ozone-platform=wayland` before
Electron readiness. Any explicit ozone-platform argument takes precedence.
Emergency compatibility fallback: `orbitchat --ozone-platform=x11` (X11, or
XWayland in a Wayland desktop). No deprecated Ozone environment variable is used.

Source: [Electron breaking changes](https://github.com/electron/electron/blob/main/docs/breaking-changes.md).

## Capture and portals

The renderer requests sources through typed preload IPC. NativeServices uses
Electron desktopCapturer, then retains a selection scoped to webContents for
30 seconds. The display-media handler validates the requesting renderer, main
frame and user gesture before resolving that selection. Electron's Wayland
capturer uses the desktop portal/PipeWire path; the LiveKit adapter publishes the
result through getDisplayMedia/WebRTC. No arbitrary X11 capture workaround or
permission bypass is introduced.

Install `pipewire`, `xdg-desktop-portal` and the backend for your compositor:
`xdg-desktop-portal-kde`, `xdg-desktop-portal-gnome`, or
`xdg-desktop-portal-hyprland`, for example. No desktop-specific portal backend is
a mandatory application dependency. A Secret Service implementation is needed
for OS-protected credential storage. These services are desktop setup, not
bundled replacements.

On native Wayland, source enumeration is deferred to the gesture-checked
display-media handler, so the compositor picker opens once per share action.
The startup smoke test does not start a portal; the installed screen-sharing
acceptance below does. Neither provides a camera, microphone or hardware GPU.

## Reproduction

```sh
docker build -f client/Dockerfile.arch -t orbitchat-arch:wayland .
docker run --name orbitchat-arch --init --shm-size=1g \
  --security-opt seccomp=client/scripts/chromium-seccomp.json orbitchat-arch:wayland
docker cp orbitchat-arch:/workspace/dist/arch/. dist/arch/
docker cp orbitchat-arch:/workspace/client/artifacts/arch/. client/artifacts/arch/
docker rm orbitchat-arch
```

No host display, sound, device or Docker socket is mounted. The test uses an
unprivileged application, the existing Chromium seccomp profile and the packaged
sandbox. Sway runs on a headless software output with XWayland disabled. Evidence
requires real Wayland protocol objects plus an xdg_shell window in the compositor
tree; environment variables alone cannot pass it. X11 is tested separately under
Xvfb. Raw Wayland protocol logs and temporary profiles are deleted after testing.
The virtual pointer uses the compositor protocol, and wtype provides a virtual
keyboard with time for Chromium to process its keymap. A read-only observer runs
only in the existing marked, packaged input-test mode: it reports booleans for
the exact synthetic text, validation state and registration form. It adds no IPC,
remote debugging, page mutations or permissions. Tests assert those outcomes,
compositor window dimensions and clean window closure. Test images use software
rendering; this is not hardware-GPU evidence.

## Screen sharing through the Wayland portal

Install and run PipeWire, a session manager such as WirePlumber, a session D-Bus,
xdg-desktop-portal, and the portal backend for your desktop. KDE uses
xdg-desktop-portal-kde; GNOME uses xdg-desktop-portal-gnome; Sway/wlroots uses
xdg-desktop-portal-wlr; Hyprland uses xdg-desktop-portal-hyprland. Backend selection
belongs to the desktop's portals.conf and XDG_CURRENT_DESKTOP configuration,
not to OrbitChat. Some backends require a source chooser such as slurp.

In a call, select Share Screen, then Choose in system screen picker. OrbitChat
opens the actual portal only after the final share action. The portal chooses
the allowed source; OrbitChat never enumerates arbitrary Wayland windows.
System audio is unavailable on this path. Cancellation or missing PipeWire/portal
services leaves sharing inactive and displays an error. Stop sharing ends the
LiveKit screen publication and its capture track.

Native Wayland evidence must include an installed package's xdg_shell surface
and actual Wayland protocol traffic with XWayland disabled, the portal/PipeWire
session, and changing decoded frames at another participant. Existing startup
smoke results alone do not verify screen sharing. Physical GPU, camera and
microphone checks remain separate. See the issues-37-41 evidence report for
executed checks and remaining limits.

Electron's documented PipeWire behavior returns the one portal-selected source:
https://github.com/electron/electron/blob/main/docs/api/desktop-capturer.md

### Reproducing installed-package screen sharing

Run from the repository root:

```sh
node client/scripts/run-wayland-stack.mjs
```

This extends the existing Arch image and test Compose services. It builds and
installs the Arch package, disconnects the build network, and runs two installed
instances on the isolated test network. The Sway session disables XWayland.
Native Wayland pointer/keyboard input logs in, joins the room and selects the
actual portal source. A changing compositor background is captured through
PipeWire and LiveKit; the receiving installed client records decoded-frame
counters and bounded frame hashes. Stop checks both clients and PipeWire cleanup.

The installed test uses production permission handling, no fake-media flags and
no remote debugging. Its passive observation helper is gated by packaged mode,
Linux, the container marker, CI, explicit test configuration and the isolated
Wayland session. It exposes only fixed control coordinates, security booleans,
error presence and video counters/hashes; it accepts no commands and reads no
credentials, message text or user profile data.

Fresh sessions also check chooser rejection (the backend chooser exits without
a source), no configured ScreenCast backend, and an absent PipeWire server.
These are real service failures; wlroots chooser rejection uses the portal's
cancel/deny failure path. They are not proof of a separate desktop policy dialog.

Artifacts and child-process manifests are under
`client/artifacts/arch/installed-share/{normal,denied,backend,pipewire}`.
The existing Client CI Arch job executes this command and uploads the results.
The optional `ORBITCHAT_WAYLAND_UNPACKAGED_TEST=1` retains the earlier source
runtime integration probe; it does not replace installed-package acceptance.

To run one scenario in an already prepared Arch container, build with
`VITE_SERVICE_MODE=real` and
`VITE_API_BASE_URL=http://127.0.0.1:18000/api/v1/`, install the package and run:

```sh
ORBITCHAT_PORTAL_FAILURE=pipewire timeout 210s dbus-run-session -- bash scripts/arch-wayland-smoke.sh --screen-share
```

Omit ORBITCHAT_PORTAL_FAILURE for the start/frames/stop/cancel flow. The shared
helper expects api-test, minio-test and livekit-test DNS names; the tracked
wayland-test.compose.yaml provides public URL overrides and loopback proxies use
a short-lived certificate pinned by its public-key fingerprint.
Physical GPU/camera/microphone and other compositor backends remain separate
coverage; see docs/coordination/issue-37-completion.md for exact executed results.
