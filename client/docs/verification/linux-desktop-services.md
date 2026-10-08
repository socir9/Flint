# Linux desktop services

OrbitChat stores persistent sessions in the desktop's Secret Service keyring.
The Arch package depends on D-Bus and lists `gnome-keyring` as an optional provider.
Installing `libsecret` alone does not provide a keyring daemon or an unlocked
default collection. A compatible wallet can also provide the Secret Service API.

In a minimal Wayland session such as Niri, use the session's normal D-Bus and
keyring/PAM setup. OrbitChat must inherit that logged-in user's session bus.
Enable a Secret Service provider, create/select a default login keyring when
needed, and unlock it in the password manager. Account settings → Retry protected
storage retries saving the existing signed-in session. Restarting the server or
changing the transport/backend language does not create a local desktop keyring.

Failures retain session-only sign-in and do not create an unencrypted token file.
The UI explains known causes: missing session bus, missing Secret Service provider,
locked keyring, missing default collection, rejected unlock prompt, denied access,
duplicate entries, or unreadable entry. Unknown provider failures are reported as
unknown rather than guessed. Bounded local diagnostics record only static
`protected_storage_failure` operation/reason codes; provider error messages,
credential labels, endpoints, token contents and raw keyring bytes are excluded.

## Wayland file drops

The locked Slint 1.18.1/winit 0.30.13 Wayland backend does not forward native file
drops as `WindowEvent::DroppedFile`. The client therefore attaches a small
`wl_data_device` receiver to the existing winit display. It owns a separate queue
and protocol objects, while winit keeps ownership of socket reads and clipboard
selection. No X11 switch or second Wayland connection is used.

The receiver accepts `text/uri-list`, copy actions, and local `file:` URLs only.
Percent-encoded Unicode/spaces are decoded; directories are rejected by the
shared asynchronous upload path. URI metadata is bounded to 1 MiB and 256 paths;
these are control-message limits, not attachment byte-size limits. A drop is
discarded if account, conversation, channel permissions or modal context changes
before its metadata arrives. Transfers time out after 10 seconds instead of
blocking the UI. Clipboard data is never read by this receiver.

File managers exposing only a portal-specific file-transfer MIME type, without
`text/uri-list`, are not supported by this receiver; Attach file remains available.
Do not infer acceptance on every compositor/file manager from URI parser tests.

## Local acceptance boundary

Run the prepared Rust unit tests only in the task's final local test phase.
`network::vault::tests::isolated_secret_service_roundtrip` is intentionally ignored
unless explicitly selected with disposable Linux XDG directories, an owned D-Bus and
unlocked fixture keyring; set `ORBITCHAT_TEST_ISOLATED_KEYRING=1` there. Never bind
the host session bus or host display into the container.

The Wayland parser/context tests need no display. The native test uses an isolated
Unix-socket protocol fixture: an owner libwayland connection reads events while
the actual guest queue handles registry/seat/data-device offers, negotiates copy,
receives a real SCM_RIGHTS file descriptor and decodes its URI-list. It verifies
delivery, cancellation after an account switch, finish/destroy, and a still-usable
owner connection after guest cleanup. A physical Niri/file-manager test remains
separate evidence.

### 2026-10-08 local platform acceptance

Environment: owned `orbitchat-019-local` Arch container, native Rust 0.1.9 client
with default GPU/media features. No host display, session bus, audio or GPU access.

- `docker exec orbitchat-019-local cargo clippy --workspace --all-targets --locked -- -D warnings`: exit 0.
- `docker exec orbitchat-019-local cargo test --locked --bin orbitchat ptt_ui::wayland_drop::tests -- --nocapture`: exit 0, 3 passed (including native protocol/SCM_RIGHTS).
- `docker exec orbitchat-019-local cargo test --locked --lib network::vault::tests -- --nocapture`: exit 0, 2 passed, 1 fixture test intentionally ignored here.
- `docker exec orbitchat-019-local python3 /workspace/client/native/artifacts/file-linux-019/isolated-keyring.py`: exit 0; the ignored real Secret Service write/read/delete test explicitly ran and passed as UID 65534 under a fresh `dbus-run-session`, private XDG directories and a synthetic unlocked keyring.

Machine process records/logs: `client/native/artifacts/file-linux-019/platform-a1`,
`platform-a2`, and `platform-keyring-a1`. The first native protocol fixture failed
because its first server-allocated object ID skipped entries; the fixture now
starts at Wayland's `0xff000000`. That failed attempt is retained, not hidden.
Niri desktop/file-manager interaction and the operator's own keyring are NOT RUN.
Windows vault hardware integration is NOT RUN by these Linux checks. Hosted CI
was NOT USED FOR VALIDATION.
