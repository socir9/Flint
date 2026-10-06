#!/usr/bin/env bash
set -euo pipefail
export DISABLE_TELEMETRY=1
export XDG_RUNTIME_DIR=/tmp/orbitchat-slint-runtime
mkdir -p "$XDG_RUNTIME_DIR"
chmod 700 "$XDG_RUNTIME_DIR"
rustc --version
cargo --version
cat /etc/os-release
# The runner shadow-mounts a private node_modules volume; never change the host's
# historical dependencies while installing the minimal development tooling.
python - <<'PY'
import os
from pathlib import Path
modules = Path('../node_modules')
if modules.is_symlink() or not modules.is_dir() or not os.path.ismount(modules):
    raise RuntimeError('npm requires the private mounted node_modules directory; host dependencies are preserved')
PY
npm ci --prefix .. --ignore-scripts --no-audit --no-fund
node ../../.github/scripts/test-evidence.mjs run artifacts/evidence/native-dependency-audit.json -- python scripts/audit-dependencies.py
private_verify=()
if [[ "${ORBITCHAT_PRIVATE_RUNTIME_VERIFY:-0}" == 1 ]]; then
    private_verify=(--private-runtime --public-trust "$ORBITCHAT_UPDATE_TRUST_FILE")
fi
node ../../.github/scripts/test-evidence.mjs run artifacts/evidence/arch-verify.json -- python scripts/verify.py --output artifacts/arch-verification.json "${private_verify[@]}"
# This test installs deliberately synthetic fixture-profile executables. Keep
# its test helper in the original disabled configuration; the shipped private
# release app/helper and their installed identity checks remain unchanged.
node ../../.github/scripts/test-evidence.mjs run artifacts/evidence/arch-updater-transaction.json -- env -u ORBITCHAT_UPDATE_TRUST_FILE ORBITCHAT_ISOLATED_UPDATER=1 cargo test -p orbitchat-update --test arch-native --locked -- --ignored --nocapture
node ../../.github/scripts/test-evidence.mjs run artifacts/evidence/arch-package.json -- python scripts/package.py arch
# SHA256SUMS is written by this package producer, so retained packages cannot
# become the installed/tested candidate merely because they match a glob.
read -r package_sha package_name < artifacts/distribution/arch/SHA256SUMS.txt
[[ "$package_sha" =~ ^[a-f0-9]{64}$ && "$package_name" =~ ^orbitchat-rust-[0-9A-Za-z.+-]+-x86_64\.pkg\.tar\.zst$ ]]
native_package="artifacts/distribution/arch/$package_name"
(
    cd artifacts/distribution/arch
    sha256sum --check SHA256SUMS.txt --status
)
python scripts/audit-runtime-package.py "$native_package" --output artifacts/arch-runtime-audit.json
pacman -Qp "$native_package"
pacman -U --noconfirm "$native_package"
python - "$native_package" <<'PY'
import json, os, subprocess, sys
from pathlib import Path
built = Path(os.environ.get('CARGO_TARGET_DIR', 'target')) / 'release/orbitchat'
expected = json.loads(subprocess.check_output([str(built), '--build-info']))
installed = Path('/usr/bin/orbitchat-rust')
for member, destination in [('usr/bin/orbitchat-rust', installed),
                            ('usr/bin/orbitchat-update', Path('/usr/bin/orbitchat-update'))]:
    packaged = subprocess.check_output(['tar', '-xOf', sys.argv[1], member])
    assert destination.read_bytes() == packaged, 'Installed binary differs from the current package'
assert json.loads(subprocess.check_output([str(installed), '--build-info'])) == expected
print('PASS: exact current producer bytes and installed version ' + expected['version'])
PY
node ../../.github/scripts/test-evidence.mjs run artifacts/evidence/arch-installed-ui.json -- /usr/bin/orbitchat-rust --verify-ui
node ../../.github/scripts/test-evidence.mjs run artifacts/evidence/arch-installed-fonts.json -- /usr/bin/orbitchat-rust --verify-fonts
if [[ "${ORBITCHAT_PRIVATE_RUNTIME_VERIFY:-0}" == 1 ]]; then
    node ../../.github/scripts/test-evidence.mjs run artifacts/evidence/arch-installed-updater.json -- python scripts/verify-private-updater-guard.py /usr/bin/orbitchat-rust --public-trust "$ORBITCHAT_UPDATE_TRUST_FILE"
else
    node ../../.github/scripts/test-evidence.mjs run artifacts/evidence/arch-installed-updater.json -- /usr/bin/orbitchat-rust --verify-updater
fi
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
