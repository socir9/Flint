#!/bin/bash
set -euo pipefail
test -f /etc/arch-release
test -f /run/orbitchat-isolated-display
if [[ "${1:-}" != --skip-build ]]; then npm run dist:arch; fi
package=$(realpath ../dist/arch/*.pkg.tar.zst)
cleanup() { sudo pacman -R --noconfirm orbitchat; }
sudo pacman -U --noconfirm "$package"
trap cleanup EXIT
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
cleanup
trap - EXIT
if pacman -Q orbitchat; then echo 'Package remains installed' >&2; exit 1; fi
for file in /usr/bin/orbitchat /opt/OrbitChat /usr/share/applications/OrbitChat.desktop /usr/share/icons/hicolor/256x256/apps/orbitchat.png; do
  test ! -e "$file" && test ! -L "$file"
done
printf 'Installed package lifecycle verified\n' > artifacts/arch/lifecycle.txt
