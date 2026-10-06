# Architecture

The canonical desktop client is Rust with Slint UI. Rust owns HTTP sessions,
authenticated WebSocket/reconnect state, application state, native GStreamer
playback/recording and the LiveKit Rust SDK. Native C/C++ libraries are bundled
dependencies; the shipped client does not require Node, Electron or Python.

The server remains a modular FastAPI monolith: domain services are separated from
HTTP/WebSocket, SQLAlchemy/PostgreSQL, Redis, MinIO and LiveKit adapters. LiveKit
owns the SFU; the server authorizes scoped room tokens. Shared schemas and permission
contracts remain in `contracts/`. Android is deferred.

The existing native updater uses signed schema-2 Ed25519 metadata, embedded public
trust, bounded HTTPS downloads, verified staging and an independent helper. A
transaction remains recoverable until the new process acquires its profile and
acknowledges Slint initialization. Windows swaps a portable installation; Arch
uses real pacman under narrowly scoped polkit authorization, then restarts as the
original account. Installation locks serialize updates across profiles.

See [native release operations](../client/docs/verification/rust-production-release.md)
for the canonical unsigned/sign/verify/package/metadata/publish flow, rotation,
rollback and credential boundary. Historical Electron ADRs describe the retired
client and are not the current runtime architecture.
