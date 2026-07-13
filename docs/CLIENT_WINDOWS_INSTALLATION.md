# Windows client installation

Artifact: `I:\orbi chat\dist\windows\OrbitChat-Setup-0.1.0-rc.0.exe`.

The current candidate is unsigned and must not be distributed. On a controlled Windows test VM,
verify the SHA-256 from `docs/RELEASE_REPORT.md`, run the NSIS installer, start OrbitChat, configure
the real API endpoint, then use the Start-menu uninstaller. SmartScreen is expected to warn until a
trusted Authenticode certificate and release signing process exist.

The 2026-07-13 validation used silent NSIS install/uninstall and a hidden packaged-process startup
on Windows 11 Pro. It did not display a GUI or test SmartScreen, shortcuts visually, auto-update,
or code signing. Real-device/media checks require the dedicated checklist and explicit permission.
