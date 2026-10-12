#!/bin/sh
set -eu
pacman -U --noconfirm /feed/releases/0.2.4/orbitchat-rust-0.2.4-1-x86_64.pkg.tar.zst
python /task/check-linux-feed.py
pacman -U --noconfirm /source/screenshare/artifacts/release-0.2.5/arch-updater-package/orbitchat-rust-0.2.5-1-x86_64.pkg.tar.zst
/usr/bin/orbitchat-rust --build-info
/usr/bin/orbitchat-rust --verify-ui
/usr/bin/orbitchat-rust --verify-media
grep '^Exec=/usr/bin/orbitchat-rust$' /usr/share/applications/orbitchat-rust.desktop
pacman -U --noconfirm --ask=4 /source/screenshare/artifacts/release-0.2.5/arch-package/flint-chat-0.2.5-1-x86_64.pkg.tar.zst
pacman -Q flint-chat
/usr/bin/flint --build-info
/usr/bin/flint --verify-ui
test -f /usr/share/applications/flint.desktop
pacman -U --noconfirm --ask=4 /source/screenshare/artifacts/release-0.2.5/arch-updater-package/orbitchat-rust-0.2.5-1-x86_64.pkg.tar.zst
pacman -Q orbitchat-rust
/usr/bin/orbitchat-update --build-info
echo '{"result":"PASS","upgrade":"0.2.4 -> 0.2.5","old_helper_download":"PASS","name_migration_and_return":"PASS","environment":"owned disposable Arch container; no GUI/devices"}'
