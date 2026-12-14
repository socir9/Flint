# Matrix Caddy Static Integration

The public reverse proxy is Docker container `matrix-caddy-1` (`caddy:2`). It currently joins
`matrix_default` and `technolutions-proxy` and publishes TCP 80, 443, 8448, and 9443-9446. The
operator's Caddy adaptation has active listeners on 443, 8448, 9443, 9444, and 9446; 9445 is
reserved for Technolutions WordPress even though it is not an active site listener. Do not alter or
remove any existing port publication, network, route, or service.

The selected new listener is TCP 9447. The operator's read-only `ss` snapshot reported it free; the
router and UFW/Docker forwarding path have not been verified or changed.

## Persistent Compose Patch

Merge the following keys into the existing Matrix Compose service after confirming its service key
and current lists. Preserve all existing ports, volumes, environment entries, and networks. Add only
the 9447 publication and the shared external network:

```yaml
services:
  caddy:
    ports:
      # Keep every existing Caddy port entry; append this one.
      - "9447:9447/tcp"
    volumes:
      - ./orbitchat.caddy:/etc/caddy/orbitchat.caddy:ro
    networks:
      default: {}
      technolutions-proxy: {}
      orbitchat-proxy: {}

networks:
  orbitchat-proxy:
    external: true
    name: orbitchat-proxy
```

Create the shared network only after the operator reviews and approves the complete topology:

```sh
docker network create orbitchat-proxy
```

The OrbitChat Compose example connects only API, LiveKit, and MinIO to this network using unique
aliases `orbitchat-api`, `orbitchat-livekit`, and `orbitchat-minio`. Do not connect Synapse, MAS,
n8n, or unrelated containers. A one-off `docker network connect` is not persistent across Compose
recreation.

## Caddyfile Integration

Import the checked-in fragment at top level:

```caddyfile
import /etc/caddy/orbitchat.caddy
```

Inside the existing `ghostdrive.zapto.org` site, import `orbitchat_api` before the JTF fallback:

```caddyfile
import orbitchat_api
```

Keep all existing `/clarity/*`, `/ga/*`, `/gsc/*` handlers and the `JTF MCP gateway OK` fallback.
The API handler uses `handle /api/*`, not `handle_path`, so FastAPI receives `/api/v1/...`
unchanged. `/` and unmatched paths must continue to reach JTF.

The fixed public routes are:

| Public listener                     | Upstream                          | Ownership                                                     |
| ----------------------------------- | --------------------------------- | ------------------------------------------------------------- |
| `https://ghostdrive.zapto.org:443`  | `orbitchat-api:8000` for `/api/*` | Existing Caddy listener; no new port claim                    |
| `https://ghostdrive.zapto.org:9443` | `orbitchat-minio:9000`            | Existing Caddy listener, SNI route only                       |
| `https://ghostdrive.zapto.org:9447` | `orbitchat-livekit:7880`          | New Caddy listener and persistent `9447:9447/tcp` publication |

LiveKit's public URL is `wss://ghostdrive.zapto.org:9447`; signaling is on a dedicated port, not an
arbitrary URL path. Do not publish LiveKit 7880, API 8000, or MinIO 9000 directly. The MinIO
console 9001 remains disabled.

The storage site shares TCP 9443 with the existing `ghostdrive.dynamic-dns.net:9443` SNI site. The
checked-in fixture validates both hostnames on the same port and includes all existing JTF routes.
Port 9445 is not an OrbitChat candidate; it remains reserved for Technolutions WordPress.

## Local Validation and Production Gate

Validate the checked-in fixture only; it does not load or reload the real Matrix Caddyfile:

```sh
docker run --rm --network none \
  --volume "$PWD/infra:/repo/infra:ro" \
  caddy:2.10.2-alpine caddy validate \
  --config /repo/infra/network/tests/fixtures/matrix-caddyfile.caddy \
  --adapter caddyfile
```

Before any operator-approved reload, merge the patch into the actual Matrix Compose/Caddy files,
validate the complete adapted configuration in `matrix-caddy-1`, and externally verify `/`,
`/api/v1/health/ready`, all three existing routes, S3 SNI on 9443, and LiveKit WSS on 9447. No real
host Caddy configuration was changed or reloaded by this task. Manual UFW rules and router forwards
for new ports are documented in [`infra/network/README.md`](../network/README.md); no automation
creates them.
