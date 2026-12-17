#!/usr/bin/env bash
# Single sudo entry point for the Flint CodeQL self-hosted runner.
# Run from this directory on technolutions: sudo ./install.sh
set -euo pipefail
[ "$(id -u)" = 0 ] || { echo "Run as root (sudo)."; exit 1; }
here=$(cd "$(dirname "$0")" && pwd)
BASE=/var/lib/codeql-vm
RUN=$BASE/run
IMG=$BASE/base
KEY=/etc/flint-codeql/app.pem
RUNNER_VERSION=2.339.0
RUNNER_SHA256=f0838d46be1acab720e7d01fdb60ff7b3b5b6c763c3de9d045aadfcbbb4a1599
listener=

echo "== packages =="
apt-get update -qq
apt-get install -y -qq squid dnsmasq
# The host must not run global Squid/dnsmasq; only the netns instances exist.
systemctl disable --now squid dnsmasq 2>/dev/null || true
systemctl mask squid dnsmasq

echo "== user, directories, key =="
id codeqlvm >/dev/null 2>&1 || useradd --system --create-home --home-dir "$BASE" --shell /usr/sbin/nologin codeqlvm
usermod -aG kvm codeqlvm
install -d -m 700 -o root -g root /etc/flint-codeql
install -d -m 755 -o root -g root /etc/codeql-vm /usr/local/libexec/codeql-vm
install -d -m 750 -o root -g codeqlvm "$BASE"
install -d -m 755 -o root -g root "$IMG" "$BASE/runner"
install -d -m 750 -o codeqlvm -g codeqlvm "$RUN"
if [ -e /home/scr/.config/flint-codeql/app.pem ]; then
    { [ -f /home/scr/.config/flint-codeql/app.pem ] && [ ! -L /home/scr/.config/flint-codeql/app.pem ]; } \
        || { echo "Key source must be a regular file, not a symlink"; exit 1; }
    install -m 600 -o root -g root /home/scr/.config/flint-codeql/app.pem "$KEY"
fi
[ -f "$KEY" ] || { echo "Missing $KEY"; exit 1; }
chown root:root "$KEY"; chmod 600 "$KEY"

tmp=$(mktemp -d /root/codeql-install.XXXXXX)
trap 'kill ${listener:-} 2>/dev/null || true; rm -rf "$tmp"' EXIT

echo "== base image and runner tools =="
if [ ! -f "$IMG/base.img" ]; then
    src=/home/scr/codeql-vm/noble-base.img
    { [ -f "$src" ] && [ ! -L "$src" ]; } || { echo "Invalid base image: $src"; exit 1; }
    cp -- "$src" "$tmp/base.img"
    rm -f "$IMG/base.img"
    mv -T "$tmp/base.img" "$IMG/base.img"
fi
chown root:root "$IMG/base.img"; chmod 644 "$IMG/base.img"
if [ ! -x "$BASE/runner/run.sh" ]; then
    curl -L --fail -sS -o "$tmp/runner.tar.gz" \
        "https://github.com/actions/runner/releases/download/v$RUNNER_VERSION/actions-runner-linux-x64-$RUNNER_VERSION.tar.gz"
    echo "$RUNNER_SHA256  $tmp/runner.tar.gz" | sha256sum -c -
    mkdir -p "$tmp/runner"
    tar -xzf "$tmp/runner.tar.gz" -C "$tmp/runner"
    rm -rf "$BASE/runner"
    mv -T "$tmp/runner" "$BASE/runner"
fi
chown -R root:root "$BASE/runner"
chmod -R go-w "$BASE/runner"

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
cat > /usr/local/libexec/codeql-vm/guard-up.sh <<'GUARD'
#!/usr/bin/env bash
set -euo pipefail
nft -f /etc/codeql-vm/egress-guard.nft
GUARD
cat > /usr/local/libexec/codeql-vm/require-guard.sh <<'GUARD'
#!/usr/bin/env bash
set -euo pipefail
# ExecStartPre inherits the VM network namespace. The firewall lives in the
# host namespace, so enter it explicitly (PID 1) before checking.
/usr/bin/nsenter -t 1 -n /usr/sbin/nft list table inet codeql_egress >/dev/null
[ "$(/usr/bin/nsenter -t 1 -n /usr/sbin/ip netns exec codeql-egress /usr/sbin/sysctl -n net.ipv4.ip_forward)" = 0 ]
[ "$(/usr/bin/nsenter -t 1 -n /usr/sbin/ip netns exec codeql-egress /usr/sbin/sysctl -n net.ipv6.conf.all.forwarding)" = 0 ]
GUARD
cat > /usr/local/libexec/codeql-vm/guard-watch.sh <<'GUARD'
#!/usr/bin/env bash
set -u
while sleep 30; do
    if ! nft list table inet codeql_egress >/dev/null 2>&1; then
        systemctl stop codeql-vm.service 2>/dev/null || true
        systemctl stop codeql-guard.service 2>/dev/null || true
        exit 1
    fi
done
GUARD
chmod 755 /usr/local/libexec/codeql-vm/*.sh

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
cat > /etc/systemd/system/codeql-guard.service <<'UNIT'
[Unit]
Description=Flint CodeQL host egress guard
Requires=codeql-netns.service
After=codeql-netns.service
[Service]
Type=oneshot
RemainAfterExit=yes
ExecStart=/usr/local/libexec/codeql-vm/guard-up.sh
ExecStop=-/usr/sbin/nft delete table inet codeql_egress
[Install]
WantedBy=multi-user.target
UNIT
cat > /etc/systemd/system/codeql-guard-watch.service <<'UNIT'
[Unit]
Description=Stop the CodeQL VM if the host guard disappears
Requires=codeql-guard.service
After=codeql-guard.service
[Service]
ExecStart=/usr/local/libexec/codeql-vm/guard-watch.sh
Restart=always
RestartSec=10
[Install]
WantedBy=multi-user.target
UNIT
cat > /etc/systemd/system/codeql-vm.service <<'UNIT'
[Unit]
Description=Flint CodeQL Rust self-hosted runner VM
Requires=codeql-netns.service codeql-egress.service codeql-guard.service codeql-forward-guard.service
After=codeql-netns.service codeql-egress.service codeql-guard.service codeql-forward-guard.service
[Service]
User=codeqlvm
Group=codeqlvm
SupplementaryGroups=kvm
NetworkNamespacePath=/run/netns/codeql-vm
ExecStartPre=+/usr/local/libexec/codeql-vm/require-guard.sh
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
CPUAffinity=0-15
IOSchedulingClass=best-effort
IOSchedulingPriority=7
[Install]
WantedBy=multi-user.target
UNIT

echo "== host guard rules (separate table, Docker untouched) =="
cat > /etc/codeql-vm/egress-guard.nft <<'NFT'
table inet codeql_egress {
    chain input {
        type filter hook input priority 0; policy accept;
        iifname "veth-egress" ct state established,related accept
        iifname "veth-egress" drop
    }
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
chmod 644 /etc/codeql-vm/egress-guard.nft

echo "== stopping the old user-level VM =="
runuser -u scr -- env XDG_RUNTIME_DIR=/run/user/1000 systemctl --user disable --now codeql-vm.service 2>/dev/null || true

echo "== enabling namespaces, egress and guard =="
systemctl daemon-reload
systemctl enable --now codeql-netns.service codeql-egress.service codeql-guard.service codeql-guard-watch.service
sleep 3

echo "== pre-run isolation checks =="
python3 -m http.server 18080 --bind 10.201.0.1 >/dev/null 2>&1 &
listener=$!
sleep 1
ip netns exec codeql-vm bash -c '
    set -e
    code=$(curl -m 10 -sS -o /tmp/codeql-meta.json -w "%{http_code}" -x http://10.200.0.1:3128 https://api.github.com/meta)
    [ "$code" = 200 ] || { echo "PROXY_HTTP_FAIL:$code"; exit 1; }
    python3 -c "import json; d=json.load(open(\"/tmp/codeql-meta.json\")); assert d.get(\"web\") and d.get(\"hooks\")"
    echo PROXY_GITHUB_RESPONSE_OK
    if timeout 3 bash -c "echo > /dev/tcp/10.201.0.1/18080" 2>/dev/null; then
        echo HOST_TCP_REACHABLE_FAIL; exit 1
    else
        echo HOST_TCP_BLOCKED
    fi
    deny=$(curl -m 5 -sS -o /dev/null -w "%{http_code}" -x http://10.200.0.1:3128 http://10.201.0.1:18080)
    [ "$deny" = 403 ] && echo PROXY_PRIVATE_DENIED || { echo "PROXY_PRIVATE_FAIL:$deny"; exit 1; }
'
kill "$listener" 2>/dev/null || true
listener=

echo "== automatic start disabled until tests pass =="
systemctl disable codeql-vm.service 2>/dev/null || true
echo "Isolation pre-checks passed. Start the runner for tests with: sudo systemctl start codeql-vm.service"
echo "After validation enable it with: sudo systemctl enable codeql-vm.service"
echo "Rollback: sudo $here/rollback.sh"
