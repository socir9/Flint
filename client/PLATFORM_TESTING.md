# Native platform verification

The runtime is Rust/Slint. Windows uses local Rust/MSVC and verified private
GStreamer DLLs; Linux uses the controlled Arch image and owned fixtures.

The [test-suite audit](../docs/verification/test-suite-audit.md) records the full
inventory, invocation graph, benchmarks, retained failures and platform limits.
Native binaries run UI tests serially; libraries/integration use two workers.
Local SDK commands share the CI nodebug profile unless explicitly overridden.
`ORBITCHAT_NATIVE_ARCH_IMAGE` selects a separately owned local image without
retagging another task's image. `ORBITCHAT_NATIVE_FIXTURE_SUBNET` selects an
explicitly checked unused private subnet when default Docker pools are full.
RTC repair preserves its recorded network. Test data/evidence remain isolated;
Cargo caches never establish fresh-source evidence without validation.

Windows: from `client/native`, run `scripts/verify-windows.ps1`,
`python scripts/package.py windows`, `python scripts/verify-windows-package.py`
and `scripts/verify-windows-api.ps1`. They validate native quality/UI, ZIP
dependency closure/start, updater and actual owned HTTP/WS/private media/SFU.

Arch: run `python client/native/scripts/run-arch-ci.py` from the repository. The
owned image executes Cargo/Slint/media/updater tests, builds a pacman package,
installs/starts/verifies dependencies, checks private tray/notification protocols
and offscreen CPU WGPU, uninstalls, and runs real API/WS/PCM/video against the
controlled backend. No host device/display mounts are used.

Final repeat driver: `python client/native/scripts/run-local-matrix.py
windows|arch|integration 1|2 --series NEW_DIRECTORY`. It requires a clean source
tree and preserves each run's exact SHA, exit codes and artifacts.

Native account/draft/PTT/administration/a11y behavior is tested through the
compiled view and actual existing APIs. Physical device switching, real screen
readers/IME, host Wayland consent and unavailable GPU hardware remain NOT RUN.
Only focused native route contracts represent unexecuted portal integration.

Historical Electron baselines are archived as evidence, never used as Slint
screenshots or native acceptance. The definitive current results and limits are
in `docs/verification/rust-final-coverage.md`.
