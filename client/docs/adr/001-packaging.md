# ADR 001: Electron packaging tool

- Status: accepted
- Date: 2026-07-13
- Owners: desktop client

## Context

OrbitChat must produce signed-ready Windows installers and Linux AppImage/deb artifacts without publishing or embedding signing credentials. Packaging must remain scriptable in headless CI and must include deterministic artifact names, desktop metadata, icons, uninstall support, and smoke-testable unpacked output.

## Options considered

### Electron Forge

Forge is an established Electron project generator and packaging pipeline. Its maintained makers cover common platform outputs, but the required AppImage plus deb combination would add another maker/integration path and another packaging surface to test.

### electron-builder

electron-builder directly supports Windows NSIS, Linux AppImage and deb targets; target/platform artifact naming; Linux desktop-entry/icon configuration; signing hooks; unpacked directory output; and a `publish: never` policy. This is the smallest packaging surface matching the product requirements.

## Decision

Use electron-builder `26.15.3`, pinned in the lockfile. Keep packaging configuration in `client/electron-builder.yml`, keep publishing disabled, and provide unsigned/signed-ready configuration without credentials. Pin the modern static AppImage toolset to `1.0.3`; it removes the legacy FUSE2 dependency and detects whether the host supports Chromium's sandbox instead of unconditionally launching with `--no-sandbox`. Windows and Linux targets run only in their matching CI environments; Windows GUI/media testing remains separate from packaging.

## Security and operational consequences

- Only local compiled files and declared resources enter packages.
- No updater or publisher is enabled in the MVP.
- Signing configuration comes from CI environment/secrets later and is never committed.
- Checksums are generated after builds.
- Linux distribution support is limited to explicitly tested CI/container environments.
- AppImage sandbox capability still depends on the target kernel's unprivileged-user-namespace support and must be reported as unavailable when the runtime cannot create its sandbox.
- Tool upgrades require package smoke tests and a review of electron-builder release/security notes.

## Evidence

- Electron security and packaging guidance: https://www.electronjs.org/docs/latest/tutorial/security and https://www.electronjs.org/docs/latest/tutorial/tutorial-packaging
- electron-builder configuration and target docs: https://www.electron.build/configuration.html, https://www.electron.build/linux.html, https://www.electron.build/nsis.html, https://www.electron.build/appimage.html (including the `1.0.3` static toolset and sandbox-detection guidance)
- Context7 source selection: official/high-reputation `/electron/electron` and `/electron-userland/electron-builder`, queried 2026-07-13.
