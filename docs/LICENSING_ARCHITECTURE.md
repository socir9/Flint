# MinIO and Redis technical licensing architecture

Review date: 2026-07-13; project-license note updated 2026-12-14. This is a technical inventory and
replacement plan, not legal advice or a license-compliance conclusion. Every release path below still requires qualified legal review.
Flint is licensed under AGPL-3.0 (see the repository `LICENSE`); this review does not remove any
third-party notice.

## Component and delivery inventory

| Component           | Version/source in this repository                                                               | Runtime or build use                                                                                                                                     | Delivery model                                                                                                                                                                                                                                                           | Current technical boundary                                                                                                                                                                  |
| ------------------- | ----------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| MinIO Server        | Digest-pinned `minio/minio` in `compose.yaml`, `compose.test.yaml`, and backend CI              | Runtime object store for upload POSTs, metadata checks, malware-scan reads, downloads, deletion, readiness, and integration tests                        | Not copied into the API or desktop packages. Docker downloads the image when an operator starts the supplied Compose stack; CI downloads it as a test service. A recipient using the supplied Compose definition is therefore directed to acquire and run it separately. | AGPL-3.0 notice is preserved. The project's own AGPL-3.0 license matches this component, but distribution/source-offer treatment still requires qualified legal review.                         |
| MinIO Client (`mc`) | Digest-pinned `minio/mc` in both Compose files and backend CI                                   | One-shot bucket creation after the MinIO health check                                                                                                    | Not copied into OrbitChat packages. Docker downloads and runs it only for bootstrap/test, then it exits.                                                                                                                                                                 | AGPL-3.0 notice is preserved. Its bootstrap use remains part of the unresolved legal review.                                                                                                |
| MinIO Python SDK    | `minio==7.2.20` in `server/uv.lock`                                                             | `StorageAdapter` creates internal/public clients, checks the bucket, creates presigned POST policies, and stats/reads/deletes objects                    | Installed into `.venv` during the backend build and copied into the production API image; also installed in the backend test image. It is not in the Electron package.                                                                                                   | Inventory records Apache-2.0. The SDK notice remains in `THIRD_PARTY_NOTICES.md`; dependency counsel must still confirm the final notice set.                                               |
| Redis 8 server      | Digest-pinned `redis` (currently exercised as Redis 8.8.0) in both Compose files and backend CI | Runtime ephemeral state and fanout for rate limits, presence TTLs, typing throttles, publish/subscribe, outbox acceleration, readiness, and test cleanup | Not copied into API or desktop packages. Docker downloads the image when the supplied Compose stack or CI service starts. Persistence is explicitly disabled in the supplied configuration.                                                                              | Redis 8 offers the RSALv2/SSPLv1/AGPLv3 choices documented in `THIRD_PARTY_NOTICES.md`. No choice is made here; qualified legal review, a commercial agreement, or replacement is required. |
| Redis Python client | `redis==8.0.1` in `server/uv.lock`                                                              | RESP2 connection, pipeline, PING, PUBLISH/SUBSCRIBE, INCR, EXPIRE NX, TTL, SET EX/NX, GET, DELETE, SCAN, and MGET                                        | Installed into `.venv` and copied into the production API and test images; not in the Electron package.                                                                                                                                                                  | Inventory records MIT. It can technically remain when the server changes to a compatible implementation, subject to final dependency review.                                                |

The Electron client has no MinIO or Redis server/client dependency. It asks the API for a scoped
presigned upload target, performs the HTTP upload, and uses normal API/WebSocket contracts. The
server-specific code is concentrated in `server/src/orbitchat/adapters/storage.py`,
`server/src/orbitchat/adapters/redis.py`, and application resource wiring. Tests exercise real
services through the two Compose files and backend workflow rather than bundling either server.

## MinIO decision and replacement paths

No option below is approved by this document.

1. Obtain a written legal determination for the existing separate-process deployment and, if
   required, a commercial MinIO license. Record the approved distribution model and required
   notices before release.
2. Move production storage to an externally operated S3 service approved for the project's AGPL-3.0 use.
   Keep the current storage port, rename configuration from `minio_*` to provider-neutral
   `object_storage_*` keys with a documented transition, and implement the port with an approved
   S3 SDK. AWS S3 is one possible service target, not an automatic legal or commercial choice.
3. Replace the local object store with another S3-compatible server only after its server image,
   transitive packages, operational model, and license are reviewed. A protocol match alone is not
   enough to approve a replacement.

For either replacement path, remove `mc` bootstrap in favor of provider IaC/API provisioning,
retain fail-closed bucket readiness, and add provider contract tests for exact-size presigned POST,
content type, checksum/metadata visibility, read streaming, delete, timeout, and public/internal
endpoint behavior. Migrate stored objects with a manifest of key, size, checksum, and quarantine
state; verify the manifest before cutover and retain a rollback window. Do not delete the MinIO
notices until counsel confirms that no released artifact or retained distribution requires them.

## Redis 8 decision and replacement paths

1. Obtain a qualified written decision selecting an applicable Redis 8 license or commercial
   service agreement for the exact deployment/distribution model.
2. Replace the server with Valkey after technical and legal review of the selected Valkey image.
   OrbitChat uses only RESP2 and basic commands rather than Redis 8 modules. Valkey's official
   migration guidance states that existing Redis client libraries can use its RESP protocol, but
   it also warns that Redis 7.4+ persistence files are not compatible. OrbitChat's supplied Redis
   configuration disables RDB and AOF, so its presence, typing, rate-limit, and fanout keys are
   intentionally ephemeral and can be drained/recreated at cutover.
3. Use an externally managed compatible service whose contract and license are approved, keeping
   the same adapter and fail-closed behavior for security-sensitive rate limits.

A Valkey spike must replace the Compose/CI image and health command, run the complete real-service
backend and two-user integration suites, and explicitly verify every command listed in the table.
It must test restart behavior, multi-instance pub/sub, TTL accuracy, malformed-frame handling, and
rate-limit failure behavior. The MIT `redis-py` client may remain as a protocol client during the
spike, or be replaced separately after dependency review. Do not copy Redis 8 data files into
Valkey. Keep the Redis notice until the final shipped/deployed component set is legally approved.

## Required release decision record

Before release, record for each server: selected product/version/digest, who downloads or receives
it, whether OrbitChat supplies deployment automation, whether it is modified, the approved license
or commercial terms, required notices/source-offer steps, and the qualified reviewer/date. Until
that record exists, MinIO Server, `mc`, and Redis 8 remain release blockers.
