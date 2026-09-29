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
marker_entries=$(bsdtar -tf "$package" | grep -E '(^|/)orbitchat-package-startup-smoke$' || true)
marker_count=$(printf '%s\n' "$marker_entries" | sed '/^$/d' | wc -l | tr -d ' ')
if [[ "${ORBITCHAT_PACKAGE_STARTUP_SMOKE:-}" == 1 ]]; then
	test "$marker_count" = 1
	marker_entry=$(printf '%s\n' "$marker_entries")
	marker_content=$(bsdtar -xOf "$package" "$marker_entry")
	marker_version=${marker_content%%$'\n'*}
	marker_build_id=${marker_content#*$'\n'}
	test "$marker_version" = 'OrbitChat package startup smoke v1'
	[[ "$marker_build_id" =~ ^[0-9a-f]{8}-[0-9a-f]{4}-[1-8][0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$ ]]
else
	test "$marker_count" = 0
fi
cd "$(dirname "$package")"
sha256sum "$(basename "$package")" > SHA256SUMS.txt
sha256sum -c SHA256SUMS.txt
