# OrbitChat Rust + Slint migration

Rust compiles the supplied Slint 1.18.1 UI in this directory. TypeScript sources
remain as the preserved migration reference. Cargo-built binaries have no Node,
React or Electron runtime dependency.

This first checkpoint implements neutral dark/light/navy themes, persistent
preferences, 24h/12h formatting, composer/modal keyboard behavior, native GPU and
software rendering, and Windows/Arch packages. Authentication, realtime, media
and updater logic have not yet moved from the reference to Rust. These binaries
do not replace the functional Electron client. Product requirements remain in
the [plan](../../../docs/migration/slint-rust-plan.md).

## Build and verification

Use Rust 1.98.0 (crate minimum: 1.92). From `client/native`:

```sh
cargo build --release --locked
python scripts/verify.py
```

Node runs a development-only theme contrast test and the process-evidence
wrapper. It is not shipped with the application. Ordinary launch uses Winit +
FemtoVG/WGPU; `--renderer software` explicitly selects software rendering.
Windows supports Direct3D/Vulkan drivers; Arch uses `vulkan-radeon` (AMD) or
`vulkan-intel` (Intel). No NVIDIA-specific runtime is required. Hardware video
encoding is a separate capability and is not implemented by this checkpoint.

Autonomous verification never opens a visible host window:

```sh
target/release/orbitchat --verify-ui
target/release/orbitchat --snapshot artifacts/ui.png 1280 800 settings
target/release/orbitchat --gpu-probe artifacts/gpu.png amd
target/release/orbitchat --build-info
```

On Windows the binary is `orbitchat.exe`. GPU probes accept `amd`, `intel`, `cpu`
or `any`. Missing requested adapters exit nonzero, and CPU Vulkan is identified
as software. The probe renders synthetic fixtures through the actual Slint
renderer and checks pixel color encoding. It does not capture the desktop.

## Preferences and packaging

Only non-secret appearance preferences are saved to `preferences-rust.json` in
the OS-specific `orbitchat-native` data directory. Atomic writes run on a bounded
background worker, drained at shutdown. Malformed or oversized existing files
are reported and preserved until an explicit choice is saved. Existing
TypeScript drafts/storage are not overwritten.

`python scripts/package.py windows` creates a portable zip with the executable,
project license and dependency-license inventory. The Arch workflow runs
`scripts/verify-arch.sh` to create a genuine pacman package with exact SHA-256
inputs, install it, exercise the installed binary offscreen and uninstall it in
the isolated container. Package/executable name `orbitchat-rust` avoids replacing
an existing `orbitchat` package. The actual `AboutSlint` attribution widget is
accessible through Appearance and preferences → About OrbitChat.

See [verification](../../docs/verification/slint-rust-migration.md) for executed
commands, original failures, inspected images, platform limitations and CI.
