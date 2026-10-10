# Test strategy

Backend retains unit/service, permission matrix, HTTP/WebSocket,
PostgreSQL/Redis/MinIO, LiveKit token, migration, concurrency and security tests
and its coverage gate. Contracts are validated independently of desktop code.

Previous client tests were removed with the client. Replacement validation is
pending implementation: session restoration/revocation, account isolation,
message retries, realtime ordering/replay/deduplication, private attachments,
permissions, media lifecycle and call teardown. Define actual headless UI
tests and Windows/Linux package acceptance with its selected technology.
Signing, updating and recovery need separate behavioral evidence if implemented.

Every public production function needs automated or documented platform coverage.
Endpoints/events/permissions require positive and negative cases; defects get
regression tests. Use isolated services and owned synthetic media. Do not infer
physical-device, GPU, portal or deployment acceptance from local synthetic checks.
Record actual commands, process exits, unrun checks and both Windows/Linux scope.

ScreenShare tests are under `screenshare/`: session/nonce/snapshot/download/call
regressions, synthetic media cancellation, updater rollback/trust, headless Slint
examples and explicit disposable-backend/two-peer synthetic PCM acceptance.
The ScreenShare workflow records child-process manifests on Windows/Linux.
Ignored live/signed fixtures and physical/installed-platform acceptance are
reported separately; default cargo tests do not establish those results.
