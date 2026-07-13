# Test strategy

Backend: unit/service, permission matrix, HTTP/WebSocket, PostgreSQL/Redis/MinIO, LiveKit token, migration, concurrency and security tests. Client: unit/component/state/IPC/security/reconnect/upload/recording/accessibility, renderer/Electron E2E, packaging and fake media. System: OpenAPI/event schema, two-user E2E, clean Docker start, empty migration, LiveKit smoke, Windows/Linux builds and artifact validation.

Every public production function needs an automated test or documented platform test; endpoints/events/permissions require positive and negative coverage. Defects get regression tests. Auth/authz/session rotation/idempotency/event sequencing/deduplication/IPC validation require full branch coverage. Aim for meaningful backend 90% and client business logic 85%; do not manufacture coverage or use snapshots as behavioral substitutes.
