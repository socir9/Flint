# Caddy

No live host Caddyfile is present in this repository, and the public host currently serves an
unrelated Caddy gateway. The OrbitChat fragment is [orbitchat.caddy](orbitchat.caddy); it is not a
replacement Caddyfile.

Before installing, inspect the existing host configuration and preserve all existing site handlers.
Add a top-level import for the fragment file. Inside the existing `ghostdrive.zapto.org` site block,
add only `import orbitchat_api` so `/api/*` goes to the loopback API at `127.0.0.1:8000`; do not
replace the existing block or routes. The fragment adds separate automatic-TLS HTTPS listeners
`ghostdrive.zapto.org:8443` for LiveKit WebSocket signaling and
`ghostdrive.zapto.org:9443` for MinIO S3. The S3 route keeps the root path and original Host header;
S3 presigned signatures do not support path-prefix proxying. MinIO console `9001` has no route.

The fragment is generated from `infra/network/orbitchat_network/render.py`. After merging it with the
operator's existing Caddyfile, run `caddy validate` and inspect the adapted route configuration
before a controlled reload. The real host Caddy configuration, public certificate, and service
routing have not been inspected from this development workstation.
