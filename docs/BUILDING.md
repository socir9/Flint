# Building OrbitChat

The shipped desktop application is Rust/Slint. Node/Python are development tools,
not runtime dependencies. Electron/NSIS/AppImage/deb commands are retired.

## Backend and contracts

```sh
npm ci --prefix client --ignore-scripts --no-audit --no-fund
npm run contracts:install --prefix client
node client/scripts/generate-contracts.mjs --check
docker build -f server/Dockerfile -t orbitchat-api:local server
```

Use pinned locks and Docker layer caching. A deliberately clean image rebuild is
separate release/security validation, not a prerequisite for every test run.

## Native builds and package acceptance

The workspace is `client/native`. Windows requires Rust/MSVC and the verified
GStreamer SDK prepared by `scripts/prepare-gstreamer-windows.py`;
`scripts/native-cargo.ps1` supplies native library paths. The controlled Linux
environment is `client/native/packaging/Dockerfile.arch`.

`cargo build --workspace --release --locked` builds the application, independent
updater and release authority. `python scripts/package.py windows|arch` packages
the actual built binaries and dependency notices. Use
`scripts/verify-windows-package.py` or the owned `run-arch-ci.py` matrix for
extracted/installed acceptance. See [platform testing](../client/PLATFORM_TESTING.md).

The current producer's `SHA256SUMS.txt` selects the package. Verification rejects
tampered/ambiguous/missing/wrong-platform entries and preserves historical packages.
It does not select a fixed application version or Arch pkgrel. Receipt hashing
streams data rather than loading the entire package into memory.

Signing, real update/rollback and publication remain separately controlled by
[native release operations](../client/docs/verification/rust-production-release.md).
Compilation and synthetic fixtures do not establish signing, hardware acceptance
or production deployment.
