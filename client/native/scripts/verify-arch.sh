#!/usr/bin/env bash
set -euo pipefail
export DISABLE_TELEMETRY=1
export XDG_RUNTIME_DIR=/tmp/orbitchat-slint-runtime
mkdir -p "$XDG_RUNTIME_DIR"
chmod 700 "$XDG_RUNTIME_DIR"
rustc --version
cargo --version
cat /etc/os-release
node ../../.github/scripts/test-evidence.mjs run artifacts/evidence/arch-verify.json -- python scripts/verify.py --output artifacts/arch-verification.json
node ../../.github/scripts/test-evidence.mjs run artifacts/evidence/arch-updater-transaction.json -- env ORBITCHAT_ISOLATED_UPDATER=1 cargo test -p orbitchat-update --test arch-native --locked -- --ignored --nocapture
node ../../.github/scripts/test-evidence.mjs run artifacts/evidence/arch-package.json -- python scripts/package.py arch
for native_package in artifacts/distribution/arch/orbitchat-rust-*-2-x86_64.pkg.tar.zst; do
    pacman -Qp "$native_package"
    pacman -U --noconfirm "$native_package"
done
node ../../.github/scripts/test-evidence.mjs run artifacts/evidence/arch-installed-ui.json -- /usr/bin/orbitchat-rust --verify-ui
node ../../.github/scripts/test-evidence.mjs run artifacts/evidence/arch-installed-fonts.json -- /usr/bin/orbitchat-rust --verify-fonts
node ../../.github/scripts/test-evidence.mjs run artifacts/evidence/arch-installed-updater.json -- /usr/bin/orbitchat-rust --verify-updater
node ../../.github/scripts/test-evidence.mjs run artifacts/evidence/arch-installed-tray-controls.json -- /usr/bin/orbitchat-rust --verify-tray
node ../../.github/scripts/test-evidence.mjs run artifacts/evidence/arch-installed-tray-system.json -- env ORBITCHAT_ISOLATED_DESKTOP=1 WINIT_UNIX_BACKEND=x11 dbus-run-session -- xvfb-run -a /usr/bin/orbitchat-rust --verify-tray-system
node ../../.github/scripts/test-evidence.mjs run artifacts/evidence/arch-installed-notification-controls.json -- /usr/bin/orbitchat-rust --verify-notifications
node ../../.github/scripts/test-evidence.mjs run artifacts/evidence/arch-installed-notification-system.json -- env ORBITCHAT_ISOLATED_DESKTOP=1 dbus-run-session -- /usr/bin/orbitchat-rust --verify-notifications-system
node ../../.github/scripts/test-evidence.mjs run artifacts/evidence/arch-installed-media.json -- /usr/bin/orbitchat-rust --verify-media
node ../../.github/scripts/test-evidence.mjs run artifacts/evidence/arch-installed-gpu-software.json -- /usr/bin/orbitchat-rust --gpu-probe artifacts/arch-wgpu-software.png cpu
python - <<'PY'
import pathlib, subprocess
result = subprocess.run(['ldd', '/usr/bin/orbitchat-rust'], capture_output=True, text=True, check=True)
assert 'not found' not in result.stdout, 'Installed native binary has missing runtime libraries'
assert pathlib.Path('/usr/share/applications/orbitchat-rust.desktop').is_file()
assert pathlib.Path('/usr/share/licenses/orbitchat-rust/dependencies/inventory.json').is_file()
print('PASS: installed binary dependencies, desktop entry and dependency notices')
PY
pacman -R --noconfirm orbitchat-rust
test ! -e /usr/bin/orbitchat-rust
