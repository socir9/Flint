#!/usr/bin/env bash
# Targeted forwarding for the CodeQL egress namespace.
# Usage: forward-guard.sh up|down|install|uninstall
# The global FORWARD policy is never changed.
set -euo pipefail
CHAIN=CODEQL-EGRESS
WAN=${WAN:-enp5s0}
SERVER_SRC=10.201.0.2/32
UNIT=/etc/systemd/system/codeql-forward-guard.service
SELF=/usr/local/libexec/codeql-vm/forward-guard

require_wan() {
    ip link show "$WAN" >/dev/null 2>&1 || { echo "FAIL: interface $WAN does not exist"; exit 1; }
    default=$(ip route show default | awk '{print $5; exit}')
    [ "$default" = "$WAN" ] || { echo "FAIL: default route is '$default', expected $WAN"; exit 1; }
    echo "OK: $WAN is the default-route interface"
}

apply() {
    require_wan
    iptables -N "$CHAIN" 2>/dev/null || true
    iptables -F "$CHAIN"
    iptables -A "$CHAIN" -o veth-egress -d "$SERVER_SRC" -m conntrack --ctstate ESTABLISHED,RELATED -j ACCEPT
    for net in 10.0.0.0/8 172.16.0.0/12 192.168.0.0/16 100.64.0.0/10 169.254.0.0/16 127.0.0.0/8; do
        iptables -A "$CHAIN" -i veth-egress -s "$SERVER_SRC" -d "$net" -j DROP
    done
    for dns in 1.1.1.1 9.9.9.9; do
        iptables -A "$CHAIN" -i veth-egress -s "$SERVER_SRC" -o "$WAN" -p udp -d "$dns" --dport 53 -j ACCEPT
        iptables -A "$CHAIN" -i veth-egress -s "$SERVER_SRC" -o "$WAN" -p tcp -d "$dns" --dport 53 -j ACCEPT
    done
    iptables -A "$CHAIN" -i veth-egress -s "$SERVER_SRC" -o "$WAN" -p tcp -m multiport --dports 80,443 -j ACCEPT
    iptables -A "$CHAIN" -i veth-egress -s "$SERVER_SRC" -j DROP
    iptables -C DOCKER-USER -j "$CHAIN" 2>/dev/null || iptables -I DOCKER-USER 1 -j "$CHAIN"
    iptables -S "$CHAIN"
}

remove() {
    while iptables -D DOCKER-USER -j "$CHAIN" 2>/dev/null; do :; done
    iptables -F "$CHAIN" 2>/dev/null || true
    iptables -X "$CHAIN" 2>/dev/null || true
    echo "removed $CHAIN and its DOCKER-USER jump"
}

install_unit() {
    install -d -m 755 /usr/local/libexec/codeql-vm
    install -m 755 "$0" "$SELF"
    cat > "$UNIT" <<'UNIT'
[Unit]
Description=Flint CodeQL egress forwarding guard
After=docker.service ufw.service network-online.target
Wants=network-online.target
[Service]
Type=oneshot
RemainAfterExit=yes
ExecStart=/usr/local/libexec/codeql-vm/forward-guard up
ExecStop=/usr/local/libexec/codeql-vm/forward-guard down
[Install]
WantedBy=multi-user.target
UNIT
    systemctl daemon-reload
    systemctl enable --now codeql-forward-guard.service
    systemctl --no-pager --full status codeql-forward-guard.service | head -12
}

uninstall_unit() {
    systemctl disable --now codeql-forward-guard.service 2>/dev/null || true
    rm -f "$UNIT"
    systemctl daemon-reload
    rm -f "$SELF"
    echo "uninstalled codeql-forward-guard.service"
}

case ${1:-up} in
    up) apply ;;
    down) remove ;;
    install) install_unit ;;
    uninstall) uninstall_unit ;;
    *) echo "usage: $0 up|down|install|uninstall"; exit 2 ;;
esac
