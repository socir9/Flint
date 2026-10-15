# Flint desktop update: 0.2.25-16

Based on `socir9/OrbitChat` integration commit
`04217035cf6418a23f8af6999e6ab2d2c6232f84`. All tracked upstream files were
verified against their Git blob hashes before applying this update. The latest
seven upstream commits, including the settings sound-card layout fix and updater
compatibility changes, are included. No Android-specific files or server files were edited; no Android build is included.

## Install on Arch

Install the accompanying package with:

```sh
sudo pacman -U ./flint-chat-0.2.25-16-x86_64.pkg.tar.zst
```

Close Flint before installing. Existing profiles and backend endpoints are kept.
Sign in once with Remember me checked after upgrading from keyring storage.
Subsequent starts use the saved server session without requiring a desktop wallet.

## Changes and implementation

- `screenshare/src/network/local_vault.rs`: Linux AES-256-GCM session persistence,
  random per-profile/server key and write nonces, authenticated endpoint binding,
  atomic writes, 0700 directories, 0600 files, bounded reads, symlink/file checks.
- `screenshare/src/network/vault.rs`: selects the local store on Linux; retains
  Windows Credential Manager and the durable logout marker. The key is local to
  the same OS account, so encryption does not protect from malware running as it.
- `screenshare/src/backend.rs`, `src/login.rs`, `src/network/api.rs`: restore only
  server-validated sessions, surface persistence failures in the GUI, and never
  save passwords or access tokens in login preferences. Existing refresh,
  account isolation, session expiry, revocation and logout semantics remain.
- `screenshare/src/chat.rs`, `ui/chat.slint`, `ui/app.slint`: native Slint file
  drops, highlighted drop target, background file metadata loading, per-chat
  staged attachments and explicit Send; reject invalid/busy/unauthenticated
  drops. Preserve captions, deduplicate paths and cancel staging on session reset.
- `screenshare/src/capture.rs`, `src/notifications.rs`, `ui/app.slint`: permanently
  remove the desktop call notification preference and its Settings switch.
- Retained earlier local GUI fixes when integrating upstream: 24-hour timestamps,
  nickname before time on outgoing messages, extra descender space, smooth chat
  and settings scrolling, and an independent source-image sidebar preview.
- `screenshare/Cargo.toml` and lockfile: use the already-pinned Ring implementation
  for Linux encryption and remove Linux Secret Service dependencies.
- `screenshare/packaging/PKGBUILD*`: remove the GNOME Keyring optional dependency;
  keep package and updater identity compatibility. Package revision is 16.
- Focused tests cover encrypted session reopening/rotation/deletion/corruption,
  actual login UI restart/logout/unchecked behavior, and multiple-file staging.

## Reproduce the desktop build

This archive contains the full source, assets, icons, backend contracts and
existing build scripts. Preserve the current GUI design and layout when wiring
backend functionality. Do not replace it with a different UI.

With the existing native WebRTC SDK and Cargo dependencies available:

```sh
export DISABLE_TELEMETRY=1
export LK_CUSTOM_WEBRTC=/absolute/path/to/webrtc-sdk/linux-x64-release
export CARGO_TARGET_DIR=/absolute/path/to/persistent/cargo-target
bash screenshare/scripts/build-flint-arch.sh /absolute/path/to/new/output
```

See `screenshare/packaging/RELEASE.md` for signing and publishing requirements.
This local package is not a signed updater release and does not deploy the server.
Use `TEST-EVIDENCE.md` for the exact checks and limitations from this build.
