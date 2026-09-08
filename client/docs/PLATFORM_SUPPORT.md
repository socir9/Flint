# Desktop platform and media support

This file distinguishes executed evidence from configuration and intended behavior. A successful synthetic test validates OrbitChat's application path; it does not validate every compositor, display driver, camera, microphone, or audio stack.

## Executed environments

| Area                | Executed evidence                                                                        | Status and boundary                                                                                                                                                                                                          |
| ------------------- | ---------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Windows x64 package | Windows 11 host, Electron 43.1.0, electron-builder 26.15.3                               | Unsigned NSIS installer and unpacked app built and structurally inspected. No GUI or real media was launched.                                                                                                                |
| Linux Electron E2E  | Digest-pinned Node 22.23.1 on Debian 13, non-root user, D-Bus session, Xvfb 1920×1080×24 | Hidden Electron startup, sandbox/security preferences, narrow preload API, fake native adapters, call controls, clean shutdown, and synthetic screen-share color path passed. No additional container capability was needed. |
| Linux packages      | Same Debian 12 container                                                                 | AppImage and deb built, extracted/inspected, and checksummed. The packages were not launched on a physical Linux desktop.                                                                                                    |
| Renderer workflows  | Headless Playwright Chromium on the Windows host                                         | Mock registration/login, relationships, direct/community navigation, messaging, settings, deterministic media controls, reduced motion, contrast, text scaling, and 720px navigation passed.                                 |

The GitHub workflow targets Ubuntu 24.04 for quality, renderer E2E, container E2E, and Linux
packaging plus Windows Server 2022 for packaging. It runs in the private repository; exact
candidate run IDs and results belong in the release report rather than being inferred here.

## Display capture and system audio

- The main process presents an allowlisted screen/window selection through a narrow preload method. A selection expires after 30 seconds and must match the trusted requesting frame plus a user gesture before `getDisplayMedia` is fulfilled.
- The deterministic Linux E2E source contains red, green, blue, white, black, gray, and gradient regions. Source and receiving screenshots were dimension-checked and region-compared with explicit tolerances; the final test passed without blank output, obvious channel swaps, or grayscale conversion.
- Windows loopback audio is offered only when the user requests it and Electron returns an audio track. This path is implemented but was not executed with Windows system audio, so it is not claimed as verified.
- Linux system audio is deliberately reported unavailable in the MVP. Screen video continues as a video-only fallback, and the UI never labels audio active without a published audio track.

## X11, Wayland, and PipeWire

- X11 evidence is limited to a private Xvfb display used by deterministic tests. No host X11 socket or real monitor was mounted or captured.
- Wayland has not been executed. The container mounts no Wayland socket. Real Wayland capture commonly depends on desktop-portal/PipeWire integration and distribution/compositor policy; support must be verified on each target environment before it is claimed.
- PipeWire and PulseAudio have not been executed. Their sockets and `/dev/snd` are intentionally absent from E2E. Linux system-audio sharing therefore remains disabled.
- No real camera, microphone, `/dev/video*`, USB device, notification, native dialog, or host desktop was accessed by automated tests.

## Packaging limits

- The AppImage uses the pinned static `appimage` toolset `1.0.3`, so it has no legacy FUSE2 runtime dependency and does not place an unconditional `--no-sandbox` argument in its desktop entry.
- Chromium sandbox availability still depends on the target kernel allowing the necessary user namespaces. OrbitChat does not silently disable the sandbox; incompatible environments are unsupported until tested and documented.
- The deb metadata targets amd64 and installs the ASAR beneath `/opt/OrbitChat`. Only the exact Debian container build has been inspected; broad Linux distribution support is not claimed.
- Normal CI and development output remains unsigned. Release signing accepts only `main` or a
  protected `v*` tag and uses credentials scoped to the reviewer-gated `release-signing` GitHub
  Environment. Its credential-bearing jobs verify the originating run metadata and SHA-256, do not
  check out the repository, and invoke only Windows SDK SignTool after credentials become available.
  Both the installed `OrbitChat.exe` and the outer NSIS installer are signed and verified.
  No certificate or password belongs in repository scripts or repository-level secrets. Installer
  reputation and Windows GUI/media validation still require a qualified certificate and VM.
