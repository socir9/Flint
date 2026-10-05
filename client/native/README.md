# OrbitChat Rust + Slint desktop client

Rust/Cargo is the canonical client runtime. HTTP/session state, WebSocket,
multimedia, UI controls and the native updater are Rust code with a Slint UI.
Windows ZIP and Arch pacman packages contain no Electron, React, Vite, Node,
browser media stack or application JavaScript.

Read [build and runtime guidance](docs/RUST_CLIENT.md),
[local runtime evidence](../docs/verification/rust-native-runtime.md),
[updater evidence](../docs/verification/rust-updater.md) and
[performance methodology/results](../docs/verification/rust-performance.md).

Use the existing local scripts; all build/test/package work in this PR is local.
Windows requires the local Rust/MSVC toolchain and prepared GStreamer SDK.
Linux acceptance uses the owned Arch Docker environment. Do not point verification
or benchmark commands at production services or physical devices.

```sh
cargo fmt --all -- --check
cargo check --workspace --locked
cargo test --workspace --locked
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo build --workspace --release --locked
```

On Windows, run Cargo through `scripts/native-cargo.ps1` to provide the native SDK
paths. `scripts/verify.py` runs the full native quality/UI/media matrix;
`scripts/package.py windows|arch` packages both the application and independent
updater helper. Canonical package/service acceptance is documented in the linked
reports. A default build has no configured production update feed or keys.

The obsolete Slint/TypeScript runtime, its npm manifest/dependencies and redundant
build/tests have been removed. The native theme/contrast development test remains
JavaScript tooling; it is not shipped in the client. Historical ignored artifacts,
compiled prototype output and node_modules have not been deleted.

Broader Electron/React **reference tests** remain outside this directory because
some required coverage has not yet transferred. The persisted-draft prototype
fixture was retained under `client/tests/fixtures/native-legacy-preferences.ts`
with an executed Vitest regression. It does not imply persistent Rust drafts.
See the [per-item coverage map](../docs/verification/rust-ci-legacy-map.md) for
precise retained requirements, physical acceptance limits and cleanup decisions.
