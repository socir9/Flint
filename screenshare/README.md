# ScreenShare

ScreenShare 0.2.0 connects the supplied Rust/Slint desktop UI to the existing
OrbitChat backend. Production startup uses real authentication/chat adapters;
demo adapters are confined to explicit headless examples.

Implemented: registration/login/remembered sessions using the OS credential
vault, account isolation, profile display names, friends/DMs, realtime
history/presence/read state, send/retry/discard/edit/delete, streamed attachments,
call signaling and native LiveKit transport, explicit video capture and signed
updates. Downloads are requested explicitly and length/SHA256 verified before
the save dialog. Login preferences contain no password or session credential.

Default API: `https://ghostdrive.zapto.org/api/v1/`. Configurable audited endpoints
are defined in `src/network/endpoints.rs`; never distribute server secrets.

From the repository root:

```sh
cargo test --workspace --locked --manifest-path screenshare/Cargo.toml --all-targets
cargo build --workspace --locked --release --manifest-path screenshare/Cargo.toml
```

Windows needs MSVC/C++ tooling and static CRT (root `.cargo/config.toml`). Linux
needs Clang 21 or newer for the pinned native WebRTC SDK, pkg-config, D-Bus,
GLib, Fontconfig, XKB, X11, ALSA and OpenSSL development libraries. FFmpeg is
also required for synthetic media tests and sound-file validation. Media tools
are bundled on Windows and provided by the Arch FFmpeg dependency. Slint uses
winit/software, without Qt.

See [backend acceptance](tests/BACKEND_LIVE.md),
[release procedure](packaging/RELEASE.md) and
[integration evidence](../docs/verification/screenshare-integration-2026-10-10.md).
`--build-info`, `--verify-ui`, `--verify-media` probes access no host GUI/devices.

Capture supports the entire desktop on Windows/X11. Individual monitors are
unavailable; microphone uses the OS default. Wayland portal capture, system audio,
simultaneous camera/screen and advanced device/codec/receive-gain controls remain
incomplete. Physical media acceptance is NOT RUN. Communities, links, blocks,
recovery, avatar upload, account deletion and voice recordings are absent from
this supplied UI; their backend contracts remain available.

Legacy `orbitchat.exe`, `orbitchat-rust`, pacman and feed archive identities are
retained for installed signed updaters. Windows also supplies a byte-identical
signed `ScreenShare.exe`; UI/desktop branding is ScreenShare. Existing accounts
remain on the backend; a fresh login may be needed in the new local profile.
