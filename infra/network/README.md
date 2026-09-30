# Static Production Network Configuration

OrbitChat does not manage router mappings, firewall rules, gateway discovery, leases, or host
services. The `orbitchat-network` tool only validates the fixed port plan and renders static Caddy
and LiveKit configuration. It has no commands that change host or router state.

## Operator-Provided Host Snapshot

The following read-only facts were supplied by the operator on 2026-09-30; this workstation did not
inspect or modify the production host:

| Item                        | Supplied value                                                           |
| --------------------------- | ------------------------------------------------------------------------ |
| Default gateway / interface | `192.168.1.1` / `enp5s0`                                                 |
| Host firewall               | UFW active; incoming deny, outgoing allow, routed deny                   |
| firewalld                   | Not installed                                                            |
| Existing Caddy publications | TCP 80, 443, 8448, 9443-9446                                             |
| Active Caddy listeners      | TCP 443, 8448, 9443, 9444, 9446                                          |
| Host listener snapshot      | TCP 9447 and 7883 free; UDP 7882 free                                    |
| 9445                        | Published by Caddy, but reserved for Technolutions WordPress; do not use |

`FREE_ON_HOST_AT_INSPECTION` only describes the supplied `ss` snapshot. It does not prove that UFW,
Docker forwarding, the router, or an external path is ready.

## Static Port Plan

| Purpose              | Public port                   | Path                                                    | Required operator action                                         |
| -------------------- | ----------------------------- | ------------------------------------------------------- | ---------------------------------------------------------------- |
| API and realtime     | TCP 443                       | Existing `matrix-caddy-1` to `orbitchat-api:8000`       | Preserve existing Caddy/router setup; add no new ownership claim |
| MinIO S3             | TCP 9443                      | Existing `matrix-caddy-1` SNI to `orbitchat-minio:9000` | Preserve existing Caddy/router setup; add no new ownership claim |
| LiveKit signaling    | TCP 9447                      | New Matrix Caddy listener to `orbitchat-livekit:7880`   | Persist Caddy publication, manual UFW review, and router forward |
| LiveKit RTC fallback | TCP 7883                      | Direct Docker publication                               | Manual UFW review and router forward                             |
| LiveKit UDP mux      | UDP 7882                      | Direct Docker publication                               | Manual UFW review and router forward                             |
| TURN                 | Disabled / `TURN_TLS_BLOCKED` | None                                                    | Do not share the existing coturn service                         |

Foreign reservations include n8n TCP 8443, Matrix LiveKit TCP 7881 and UDP 50000-50100, coturn TCP/UDP
3478 and UDP 49160-49259, Technolutions TCP 9445, and the existing Matrix Caddy listeners. None may
be reassigned, deleted, or described as OrbitChat-owned.

## Validate and Render

Run these repository-only commands from the checkout root. They do not contact the host, router, or
firewall and do not start services:

```sh
uv run --project infra/network --locked orbitchat-network validate
uv run --project infra/network --locked orbitchat-network render-livekit
uv run --project infra/network --locked orbitchat-network render-caddy
docker compose --env-file deploy/server.env.example --env-file deploy/network.env.example \
  --file compose.production.example.yaml config --quiet
```

The checked-in `deploy/livekit.production.example.yaml` matches the renderer and pinned
`livekit/livekit-server` image digest (`v1.13.3`). It sets `rtc.tcp_port: 7883`, the single-port
`rtc.udp_port: 7882` mux, and `turn.enabled: false`; it does not set a UDP range. The image's
`livekit-server ports --config /etc/livekit.yaml` command can parse and inspect that config without
starting the SFU. LiveKit's `rtc.use_external_ip: true` requires outbound STUN access for that check.

## Manual UFW and Router Work

After separate operator review, these are example UFW commands for the three new OrbitChat host
ports. They are documentation only; no command is run by application code or by this task:

```sh
sudo ufw allow 9447/tcp comment 'OrbitChat LiveKit signaling'
sudo ufw allow 7883/tcp comment 'OrbitChat LiveKit RTC TCP fallback'
sudo ufw allow 7882/udp comment 'OrbitChat LiveKit UDP mux'
sudo ufw status verbose
```

UFW's IPv4/IPv6 behavior follows `/etc/default/ufw` (`IPV6=yes` enables matching IPv6 rules). Verify
that setting and the effective policy on the host. Do not change the existing UFW policy or foreign
rules for this deployment.

Docker's published-port DNAT can route packets before UFW's normal `INPUT`/`OUTPUT` rules. Therefore
the UFW allow rules and `ufw status` alone do not prove that Docker-published 7883/TCP and 7882/UDP
are protected or reachable as intended. Inspect the host's actual Docker firewall backend and
forwarding path, preserve Docker and UFW chains, and verify exposure from an independent network
vantage. This repository deliberately installs no `DOCKER-USER` rules and changes no Docker daemon
settings.

Configure these router forwards manually to the production server's actual LAN address (not
provided here):

| Protocol/port | Forward target                   |
| ------------- | -------------------------------- |
| TCP 9447      | `<ORBITCHAT_SERVER_LAN_IP>:9447` |
| TCP 7883      | `<ORBITCHAT_SERVER_LAN_IP>:7883` |
| UDP 7882      | `<ORBITCHAT_SERVER_LAN_IP>:7882` |

Inspect existing 443/TCP and 9443/TCP router rules; do not create duplicates if the working Matrix
Caddy forwards already cover them. `192.168.1.1` is the gateway, not an assumed OrbitChat host
address. Router forwards and external reachability are not verified by the listener snapshot.

## Exposure Boundaries

Only Caddy receives the public API, storage, and LiveKit signaling requests. Do not publish API
8000, MinIO 9000/9001, PostgreSQL 5432, Redis 6379, ClamAV 3310, or LiveKit's internal signaling 7880. LiveKit RTC alone is published directly on 7883/TCP and 7882/UDP. TURN remains disabled until
a separate domain, certificate, authentication design, and port plan are reviewed.
