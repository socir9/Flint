# Flint update artifacts

The product is Flint. Arch uses package `flint-chat`, executable `/usr/bin/flint`
and desktop entry `flint.desktop`. `flint` is already the official Arch numerical
library, so the package name must remain distinct. The package provides, conflicts
with and replaces `orbitchat-rust`; regular compatibility executables and unchanged
profile/vault identities let the existing updater continue working. Only those
two native package identities are accepted by the helper and archive validators.

Windows retains its existing signed update identities. `Flint.exe`, `orbitchat.exe`
and legacy `ScreenShare.exe` contain identical signed bytes and display Flint.
`native-install.json` retains the exact reviewed owned-file schema.

The restored Inno wrapper creates a Flint Start menu shortcut and Installed Apps
display name. Its existing AppId, updater trust and upgrade registration remain
compatible. The current static-CRT helper is the single hash-locked bootstrap.
Build a signed installer only from the verified native ZIP and clean source:

```text
python screenshare/scripts/build-windows-installer.py --package <signed-native-windows.zip> --public-trust screenshare/update-core/update-trust.json --authority-tool <orbitchat-release.exe> --output screenshare/artifacts/<new-installer-folder> --source-sha <current-HEAD>
```

The public operator may expose the exact signed Setup bytes as `Flint-Setup-<version>-x86_64.exe`.
The canonical signing filename remains OrbitChat-Setup for the existing signer.
Windows compiler/signature/build acceptance is separate from an actual installed
GUI upgrade. Never stop a running application as part of branding-only checks.

The embedded public trust in `update-core/update-trust.json` pins the existing
Ghostdrive HTTPS source, Ed25519 SPKI key and Windows private release publisher.
No private signing material belongs in this repository. The private Windows
profile requires the approved self-signed publisher; it does not claim public
CA or SmartScreen trust. The independent helper enforces signature freshness,
HTTPS origin, minimum/version floor, hashes, safe archive paths, Windows signer,
controlled handoff and usable startup before completing a transaction.

Windows commands from the repository root (choose fresh owned output paths):

```powershell
$env:DISABLE_TELEMETRY='1'
cargo build --locked --release --manifest-path screenshare/Cargo.toml --workspace
python screenshare/scripts/package-runtime.py stage-windows --binary screenshare/target/release/screenshare.exe --helper screenshare/target/release/orbitchat-update.exe --output screenshare/artifacts/0.2.1/windows-runtime
# Supply the reviewed FFmpeg bin directory with --runtime-directory; it bundles
# exact ffmpeg.exe/ffplay.exe/ffprobe.exe and upstream/license verification notices.
# Repeat --runtime-directory for required DLL directories such as the MSVC CRT.
# The signing operator sets the authorized CurrentUser certificate thumbprint.
pwsh -NoProfile -File screenshare/scripts/windows-authenticode-sign.ps1 -InputDirectory screenshare/artifacts/0.2.1/windows-runtime -PublicTrust screenshare/update-core/update-trust.json -Output screenshare/artifacts/0.2.1/windows-signing.json
# Preserve exact signed bytes in the Flint entrypoint.
Remove-Item -LiteralPath screenshare/artifacts/0.2.1/windows-runtime/Flint.exe,screenshare/artifacts/0.2.1/windows-runtime/ScreenShare.exe
Copy-Item -LiteralPath screenshare/artifacts/0.2.1/windows-runtime/orbitchat.exe -Destination screenshare/artifacts/0.2.1/windows-runtime/Flint.exe
Copy-Item -LiteralPath screenshare/artifacts/0.2.1/windows-runtime/orbitchat.exe -Destination screenshare/artifacts/0.2.1/windows-runtime/ScreenShare.exe
python screenshare/scripts/package-runtime.py zip-windows --input screenshare/artifacts/0.2.1/windows-runtime --output screenshare/artifacts/0.2.1/OrbitChat-Rust-0.2.1-native-runtime-windows-x86_64.zip
```

If `CARGO_TARGET_DIR` is set, use its actual release paths for the two inputs.
The package inventory is generated after Authenticode signing. The packager
does not assert signing; the release authority reopens an owned snapshot and
verifies the actual ZIP inventory, build trust identities and OS signer.

Arch commands in the isolated Arch container, as its unprivileged builder:

```sh
DISABLE_TELEMETRY=1 cargo build --locked --release --workspace --manifest-path screenshare/Cargo.toml
python screenshare/scripts/package-runtime.py stage-arch --binary screenshare/target/release/screenshare --helper screenshare/target/release/orbitchat-update --output screenshare/artifacts/0.2.1/arch-runtime
python screenshare/scripts/package-arch.py --input screenshare/artifacts/0.2.1/arch-runtime --output screenshare/artifacts/0.2.1/arch-package
```

The build container must provide `makepkg`, native build dependencies and the
runtime dependencies listed in `PKGBUILD`. Package installation/startup and
actual privileged update acceptance are separate from a successful build.

`Dockerfile.arch` pins the existing locally audited image digest, asserts its
Rust/Cargo 1.99.0 toolchain and media/native dependencies, and creates an
unprivileged UID 10001 builder. Preserve/export that exact base image; it is a
local build artifact rather than a public registry promise. No rolling package
upgrade runs in this release Dockerfile. Mount only owned source, Cargo cache
and target/output directories. Do not mount host display, media sockets or
devices. Container-built artifacts and package installation are separate checks.

The signing operator generates the metadata using the audited release tool:

```text
orbitchat-release manifest --config screenshare/update-core/update-trust.json --windows <signed-windows.zip> --arch <built-arch.pkg.tar.zst> --version 0.2.1 --minimum 0.1.0 --key-id orbitchat-private-20261006 --hours 168 --key-source stdin --output <new-native-update-manifest.json>
orbitchat-release verify-manifest --config screenshare/update-core/update-trust.json --manifest <new-native-update-manifest.json>
```

Metadata secret input is supplied through a private pipe by the signing
operator. Never print it or place it on argv. Only publish verified immutable
packages and then the signed manifest, with explicit public readback evidence.
Publish independently signed rollback metadata/package for Linux updates.

## 0.2.5 transition for existing Linux updaters

Helpers shipped before the Arch name migration accept only `orbitchat-rust`
and its owned archive paths. The stable 0.2.5 feed therefore uses a transition
payload made with `package-arch.py --legacy-updater`. It preserves those paths
and the Flint desktop label, and includes the current helper that understands
both package names. Its declared conflict also permits an already migrated
`flint-chat` installation to consume the same feed.

Build the regular `flint-chat` package for direct installation separately:

```text
python screenshare/scripts/package-arch.py --input <arch-runtime> --output <arch-package>
python screenshare/scripts/package-arch.py --input <arch-runtime> --output <arch-updater-package> --legacy-updater
```

Sign the native manifest against the transition `.pkg.tar.zst`, together with
the signed Windows runtime ZIP. Keep the regular package in the separate Arch
download directory. Verify the previous helper can download the transition
and retained rollback payload before claiming legacy-updater compatibility.
Keep this payload format while helpers from 0.2.4 and earlier remain supported.
A later switch to the regular package must require at least the transition
helper version and retain a documented transition route for older installations.
The official numerical `flint` package stays independent.

Android keeps its separate `mobile-update-manifest.json`, `dev.flint` package,
ARM64 ABI and existing APK signer. Increase both the semantic version and
Android versionCode; verify the APK signer/contents before atomic metadata
activation. Preserve the previous metadata and APK. Android itself confirms
installation after the user permits Flint to install packages.

See [0.2.5 publication evidence](../docs/UPDATER_0.2.5.md).

Main startup calls `updates::acknowledge_startup(args)` after the actual profile
and usable Slint window are initialized. Windows accepts the nonce-bound
`--update-startup <transaction> <nonce>` journal; Linux's `--update-ready <nonce>`
receipt is flushed to the updater pipe. `--build-info`, `--verify-ui` and
`--verify-media` remain headless, compatible protocol commands.
