# Flint 0.2.4: UI and remembered-session update

Client-only update from `integration`; no backend image, migration, configuration,
API contract or Android update is needed. Keep the supplied Flint GUI layout and
assets. The existing installed application, vault and updater identities remain
compatible.

## Build from merged integration

```sh
git fetch origin integration
git worktree add --detach ../flint-0.2.4-build origin/integration
cd ../flint-0.2.4-build
cargo build --locked --release --workspace --manifest-path screenshare/Cargo.toml --bin screenshare --bin orbitchat-update --bin orbitchat-release
```

Use the existing Windows MSVC/static-CRT toolchain. Linux needs the native SDK
build dependencies listed in `screenshare/README.md`; the existing Arch builder
image/cache can be reused. No Rust dependencies were added. Remember me on Linux
requires an unlocked Secret Service provider on the logged-in desktop session
D-Bus; GNOME Keyring is now described as an optional Arch package dependency.
A locked/unavailable provider has no plaintext fallback.

## Package

Windows (PowerShell, from the new checkout):

```powershell
$env:DISABLE_TELEMETRY='1'
python screenshare/scripts/package-runtime.py stage-windows --binary screenshare/target/release/screenshare.exe --helper screenshare/target/release/orbitchat-update.exe --output screenshare/artifacts/release-0.2.4/windows-runtime --runtime-directory C:/ProgramData/chocolatey/lib/ffmpeg/tools/ffmpeg/bin
# Set SIGNING_CERTIFICATE_THUMBPRINT to the existing approved publisher certificate.
pwsh -NoProfile -File screenshare/scripts/windows-authenticode-sign.ps1 -InputDirectory screenshare/artifacts/release-0.2.4/windows-runtime -PublicTrust screenshare/update-core/update-trust.json -Output screenshare/artifacts/release-0.2.4/windows-signing.json
python screenshare/scripts/package-runtime.py zip-windows --input screenshare/artifacts/release-0.2.4/windows-runtime --output screenshare/artifacts/release-0.2.4/OrbitChat-Rust-0.2.4-native-runtime-windows-x86_64.zip
python screenshare/scripts/build-windows-installer.py --package screenshare/artifacts/release-0.2.4/OrbitChat-Rust-0.2.4-native-runtime-windows-x86_64.zip --public-trust screenshare/update-core/update-trust.json --authority-tool screenshare/target/release/orbitchat-release.exe --output screenshare/artifacts/release-0.2.4/windows-installer --source-sha (git rev-parse HEAD)
```

Linux (the packaging command must run as an unprivileged Arch user):

```sh
export DISABLE_TELEMETRY=1
python screenshare/scripts/package-runtime.py stage-arch --binary screenshare/target/release/screenshare --helper screenshare/target/release/orbitchat-update --output /tmp/flint-0.2.4-runtime
python screenshare/scripts/package-arch.py --input /tmp/flint-0.2.4-runtime --output /tmp/flint-0.2.4-package
sudo pacman -U /tmp/flint-0.2.4-package/orbitchat-rust-0.2.4-1-x86_64.pkg.tar.zst
```

## Update distribution files; operator action only

Prepared files live under `screenshare/artifacts/release-0.2.4/` in the task
worktree. Use the Windows Setup executable for a normal Windows install/upgrade;
the ZIP is the existing native updater payload. Use the Arch `.pkg.tar.zst` for
Linux. Verify files against `SHA256SUMS.txt` before transfer.

For the existing static native updater feed, upload both native payloads before
activating the signed `native-update-manifest.json`. Retain the previous manifest
and payloads for rollback. Activate metadata using the existing compare-and-swap
publisher rather than overwriting a newer release. Verify public HTTPS hashes and
manifest version afterward. The operator must validate the manifest expiry at
activation; regenerate expired metadata with the existing protected Ed25519
provider and `orbitchat-release manifest` (`--key-source stdin`). Never place the
private key, credentials or plaintext session cookies in a package or command
argument. This task does not upload or activate files on production.

## Bounded recheck

```sh
cargo test --locked --release --manifest-path screenshare/Cargo.toml --test chat-history-scroll --test settings_scroll
cargo run --locked --release --manifest-path screenshare/Cargo.toml --example ui-polish-preview
cargo test --locked --release --manifest-path screenshare/Cargo.toml -p screenshare --lib restoration_tests
```

The preview uses the real Slint software renderer and synthetic account/image
fixtures; it does not access a desktop display, camera, microphone or real user
profile. Set `FLINT_PREVIEW_ARTIFACTS` to an owned directory to save its snapshots.
See the structured task evidence for actual executed results and limitations.
