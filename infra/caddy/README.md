# Matrix Caddy Integration

The production reverse proxy is the container `matrix-caddy-1` (`caddy:2`), not a host systemd
service. It currently joins `matrix_default` and `technolutions-proxy`, and publishes TCP 80, 443,
8448, and 9443-9446. The n8n Caddy container owns 8443. Matrix LiveKit owns 7881/TCP and
50000-50100/UDP. Do not change or stop those services.

The currently observed `ghostdrive.zapto.org` site serves these existing routes:

```caddyfile
handle_path /clarity/* {
	reverse_proxy clarity-mcp-gateway:8001
}
handle_path /ga/* {
	reverse_proxy ga-mcp-gateway:8002
}
handle_path /gsc/* {
	reverse_proxy gsc-mcp-gateway:8003
}
handle {
	respond "JTF MCP gateway OK" 200
}
```

Keep all of them. Import the OrbitChat `/api/*` handler before the fallback `handle`; it uses
`handle`, not `handle_path`, so FastAPI receives `/api/v1/...` unchanged. `GET /` must continue to
serve JTF.

## Persistent Proxy Network

Create `orbitchat-proxy` once, then merge this minimal patch into the existing Matrix Compose file.
Assuming the Compose service key is `caddy` (confirm it locally first):

```yaml
services:
  caddy:
    environment:
      ORBITCHAT_CADDY_LIVEKIT_TLS_PORT: ${ORBITCHAT_CADDY_LIVEKIT_TLS_PORT:?choose after inspecting Caddy}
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

Retain every current Caddy network, volume, and environment entry; merge these keys instead of
replacing existing lists. Copy the checked-in OrbitChat fragment beside the Matrix Compose file as
`orbitchat.caddy` for the read-only bind mount. Do not add the external network to Synapse, MAS, n8n,
or unrelated Matrix services. A one-time `docker network connect` is insufficient because it will
not survive Compose recreation.

After the operator reviews the patch, the one-time network creation is:

```sh
docker network create orbitchat-proxy
```

The OrbitChat Compose example joins API, LiveKit, and MinIO to both its internal backend network and
this external bridge. Their only Caddy-facing aliases are `orbitchat-api`, `orbitchat-livekit`, and
`orbitchat-minio`; upstreams are `http://orbitchat-api:8000`, `http://orbitchat-livekit:7880`, and
`http://orbitchat-minio:9000`. These are container DNS names, never loopback addresses.

## Caddyfile Patch

Import [`orbitchat.caddy`](orbitchat.caddy) at top level in the container's Caddyfile:

```caddyfile
import /etc/caddy/orbitchat.caddy
```

Inside the existing
`ghostdrive.zapto.org` site, before the JTF fallback, insert:

```caddyfile
import orbitchat_api
```

Do not replace the site or its existing `/clarity/*`, `/ga/*`, `/gsc/*`, or fallback handlers. The
snippet forwards the full `/api/*` path, and JTF continues serving `/` and unmatched paths.

The fragment uses the same Caddy container for TLS SNI listeners. Port 9443 is already published by
`matrix-caddy-1` and may host OrbitChat S3 beside the existing `ghostdrive.dynamic-dns.net:9443`
site, but this needs validation against the complete active Caddyfile before deployment. Its
upstream is the Docker alias `orbitchat-minio:9000`; there is no MinIO Console route and
`MINIO_BROWSER=off` disables the console.
The isolated fixture includes a synthetic `ghostdrive.dynamic-dns.net:9443` site to validate
same-port SNI syntax only; it does not verify the real Matrix S3 upstream or active Caddy config.

LiveKit signaling requires a separate dedicated WSS TLS endpoint. 8443 is n8n-owned. The only
candidate slots are the existing Matrix Caddy listener ports 9444-9446; none is declared free until
the active configuration is inspected for existing sites/routes. Select one host-verified value,
set `ORBITCHAT_CADDY_LIVEKIT_TLS_PORT` in both the Matrix Caddy environment and OrbitChat production
environment, and build the client CSP with that exact WSS origin. Do not route LiveKit through an
arbitrary URL path.

Before any operator-approved reload, validate the fully merged Matrix Caddyfile, then externally
check `/`, `/api/v1/health/ready`, `/clarity/*`, `/ga/*`, and `/gsc/*`. No active host Caddyfile was
available to this workstation; this guide and the isolated Caddy fixture are not live-host
acceptance.
