# Forwarding for the CodeQL egress namespace

## Diagnosis

- Global `FORWARD` policy is `DROP` (UFW `DEFAULT_FORWARD_POLICY="DROP"`). An `accept`
  rule in a separate nftables base chain cannot override that policy.
- Default route: `enp5s0` via `192.168.1.1`. `tailscale0` carries `100.64.0.0/10`.
- `DOCKER-USER` is empty and is reached from `FORWARD` before the final policy.
- `resolv.conf` inside the namespace points at `127.0.0.53`, which is not reachable
  there. dnsmasq uses `no-resolv` + explicit upstreams and Squid uses
  `dns_nameservers 10.200.0.1`, so neither depends on it. Ad-hoc tools must use
  `dig @10.200.0.1` or `dig @1.1.1.1`.

## Inspect first (sudo)

```bash
sudo iptables -S FORWARD
sudo iptables -S DOCKER-USER
sudo ip netns exec codeql-egress ip route
sudo ip netns exec codeql-egress nft list ruleset
```

`FORWARD` must contain `-j DOCKER-USER` before any explicit `DROP` rule. If it does
not, paste the output before applying the chain.

## Apply (sudo)

```bash
cd /tmp/flint-deploy/deploy/codeql-vm
sudo ./forward-guard.sh up
sudo iptables -S CODEQL-EGRESS
sudo iptables -S DOCKER-USER
```

## Verify (sudo)

```bash
# GitHub through Squid from the VM namespace: expect 200 and True True
sudo ip netns exec codeql-vm curl -m 15 -sS -o /tmp/meta.json -w '%{http_code}\n' -x http://10.200.0.1:3128 https://api.github.com/meta
sudo ip netns exec codeql-vm python3 -c 'import json; d=json.load(open("/tmp/meta.json")); print(bool(d.get("web")), bool(d.get("hooks")))'
# Private destination via proxy: expect 403
sudo ip netns exec codeql-vm curl -m 5 -sS -o /dev/null -w '%{http_code}\n' -x http://10.200.0.1:3128 http://192.168.1.16:80 || true
# TCP to the host must stay blocked
python3 -m http.server 18080 --bind 10.201.0.1 &
sleep 1
sudo ip netns exec codeql-vm bash -c 'timeout 3 bash -c "echo > /dev/tcp/10.201.0.1/18080" 2>/dev/null && echo HOST_REACHABLE_FAIL || echo HOST_TCP_BLOCKED'
kill %1
```

## Rollback (sudo)

```bash
sudo ./forward-guard.sh down
sudo iptables -S DOCKER-USER
```

## Persistence

`sudo ./forward-guard.sh install` installs `/usr/local/libexec/codeql-vm/forward-guard`
and `codeql-forward-guard.service`, loads the rules now, and reapplies them at boot
after Docker and UFW. `sudo ./forward-guard.sh uninstall` disables the unit, removes
the chain and deletes the installed files.
