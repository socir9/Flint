#!/bin/sh
set -eu
appimage="$(find ../dist/linux -maxdepth 1 -type f -size +0c -name '*.AppImage' -print -quit)"
deb="$(find ../dist/linux -maxdepth 1 -type f -size +0c -name '*.deb' -print -quit)"
test -n "$appimage" && test -n "$deb"
# Install/remove only in an ephemeral Linux CI runner/container.
cleanup() {
  sudo apt-get remove --yes orbitchat-client
  test ! -e /usr/bin/orbitchat
  test ! -e /usr/share/applications/OrbitChat.desktop
  test ! -e /opt/OrbitChat/orbitchat
}
chmod +x "$appimage"
"$appimage" --appimage-extract >/dev/null
test -f squashfs-root/resources/app.asar
dbus-run-session -- xvfb-run -a node scripts/package-startup-smoke.mjs squashfs-root/orbitchat artifacts/package-smoke/linux-appimage
trap cleanup EXIT
sudo apt-get install --yes "$deb"
test -x /usr/bin/orbitchat
test -s /usr/share/applications/OrbitChat.desktop
if grep -Fq -- '--no-sandbox' /usr/share/applications/OrbitChat.desktop; then
  echo 'Unconditional Chromium sandbox bypass in desktop entry' >&2
  exit 1
fi
dbus-run-session -- xvfb-run -a node scripts/package-startup-smoke.mjs /opt/OrbitChat/orbitchat artifacts/package-smoke/linux-deb
cleanup
trap - EXIT
