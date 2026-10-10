# Building OrbitChat

## Existing backend

```sh
docker build -f server/Dockerfile -t orbitchat-api:local server
docker build -f server/Dockerfile.test -t orbitchat-backend-test:local server
```

Use existing locked backend dependencies and Docker caching. See
[development](DEVELOPMENT.md) for tests and contract export. Backend build
and deployment do not depend on `client/`.

## ScreenShare desktop

```sh
cargo test --workspace --locked --manifest-path screenshare/Cargo.toml --all-targets
cargo build --workspace --locked --release --manifest-path screenshare/Cargo.toml
```

See [platform dependencies and scope](../screenshare/README.md) and
[signed packaging](../screenshare/packaging/RELEASE.md). Existing backend/API
contracts are unchanged. Headless probes access no host media or GUI.
