# ScreenShare integration and delivery

Owner requests the newly supplied `screenshare/` client to replace OrbitChat's
old desktop application, keep the same backend, create and merge a PR into
`integration`, then publish the files needed by the deployed updater.

Use the supplied Rust/Slint UI, retain its original layout and use ScreenShare
as product name. Replace production demo login/chat with real backend adapters.
Preserve backend source, schemas, service configuration and database/storage.
Use canonical OpenAPI 0.8.0 and realtime v1; do not invent endpoints. Reuse
audited transport/updater primitives where useful, without retaining old UI.
Run network work off the Slint thread; account logout/revocation clears scoped
state. Authentication must use rotating cookies and protected remembered session
storage, not password persistence. Message identity mapping preserves server UUIDs,
retries are idempotent, events are sequenced and deduplicated, attachments use
authenticated streaming with exact size/hash checks. No fake contacts/calls in
production. Media joins use server-issued scoped LiveKit grants.

Ship version 0.2.0, higher than deployed 0.1.14, with compatible signed update
metadata and runtime packages. Validate signature, hashes, platform inventory,
readiness and rollback before updating the current feed. Keep historical releases
and backend services intact. Credentials remain outside Git, logs and artifacts.

Validate Windows and owned Linux headlessly, with synthetic accounts/media.
Separate local process evidence, hosted CI, packaging/signing, deployed readback
and physical-device acceptance. No visible host GUI or host media access.

Ruling: existing adapter interfaces are the integration boundary; keep the
supplied interface rather than redesigning the application. Release/update
compatibility is part of this task because publication is explicitly authorized.
