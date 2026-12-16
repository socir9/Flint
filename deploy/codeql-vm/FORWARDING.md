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
# Proxy uplink from the egress namespace: expect 200
sudo ip netns exec codeql-egress curl -m 10 -sS -o /dev/null -w '%{http_code}\n' https://api.github.com/meta
# DNS through dnsmasq: expect addresses
sudo ip netns exec codeql-egress dig +short @10.200.0.1 github.com
# Private destination via proxy: expect 403
sudo ip netns exec codeql-egress curl -m 5 -sS -o /dev/null -w '%{http_code}\n' -x http://10.200.0.1:3128 http://192.168.1.16:80 || true
```

Then repeat the VM-namespace proxy and TCP-block tests from the install preflight.

## Rollback (sudo)

```bash
sudo ./forward-guard.sh down
sudo iptables -S DOCKER-USER
```

## Persistence

The chain is not yet wired into `codeql-guard.service`. Once the `FORWARD` order is
confirmed, `forward-guard.sh up` belongs in the guard unit's `ExecStart` and
`forward-guard.sh down` in its `ExecStop`. Until then the rules are runtime-only.
