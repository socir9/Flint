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
test -f squashfs-root/resources/orbitchat-package-startup-smoke
# Extraction as the unprivileged runner cannot preserve the root-owned SUID
# helper required when the host restricts unprivileged user namespaces.
# Configure only this disposable extracted package; never disable the sandbox.
test -f squashfs-root/chrome-sandbox
test ! -L squashfs-root/chrome-sandbox
sudo chown root:root squashfs-root/chrome-sandbox
sudo chmod 4755 squashfs-root/chrome-sandbox
test "$(stat -c '%u:%g:%a' squashfs-root/chrome-sandbox)" = '0:0:4755'
dbus-run-session -- xvfb-run -a node scripts/package-startup-smoke.mjs squashfs-root/orbitchat artifacts/package-smoke/linux-appimage
trap cleanup EXIT
sudo apt-get install --yes "$deb"
test -x /usr/bin/orbitchat
test -s /usr/share/applications/OrbitChat.desktop
test -f /opt/OrbitChat/resources/orbitchat-package-startup-smoke
if grep -Fq -- '--no-sandbox' /usr/share/applications/OrbitChat.desktop; then
  echo 'Unconditional Chromium sandbox bypass in desktop entry' >&2
  exit 1
fi
dbus-run-session -- xvfb-run -a node scripts/package-startup-smoke.mjs /opt/OrbitChat/orbitchat artifacts/package-smoke/linux-deb
cleanup
trap - EXIT
