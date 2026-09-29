#!/bin/bash
set -euo pipefail
test -f /etc/arch-release
test -f /run/orbitchat-isolated-display
if [[ "${1:-}" != --skip-build ]]; then npm run dist:arch; fi
normal_package=$(realpath ../dist/arch/*.pkg.tar.zst)
env -u ORBITCHAT_PACKAGE_STARTUP_SMOKE bash scripts/verify-arch-package.sh "$normal_package"
release_backup=$(mktemp -d /tmp/orbitchat-arch-release.XXXXXX)
cp "$normal_package" ../dist/arch/SHA256SUMS.txt "$release_backup/"
installed=0
restored=0
restore_release_package() {
  if [[ "$restored" == 1 ]]; then return 0; fi
  rm -f ../dist/arch/*.pkg.tar.zst ../dist/arch/SHA256SUMS.txt
  cp "$release_backup"/* ../dist/arch/
  restored=1
}
on_exit() {
  status=$?
  trap - EXIT
  set +e
  if [[ "$installed" == 1 ]]; then sudo pacman -R --noconfirm orbitchat || status=1; fi
  restore_release_package || status=1
  rm -rf -- "$release_backup" || status=1
  exit "$status"
}
trap on_exit EXIT
ORBITCHAT_PACKAGE_STARTUP_SMOKE=1 npm run dist:arch
package=$(realpath ../dist/arch/*.pkg.tar.zst)
installed=1
sudo pacman -U --noconfirm "$package"
pacman -Q orbitchat
test -x /usr/bin/orbitchat
test "$(realpath "$(command -v orbitchat)")" = /opt/OrbitChat/orbitchat
test -x /opt/OrbitChat/orbitchat
test -s /usr/share/applications/OrbitChat.desktop
test -s /usr/share/icons/hicolor/256x256/apps/orbitchat.png
test -s /opt/OrbitChat/resources/LICENSE
test -s /opt/OrbitChat/resources/THIRD_PARTY_NOTICES.md
ldd /opt/OrbitChat/orbitchat > /tmp/orbitchat-ldd.txt
if grep -q 'not found' /tmp/orbitchat-ldd.txt; then cat /tmp/orbitchat-ldd.txt; exit 1; fi
mkdir -p artifacts/arch
cp /tmp/orbitchat-ldd.txt artifacts/arch/ldd.txt
pacman -Q > artifacts/arch/environment.txt
dbus-run-session -- bash scripts/arch-wayland-smoke.sh
dbus-run-session -- xvfb-run -a node scripts/package-startup-smoke.mjs /usr/bin/orbitchat artifacts/arch/x11 --ozone-platform=x11
rm artifacts/arch/x11/startup.log
sudo pacman -R --noconfirm orbitchat
installed=0
if pacman -Q orbitchat; then echo 'Package remains installed' >&2; exit 1; fi
for file in /usr/bin/orbitchat /opt/OrbitChat /usr/share/applications/OrbitChat.desktop /usr/share/icons/hicolor/256x256/apps/orbitchat.png; do
  test ! -e "$file" && test ! -L "$file"
done
restore_release_package
trap - EXIT
rm -rf -- "$release_backup"
printf 'Installed package lifecycle verified\n' > artifacts/arch/lifecycle.txt
