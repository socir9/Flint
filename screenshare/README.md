# Flint

Flint 0.2.25 connects the supplied Rust/Slint desktop UI to the existing
OrbitChat backend. Production startup uses real authentication/chat adapters;
demo adapters are confined to explicit headless examples.

Implemented: registration/login/remembered sessions using native session
storage, account isolation, profile display names, friends/DMs, realtime
history/presence/read state, send/retry/discard/edit/delete, streamed attachments,
call signaling and native LiveKit transport, explicit video capture and signed
updates. Downloads are requested explicitly and length/SHA256 verified before
the save dialog. Login preferences contain no password or session credential.

On Linux, Remember me uses Flint's built-in encrypted session store; no GNOME
Keyring, Secret Service, or wallet is needed. Only the server-issued refresh
session is saved, never the password. Data lives under the existing app profile
(`$XDG_CONFIG_HOME/screenshare/sessions`, or `~/.config/screenshare/sessions`).
The session and its random encryption key are owner-only files (0600) in private
directories (0700), separated per server. This protects against other OS users,
not software already running as your user. Windows retains its native store.

A first sign-in is needed when upgrading from keyring-based storage. With Remember
me checked, later starts validate/refresh the saved session with the server.
Logout, session expiry/revocation, and signing in with Remember me unchecked
prevent automatic restoration. Network failures keep the saved session so a later
start can retry. Storage failures show an in-app warning instead of silently
pretending the session was saved.

Drop one or more local files onto an open chat to attach them. Flint displays a
drop hint and stages previews in that conversation's draft; press Send to upload.
Folders and unavailable files are rejected, duplicate paths are ignored, and
dropping during login, editing, or an active send is disabled. Resetting the
session cancels pending attachment staging. The desktop call notification switch
is deliberately absent from Settings.

Default API: `https://ghostdrive.zapto.org/api/v1/`. Configurable audited endpoints
are defined in `src/network/endpoints.rs`; never distribute server secrets.

From the repository root:

```sh
cargo test --workspace --locked --manifest-path screenshare/Cargo.toml --all-targets
cargo build --workspace --locked --release --manifest-path screenshare/Cargo.toml
```

Windows needs MSVC/C++ tooling and static CRT (root `.cargo/config.toml`). Linux
needs Clang 21 or newer for the pinned native WebRTC SDK, pkg-config, D-Bus,
GLib, Fontconfig, XKB, X11, ALSA, OpenSSL and Qt6 Widgets development libraries. FFmpeg is
also required for synthetic media tests and sound-file validation. Media tools
are bundled on Windows and provided by the Arch FFmpeg dependency. Linux selects the Slint Qt backend for native Wayland/X11 file drops and needs
the Qt6 Wayland runtime plugin. Windows keeps Winit. Run the native drop regression
with `QT_QPA_PLATFORM=offscreen cargo test --manifest-path screenshare/Cargo.toml
--test native_file_drop -- --ignored` (as one shell command).

See [backend acceptance](tests/BACKEND_LIVE.md),
[release procedure](packaging/RELEASE.md) and
[integration evidence](../docs/verification/screenshare-integration-2026-10-10.md).
`--build-info`, `--verify-ui`, `--verify-media` probes access no host GUI/devices.

Windows/X11 source selectors and SDK microphone device IDs are retained.
Outgoing H.264/HEVC/AV1 selection is checked against sender/receiver capabilities;
the currently pinned runtime supports H.264 and AV1 and falls back to H.264 for
HEVC. Linux shares one monitor by default. Choose All monitors to combine outputs.
On Wayland, Flint paces wlr-screencopy requests per output at the stream rate.
With a compatible GPU and compositor, Flint uses a linear DMA-BUF and reads
the pixels on a capture worker. It falls back to shared memory if GPU buffers
are unavailable or fail. Linux builds require GBM (libgbm-dev on Ubuntu).
FFmpeg limits the combined stream to the selected rate even when monitors
have different refresh rates. Flint does not change display modes.
Rotated outputs and unsupported buffer layouts fall back to wf-recorder.
A complete capture frame is required before publishing. Physical
media acceptance is NOT RUN. Communities, links, blocks,
recovery, avatar upload, account deletion and voice recordings are absent from
this supplied UI; their backend contracts remain available.

Arch uses package `flint-chat`, command `flint` and the Flint menu entry.
The official Arch `flint` numerical library remains independent. Compatibility
executables/profile/vault identities are retained for existing installed updaters.
Windows keeps its legacy signed executable and feed archive identities. Windows also supplies a byte-identical
signed `Flint.exe` and compatibility `ScreenShare.exe`; UI/desktop branding is Flint. Existing accounts, the OS-vault identity and the `screenshare/` preference
directory are retained.

### Installing on Arch Linux

Use the native `flint-chat-<version>-<revision>-x86_64.pkg.tar.zst` package:

```sh
sudo pacman -U ./flint-chat-0.2.25-17-x86_64.pkg.tar.zst
```

`Flint-<version>-linux-x86_64.tar.gz` is a runtime bundle, **not** a pacman
package: it has no `.PKGINFO`. Renaming it will not fix “missing package
metadata”. Distribution must supply the separate package produced by
`scripts/package-arch.py`; do not replace the signed updater feed with the bundle.

The Windows installer registers **Flint** in Installed Apps and creates a Flint
Start menu shortcut. Existing verified Inno registrations migrate their display
name when update metadata is reconciled. Arch's application-menu entry is Flint
and includes search keywords. Android's existing `dev.flint` 0.2.2 APK already has
the Flint launcher label and connects to the same production API above.

Flint adds the supplied logo, searchable Unicode emoji with tones/recents,
shortcodes and cursor-aware insertion, editing focus/selection, independent
App volume and percentage sliders. All chat timestamps use `HH:MM`. Picker and
emoji-only messages render the supplied artwork as cached SVG images; mixed
text and the composer use the outline fallback with ordinary text spacing.
Playback volume commits on release
to avoid restarting video decoders throughout a drag.

Efficient local checks reuse an explicit target directory and disable debug
symbols/incremental copies before Cargo starts:

```sh
python screenshare/scripts/headless-checks.py --target-dir <existing-target> --evidence-dir screenshare/artifacts/flint-ui-evidence workspace -- cargo test --offline --locked --workspace --manifest-path screenshare/Cargo.toml --lib --bins --tests --features synthetic-media-tests
```

Release/LTO is reserved for shipped binaries. Headless previews render in memory
and write snapshots only with `--snapshots <owned-directory>`; raw PPMs can then
be compressed to PNG. Native preview flags are removed and SDL uses dummy
drivers. Physical microphone checks are excluded from this headless command.
No caches, prior logs, release packages or other worktrees are cleaned.
See [Flint evidence](../docs/verification/flint-ui-2026-10-11.md).

For a small updater repair, keep the focused test in the normal profile:

```sh
python screenshare/scripts/task-report.py start screenshare/artifacts/task-evidence
python screenshare/scripts/headless-checks.py --target-dir <persistent-target> --evidence-dir screenshare/artifacts/task-evidence updater-regression -- cargo test --offline --locked --manifest-path screenshare/Cargo.toml -p orbitchat-update --lib linux_launcher_alias_identity_regression
python screenshare/scripts/task-report.py report screenshare/artifacts/task-evidence --output screenshare/artifacts/task-report.md
```

Use a new step name for a rerun: previous FAIL/PASS receipts are never overwritten.
The runner reports progress every 30 seconds, separates cache-lock wait from child
time, and preserves Cargo's per-package timing HTML beside the receipt. Release
test flags require an explicit `--release-test-reason`; this is for regressions
that actually depend on optimization, not ordinary unit tests. The report unions
overlapping durations and generates the PR Test Evidence block automatically.
Review/add task-specific limitations; missing platform receipts stay NOT RUN.
The local runner needs Python only (no Node.js in the Arch build image). Linux
receipts also include cgroup CPU limits/throttling when available; these are
container-wide counters, not per-process attribution. Hosted CI continues to use
its separate machine-evidence wrapper. See [measured bottlenecks](docs/TASK_PERFORMANCE.md).

Android client: [build, privacy and limits](android/README.md). The 0.2.2 GUI also includes the supplied custom palette editor.
