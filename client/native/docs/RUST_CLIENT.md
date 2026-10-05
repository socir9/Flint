# OrbitChat Rust + Slint client

Cargo compiles the supplied Slint UI and the complete native API, session,
WebSocket and multimedia runtime. The standalone executable requires no Node,
Electron, Chromium, HTML player or browser MediaRecorder. Native libraries used
by Rust are included/resolved by the Windows and Arch packages.

Use Rust 1.98 on Windows (verified) and the supported current Arch toolchain
(1.99 verified). The original React/Electron application runtime, packaging and test gates have
been retired after native coverage transfer. Shared generated contract types,
service/security tooling, historical golden images and compact explicitly
deferred behavior specifications remain. There is no Node client entry point.

## Build and verify

Linux prerequisites are in `packaging/Dockerfile.arch` and `packaging/PKGBUILD`.
Build in the owned Arch environment:

```sh
cargo build --release --locked
python scripts/verify.py
```

Windows uses existing MSVC tools plus official verified GStreamer library wheels:

```powershell
python scripts/prepare-gstreamer-windows.py --root ../../.tmp/native-deps --msvc 'C:/Program Files (x86)/Microsoft Visual Studio/2022/BuildTools/VC/Tools/MSVC/14.44.35207'
& scripts/native-cargo.ps1 -CargoArguments @('build','--release','--locked')
& scripts/native-cargo.ps1 -CommandArguments @('python','scripts/verify.py')
python scripts/package.py windows
python scripts/verify-windows-package.py
```

The MSVC example path must match the installed tool version. `ORBITCHAT_VC_REDIST`
selects the existing x64 Microsoft.VC143.CRT directory for packaging. No installer
is executed. Run the complete extracted package's `orbitchat.exe` on Windows, or
install the Arch pacman package and run `orbitchat-rust`.

GPU rendering uses FemtoVG/WGPU with Direct3D/Vulkan on Windows and Vulkan on Arch.
AMD/Intel drivers are supported by the compiled cross-vendor backends; hardware
proof is recorded separately. `--renderer software` is an explicit alternative.
`--gpu-probe OUTPUT.png amd|intel|cpu|any` renders an offscreen synthetic scene and
reports the actual adapter. CPU Vulkan is identified as software.

## Endpoints, sessions and media

Normal startup targets the existing hosted API, realtime, LiveKit and storage
origins. `ORBITCHAT_DEVELOPMENT=1` enables explicit HTTP/WS loopback development.
`ORBITCHAT_API_BASE_URL`, `ORBITCHAT_MEDIA_URL`, and `ORBITCHAT_STORAGE_URL` configure
exact origins. A custom API does not silently inherit production media/storage.
TLS verification, origin checks, cookie paths and backend permissions stay enabled.

Protected OS keyring/Secret Service stores refresh-cookie material. The short-lived
access token remains in memory. Unavailable protected storage is surfaced as
session-only login. Logout/expired refresh clears protected material, cancels
requests/media and prevents late results from restoring the account. Drafts are
bounded, account/conversation scoped and atomically persisted as local JSON.
They are plaintext at rest, including uniquely quarantined corruption backups;
OS account permissions and disk encryption provide local protection. Logout
hides drafts and re-login to the same account restores them. No draft content is
sent in typing events, logs or telemetry. Legacy user data is never imported.

An OS-held file lock rejects a second process for the same named profile/API
origin; a stale lock file does not block startup. Account preferences have
immutable save destinations. Session epochs and scoped commands reject stale
async/realtime/send/draft results and clear visible private avatar/media state.

Recording, file selection, microphone test, camera and screen sharing are user
triggered. Rust finalizes Ogg/Opus, hashes the actual file, uploads through the
backend prepare/storage/complete contract, waits for validation, and supports
progress/cancel/retry. Authorized image/video/audio playback uses native decoding
and actual engine state. Device choices and appearance/clock/sound/DND preferences
are saved by the Rust background writer. Wayland sharing uses the consent portal;
no system audio capture path is enabled.

## Headless acceptance

```sh
orbitchat --build-info
orbitchat --verify-ui
orbitchat --verify-media
orbitchat --snapshot artifacts/ui.png 1280 800 settings
orbitchat --verify-api artifacts/backend-test/owner.json
orbitchat --verify-live-ui artifacts/backend-test/owner.json
```

The final two commands require the explicitly owned disposable backend created by
`scripts/start-test-backend.py`. They register synthetic accounts and use real API,
MinIO and LiveKit. Windows Docker Desktop RTC testing used a local VM interface;
Linux acceptance joins the owned API network namespace and uses the bounded local
relays in `verify-backend-linux.py`. These are development fixtures, never production.
All automated media verification uses dummy ADM/test sources/fakesink and opens no
host GUI or physical device. Node is used only for developer theme/process evidence.

See [native runtime evidence](../../docs/verification/rust-native-runtime.md),
[media decisions](../../../docs/architecture/media-playback.md), and
[requirements](../../../docs/migration/requirements-map.md) for exact boundaries.
