#!/usr/bin/env bash
# Run from a reviewed release checkout on the feed host with a NEW public key.
set -euo pipefail
[[ $EUID == 0 && $# == 1 ]] || { echo 'Usage: sudo bash install-receiver.sh deploy.pub' >&2; exit 2; }
read -r type key _ < "$1"
[[ $type == ssh-ed25519 && $key =~ ^[A-Za-z0-9+/]+=*$ ]]
ssh-keygen -lf "$1" >/dev/null
for tool in /usr/bin/{apksigner,aapt,python3,sudo} /usr/sbin/{runuser,visudo}; do test -x "$tool"; done
cd "$(dirname "$0")"
target=/opt/flint-android
home=/var/lib/flint-android
rule=/etc/sudoers.d/flint-android
if id flint-android &>/dev/null || [[ -e $target || -e $rule || -e $home ]]; then
  echo 'Existing receiver or account found. Preserve and inspect before upgrading.' >&2
  exit 1
fi
install -d -o root -g root -m 755 "$target" "$home" "$home/.ssh"
install -o root -g root -m 644 transfer-update.py publish-android.py release-policy.json "$target/"
/usr/bin/python3 -I "$target/publish-android.py" --mode Inspect
useradd --system --no-create-home --home-dir "$home" --shell /bin/sh flint-android
command="/usr/bin/python3 -I $target/transfer-update.py"
printf 'flint-android ALL=(root) NOPASSWD: %s\n' "$command" > "$target/receiver.sudoers"
visudo -cf "$target/receiver.sudoers"
install -o root -g root -m 440 "$target/receiver.sudoers" "$rule"
printf 'restrict,command="/usr/bin/sudo -n -- %s" ssh-ed25519 %s\n' "$command" "$key" > "$home/.ssh/authorized_keys"
chmod 644 "$home/.ssh/authorized_keys"
