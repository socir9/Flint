#!/bin/bash
set -euo pipefail
package=$(realpath "${1:?package path required}")
test -s "$package"
zstd --test "$package"
metadata=$(bsdtar -xOf "$package" .PKGINFO)
printf '%s\n' "$metadata" | node scripts/arch-metadata.mjs
bsdtar -xOf "$package" .MTREE | gzip --test
pacman -Qip "$package"
pacman -Qlp "$package" > /tmp/orbitchat-package-files.txt
grep -q '/opt/OrbitChat/orbitchat$' /tmp/orbitchat-package-files.txt
grep -q '/usr/share/applications/OrbitChat.desktop$' /tmp/orbitchat-package-files.txt
grep -q '/usr/share/icons/.*orbitchat.*png$' /tmp/orbitchat-package-files.txt
cd "$(dirname "$package")"
sha256sum "$(basename "$package")" > SHA256SUMS.txt
sha256sum -c SHA256SUMS.txt
