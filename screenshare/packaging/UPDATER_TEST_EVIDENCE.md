# ScreenShare updater migration evidence, 2026-10-10

Owned updater/release components were relocated from the reviewed integration
source under `client/native/` into `screenshare/`. The new Slint controller,
packager, private public trust and compatibility entrypoints target 0.2.0.
No worker operation accessed signing credentials, a live account/profile,
production services, visible GUI, host audio/camera/screen, or remote state.

Windows updater suites passed 100 tests; three private signed-PE/trust-store
fixtures were ignored because the worker did not provision those fixtures.
The headless Slint updater fixture passed scanning/error/ready states,
download-only checks, call/work guards, a transfer starting between prepare
and commit, cancellation/retry, and the committed UI freeze. Its helper is
synthetic; this does not establish an actual installed-app upgrade.

The six packager tests verify post-signing inventory bytes, compatibility alias
equality, helper identity mismatch rejection, preservation of an existing
artifact, refusal to archive the output into its input, and exact media tool
bundling with upstream license/verification notices.

The pinned Arch builder image built successfully without package upgrades.
Its isolated smoke check verified UID 10001, Cargo/Rust 1.99.0, FFmpeg and
dbus/glib development metadata. This is infrastructure evidence, not an Arch
application build, install, native display/media or privileged update result.

Initial failures are retained: the first copied public key had one extra
character and was rejected at build time; the authoritative public trust
replaced it. The initial UI fixture failed until the root's ready/install
callback bindings were added. Application-target and later portability checks
encountered root-owned source while it was being implemented (login Arc move,
startup pixel path/Presence cloning, then RTC API imports). They do not replace
the parent task's final full application/platform gate. The latest added
startup-recovery skip test requires that final compile/run.

## Test Evidence

```json
{
  "version": 1,
  "tests": [
    {"platform":"Windows","kind":"automated","area":"client","command":"node .github/scripts/test-evidence.mjs run screenshare/artifacts/verification/updater-windows.json -- cargo test --locked --manifest-path screenshare/Cargo.toml -p orbitchat-update-core -p orbitchat-update -p orbitchat-release","environment":"Windows x64; PowerShell; DISABLE_TELEMETRY=1; CARGO_TARGET_DIR=I:\\orbi chat\\screenshare\\target","result":"PASS","source":"self-reported","artifact":"screenshare/artifacts/verification/updater-windows.json","reason":"100 passed; three private signing fixtures ignored separately"},
    {"platform":"Windows","kind":"automated","area":"client","command":"cargo test --locked --manifest-path screenshare/Cargo.toml -p orbitchat-update-core -p orbitchat-release -- --ignored","environment":"Windows x64","result":"NOT RUN","source":"self-reported","artifact":"none","reason":"Actual private signed PE and exact certificate store fixtures were not provisioned by the worker; destructive trust-store-removal negative fixture not authorized for this worker"},
    {"platform":"Windows","kind":"automated","area":"client","command":"node .github/scripts/test-evidence.mjs run screenshare/artifacts/verification/packager-windows-v2.json -- python -m unittest discover -s screenshare/scripts -p test_package_runtime.py -v","environment":"Windows x64; Python 3.10; isolated temporary fixture directories","result":"PASS","source":"self-reported","artifact":"screenshare/artifacts/verification/packager-windows-v2.json","reason":"Six tests passed"},
    {"platform":"Windows","kind":"automated","area":"client","command":"node .github/scripts/test-evidence.mjs run screenshare/artifacts/verification/updater-ui-windows-v2.json -- cargo run --locked --manifest-path screenshare/Cargo.toml --example updates-preview","environment":"Windows x64; actual Slint software renderer; synthetic updater/checker; no host devices or production feed","result":"PASS","source":"self-reported","artifact":"screenshare/artifacts/verification/updater-ui-windows-v2.json","reason":"Actual callback/timer/ready/guard/commit behavior; helper handoff remains a fixture"},
    {"platform":"Windows","kind":"automated","area":"client","command":"node .github/scripts/test-evidence.mjs run screenshare/artifacts/verification/updater-controller-example-windows.json -- cargo test --locked --manifest-path screenshare/Cargo.toml --example updates-preview updates::tests","environment":"Windows x64; synthetic updater parser inputs","result":"PASS","source":"self-reported","artifact":"screenshare/artifacts/verification/updater-controller-example-windows.json","reason":"Three tests passed; later startup-recovery skip test awaits final parent run"},
    {"platform":"Windows","kind":"automated","area":"client","command":"node .github/scripts/test-evidence.mjs run screenshare/artifacts/verification/updater-controller-windows.json -- cargo test --locked --manifest-path screenshare/Cargo.toml -p screenshare --bin screenshare updates::tests","environment":"Windows x64; root-owned app source mid-implementation","result":"FAIL","source":"self-reported","artifact":"screenshare/artifacts/verification/updater-controller-windows-first-blocked.json","reason":"Initial compile blocked by login backend Arc moved into registration closure"},
    {"platform":"Windows","kind":"automated","area":"client","command":"node .github/scripts/test-evidence.mjs run screenshare/artifacts/verification/updater-controller-windows-v2.json -- cargo test --locked --manifest-path screenshare/Cargo.toml -p screenshare --bin screenshare updates::tests","environment":"Windows x64; root-owned app source mid-implementation","result":"FAIL","source":"self-reported","artifact":"screenshare/artifacts/verification/updater-controller-windows-v2.json","reason":"Startup Rgb8Pixel path and backend Presence copied() compile errors"},
    {"platform":"Windows","kind":"automated","area":"client","command":"node .github/scripts/test-evidence.mjs run screenshare/artifacts/verification/updater-ui-windows.json -- cargo run --locked --manifest-path screenshare/Cargo.toml --example updates-preview","environment":"Windows x64; headless Slint; before root callback forwarding","result":"FAIL","source":"self-reported","artifact":"screenshare/artifacts/verification/updater-ui-windows-first-failed.json","reason":"Install callback was not forwarded by AppWindow yet; subsequent full synthetic UI run passed"},
    {"platform":"Windows","kind":"automated","area":"client","command":"node .github/scripts/test-evidence.mjs run screenshare/artifacts/verification/examples-portability-windows.json -- cargo check --locked --manifest-path screenshare/Cargo.toml --example app-sounds-preview --example login-preview","environment":"Windows x64; current root RTC source mid-implementation","result":"FAIL","source":"self-reported","artifact":"screenshare/artifacts/verification/examples-portability-windows.json","reason":"RTC imported private livekit::platform_audio and lacked VideoFrameBufferExt; final root platform gate must rerun after these source fixes"},
    {"platform":"Windows","kind":"automated","area":"client","command":"cargo run --locked --manifest-path screenshare/Cargo.toml --example app-sounds-preview","environment":"Windows x64","result":"NOT RUN","source":"self-reported","artifact":"none","reason":"This supplied example uses Unix executable chooser/player fixtures; Windows path explicitly prints SKIPPED. Linux fixture behavior remains enabled"},
    {"platform":"Linux","kind":"automated","area":"infrastructure","command":"docker build --network none -t screenshare-arch-builder-0.2.0 -f screenshare/packaging/Dockerfile.arch .","environment":"Docker Desktop Linux engine; pinned audited Arch base digest 4e926072a375b13e69b5ddb2d85186e79c15674fea667bb840c16e6154cf339b; Windows host","result":"PASS","source":"self-reported","artifact":"local image screenshare-arch-builder-0.2.0","reason":"Build exited 0; no rolling package upgrade or display/media mount"},
    {"platform":"Linux","kind":"automated","area":"infrastructure","command":"node .github/scripts/test-evidence.mjs run screenshare/artifacts/verification/arch-builder-smoke.json -- docker run --rm --network none --entrypoint sh screenshare-arch-builder-0.2.0 -c 'test \"$(id -u)\" = 10001 && cargo --version && ffmpeg -version >/dev/null && pkg-config --exists dbus-1 glib-2.0'","environment":"Unprivileged isolated Arch container on Windows Docker host; wrapper provenance is host win32, target checks execute on Linux","result":"PASS","source":"self-reported","artifact":"screenshare/artifacts/verification/arch-builder-smoke.json","reason":"UID/toolchain/media/native metadata smoke exited 0"},
    {"platform":"Linux","kind":"automated","area":"client","command":"cargo test --locked --workspace --manifest-path screenshare/Cargo.toml","environment":"Isolated Arch container","result":"NOT RUN","source":"self-reported","artifact":"none in worker report","reason":"Parent owns the final Linux suite and packaging pipeline; do not infer these results from the builder smoke"},
    {"platform":"Windows","kind":"manual","area":"client","command":"Actual signed 0.1.14 to 0.2.0 installation, startup receipt, restart and recovery acceptance","environment":"Owned isolated installed-app fixture","result":"NOT RUN","source":"self-reported","artifact":"none in worker report","reason":"Parent owns signing, release artifacts and installed lifecycle acceptance"},
    {"platform":"Linux","kind":"manual","area":"client","command":"Actual pacman package installation and privileged update/rollback acceptance","environment":"Owned isolated Arch installed-package fixture","result":"NOT RUN","source":"self-reported","artifact":"none in worker report","reason":"Parent owns final package and privileged lifecycle acceptance"}
  ],
  "limitations": [
    "Worker did not sign, publish, contact production feed, test hosted CI, or upgrade a real installed profile.",
    "Linux package build/install and native display/media acceptance remain separate parent checks.",
    "Launch the Windows product through orbitchat.exe for the audited updater PID image binding; ScreenShare.exe is an identical signed compatibility display alias but direct-alias updater owner binding needs separate review.",
    "The Arch base is an exact local audited image artifact; preserve/export that artifact because the local image name is not a public registry availability guarantee.",
    "Full source/platform checks and the latest startup-recovery test must run after root application/media edits are finished."
  ]
}
```
