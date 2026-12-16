#!/usr/bin/env bash
# Targeted forwarding for the CodeQL egress namespace. Adds a dedicated
# iptables chain reached from DOCKER-USER; the global FORWARD policy is not
# changed. Usage: forward-guard.sh up|down
set -euo pipefail
CHAIN=CODEQL-EGRESS
WAN=enp5s0

case ${1:-up} in
up)
    iptables -N "$CHAIN" 2>/dev/null || true
    iptables -F "$CHAIN"
    # Return traffic to the egress namespace.
    iptables -A "$CHAIN" -o veth-egress -m conntrack --ctstate ESTABLISHED,RELATED -j ACCEPT
    # Never reach the host, LAN, Tailscale, link-local or loopback.
    iptables -A "$CHAIN" -i veth-egress -d 10.0.0.0/8 -j DROP
    iptables -A "$CHAIN" -i veth-egress -d 172.16.0.0/12 -j DROP
    iptables -A "$CHAIN" -i veth-egress -d 192.168.0.0/16 -j DROP
    iptables -A "$CHAIN" -i veth-egress -d 100.64.0.0/10 -j DROP
    iptables -A "$CHAIN" -i veth-egress -d 169.254.0.0/16 -j DROP
    iptables -A "$CHAIN" -i veth-egress -d 127.0.0.0/8 -j DROP
    # Only the internet interface and only the ports the proxy needs.
    iptables -A "$CHAIN" -i veth-egress -o "$WAN" -p tcp -m multiport --dports 80,443 -j ACCEPT
    iptables -A "$CHAIN" -i veth-egress -o "$WAN" -p udp --dport 53 -j ACCEPT
    iptables -A "$CHAIN" -i veth-egress -o "$WAN" -p tcp --dport 53 -j ACCEPT
    # Everything else from the egress namespace is dropped.
    iptables -A "$CHAIN" -i veth-egress -j DROP
    iptables -C DOCKER-USER -j "$CHAIN" 2>/dev/null || iptables -I DOCKER-USER 1 -j "$CHAIN"
    ;;
down)
    while iptables -D DOCKER-USER -j "$CHAIN" 2>/dev/null; do :; done
    iptables -F "$CHAIN" 2>/dev/null || true
    iptables -X "$CHAIN" 2>/dev/null || true
    ;;
esac
iptables -S "$CHAIN" 2>/dev/null || true
