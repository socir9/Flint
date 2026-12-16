#!/usr/bin/env bash
# Non-destructive rollback of the self-hosted CodeQL VM stack.
set -euo pipefail
[ "$(id -u)" = 0 ] || { echo "Run as root (sudo)."; exit 1; }

systemctl disable --now codeql-vm.service codeql-egress.service codeql-netns.service 2>/dev/null || true
systemctl unmask squid dnsmasq 2>/dev/null || true
nft delete table inet codeql_egress 2>/dev/null || true
rm -f /etc/systemd/system/codeql-vm.service \
      /etc/systemd/system/codeql-egress.service \
      /etc/systemd/system/codeql-netns.service
rm -rf /etc/codeql-vm /usr/local/libexec/codeql-vm
systemctl daemon-reload

echo "Rolled back."
echo "Kept: /etc/flint-codeql/app.pem (GitHub App key)"
echo "Kept: /var/lib/codeql-vm (base image, VM data)"
echo "Optional, only after confirming no longer needed:"
echo "  sudo rm -rf /etc/flint-codeql /var/lib/codeql-vm"
echo "  sudo userdel codeqlvm"
echo "  sudo apt-get remove squid dnsmasq"
echo "Restore the previous user-level VM with:"
echo "  runuser -u scr -- env XDG_RUNTIME_DIR=/run/user/1000 systemctl --user enable --now codeql-vm.service"
