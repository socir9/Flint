#!/usr/bin/env bash
# Single sudo entry point for the Flint CodeQL self-hosted runner.
# Run from this directory on technolutions: sudo ./install.sh
set -euo pipefail
[ "$(id -u)" = 0 ] || { echo "Run as root (sudo)."; exit 1; }
here=$(cd "$(dirname "$0")" && pwd)
BASE=/var/lib/codeql-vm
KEY=/etc/flint-codeql/app.pem

echo "== packages =="
apt-get update -qq
apt-get install -y -qq squid dnsmasq

echo "== user, directories, key =="
id codeqlvm >/dev/null 2>&1 || useradd --system --create-home --home-dir "$BASE" --shell /usr/sbin/nologin codeqlvm
usermod -aG kvm codeqlvm
install -d -m 700 -o root -g root /etc/flint-codeql
install -d -m 755 -o root -g root /etc/codeql-vm /usr/local/libexec/codeql-vm
install -d -m 750 -o codeqlvm -g codeqlvm "$BASE" "$BASE/runner"
if [ -f /home/scr/.config/flint-codeql/app.pem ]; then
    install -m 600 -o root -g root /home/scr/.config/flint-codeql/app.pem "$KEY"
    echo "Key copied. Remove the source copy after verification: shred -u ~/.config/flint-codeql/app.pem"
fi
[ -f "$KEY" ] || { echo "Missing $KEY"; exit 1; }

echo "== base image and runner tools =="
[ -f "$BASE/base.img" ] || cp /home/scr/codeql-vm/noble-base.img "$BASE/base.img"
chown codeqlvm:codeqlvm "$BASE/base.img"
if [ ! -x "$BASE/runner/run.sh" ]; then
    version=v2.339.0
    curl -L --fail -sS "https://github.com/actions/runner/releases/download/$version/actions-runner-linux-x64-${version#v}.tar.gz" \
        | tar -xz -C "$BASE/runner"
fi
chown -R codeqlvm:codeqlvm "$BASE/runner"

echo "== installed files =="
install -m 644 "$here/squid.conf" /etc/codeql-vm/squid.conf
install -m 644 "$here/dnsmasq.conf" /etc/codeql-vm/dnsmasq.conf
install -m 755 "$here/prepare.sh" /usr/local/libexec/codeql-vm/prepare.sh
install -m 755 "$here/launch.sh" /usr/local/libexec/codeql-vm/launch.sh
cat > /usr/local/libexec/codeql-vm/netns-up.sh <<'NETNS'
#!/usr/bin/env bash
set -euo pipefail
ip netns add codeql-vm 2>/dev/null || true
ip netns add codeql-egress 2>/dev/null || true
ip link add veth-vm type veth peer name veth-egress-vm 2>/dev/null || true
ip link set veth-vm netns codeql-vm
ip link set veth-egress-vm netns codeql-egress
ip netns exec codeql-vm ip link set lo up
ip netns exec codeql-vm ip addr add 10.200.0.2/30 dev veth-vm 2>/dev/null || true
ip netns exec codeql-vm ip link set veth-vm up
ip netns exec codeql-vm ip route replace default via 10.200.0.1
ip netns exec codeql-egress ip link set lo up
ip netns exec codeql-egress ip addr add 10.200.0.1/30 dev veth-egress-vm 2>/dev/null || true
ip netns exec codeql-egress ip link set veth-egress-vm up
ip link add veth-egress type veth peer name veth-router 2>/dev/null || true
ip link set veth-router netns codeql-egress
ip addr add 10.201.0.1/30 dev veth-egress 2>/dev/null || true
ip link set veth-egress up
ip netns exec codeql-egress ip addr add 10.201.0.2/30 dev veth-router 2>/dev/null || true
ip netns exec codeql-egress ip link set veth-router up
ip netns exec codeql-egress ip route replace default via 10.201.0.1
ip netns exec codeql-egress sysctl -qw net.ipv4.ip_forward=0
ip netns exec codeql-egress sysctl -qw net.ipv6.conf.all.forwarding=0
NETNS
cat > /usr/local/libexec/codeql-vm/egress-start.sh <<'EGRESS'
#!/usr/bin/env bash
set -euo pipefail
ip netns exec codeql-egress dnsmasq -k --conf-file=/etc/codeql-vm/dnsmasq.conf &
exec ip netns exec codeql-egress squid -N -f /etc/codeql-vm/squid.conf
EGRESS
chmod 755 /usr/local/libexec/codeql-vm/netns-up.sh /usr/local/libexec/codeql-vm/egress-start.sh

cat > /etc/systemd/system/codeql-netns.service <<'UNIT'
[Unit]
Description=Flint CodeQL VM network namespaces
After=network-online.target
[Service]
Type=oneshot
RemainAfterExit=yes
ExecStart=/usr/local/libexec/codeql-vm/netns-up.sh
ExecStop=-/bin/sh -c 'ip link delete veth-egress 2>/dev/null; ip netns delete codeql-egress 2>/dev/null; ip netns delete codeql-vm 2>/dev/null'
[Install]
WantedBy=multi-user.target
UNIT
cat > /etc/systemd/system/codeql-egress.service <<'UNIT'
[Unit]
Description=Flint CodeQL egress proxy and DNS
Requires=codeql-netns.service
After=codeql-netns.service
[Service]
Type=simple
ExecStart=/usr/local/libexec/codeql-vm/egress-start.sh
KillMode=control-group
Restart=on-failure
[Install]
WantedBy=multi-user.target
UNIT
cat > /etc/systemd/system/codeql-vm.service <<'UNIT'
[Unit]
Description=Flint CodeQL Rust self-hosted runner VM
Requires=codeql-netns.service codeql-egress.service
After=codeql-netns.service codeql-egress.service
[Service]
User=codeqlvm
Group=codeqlvm
SupplementaryGroups=kvm
NetworkNamespacePath=/run/netns/codeql-vm
ExecStartPre=+/usr/local/libexec/codeql-vm/prepare.sh
ExecStart=/usr/local/libexec/codeql-vm/launch.sh
Restart=always
RestartSec=10
KillMode=mixed
TimeoutStopSec=60
CPUQuota=1600%
MemoryMax=44G
MemorySwapMax=0
Nice=19
[Install]
WantedBy=multi-user.target
UNIT

echo "== host NAT for the egress namespace (separate table, Docker untouched) =="
nft delete table inet codeql_egress 2>/dev/null || true
nft -f - <<'NFT'
table inet codeql_egress {
    chain forward {
        type filter hook forward priority 0; policy accept;
        iifname "veth-egress" fib daddr type local drop
        iifname "veth-egress" ip daddr { 10.0.0.0/8, 172.16.0.0/12, 192.168.0.0/16, 169.254.0.0/16 } drop
        iifname "veth-egress" accept
        oifname "veth-egress" ct state established,related accept
    }
    chain postrouting {
        type nat hook postrouting priority 100; policy accept;
        ip saddr 10.201.0.2 oifname != "veth-egress" masquerade
    }
}
NFT

echo "== stopping the old user-level VM =="
runuser -u scr -- env XDG_RUNTIME_DIR=/run/user/1000 systemctl --user disable --now codeql-vm.service 2>/dev/null || true

echo "== enabling namespaces and egress =="
systemctl daemon-reload
systemctl enable --now codeql-netns.service codeql-egress.service
sleep 3

echo "== pre-run isolation checks (from the VM namespace) =="
ip netns exec codeql-vm bash -c '
    set -e
    curl -m 8 -sS -x http://10.200.0.1:3128 https://api.github.com/meta -o /dev/null && echo PROXY_TO_GITHUB_OK
    getent hosts github.com >/dev/null && echo DNS_OK
    if curl -m 3 -sS http://10.201.0.1:22 >/dev/null 2>&1; then echo HOST_REACHABLE_FAIL; exit 1; else echo HOST_BLOCKED; fi
'

echo "== enabling the VM service =="
systemctl enable codeql-vm.service
echo "Isolation pre-checks passed. Start the runner with: sudo systemctl start codeql-vm.service"
echo "Rollback: sudo $here/rollback.sh"
