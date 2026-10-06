# Test strategy

Backend: unit/service, permission matrix, HTTP/WebSocket, PostgreSQL/Redis/MinIO, LiveKit token, migration, concurrency and security tests. Client: Rust state/security/reconnect/upload/media lifecycle, actual headless Slint callbacks/pixels, Windows portable extraction/start and Arch pacman install/start/uninstall. System: OpenAPI/event schema, two-account HTTP/WebSocket/private uploads, actual synthetic LiveKit PCM/video frame assertions, Compose validation and package dependency/inventory checks.

Every public production function needs an automated test or documented platform test; endpoints/events/permissions require positive and negative coverage. Defects get regression tests. Auth/session/logout, account isolation, realtime reconnect/dedup, private attachments, updater verification/rollback, media lifecycle/call cleanup and permission/security failures retain behavioral coverage. Backend coverage policy remains. The historical client 85% numerical/branch tooling gate is an explicit post-merge follow-up (#125), not a reason to retain Electron; no required behavioral test was removed to evade it.

Release acceptance builds genuine native N/N+1 packages and drives the actual
Slint controller, HTTPS feed, updater helper, package manager and real restarted
process. Tamper/hash/signature, unavailable feed, incomplete stage, helper/startup
failure, locked files and interrupted recovery are distinct assertions. Fixture
trust is compile-time and labelled; production Authenticode requires actual
operator credentials and OS verification, never a substitute production PFX.

Current task validation is local only: Windows x2, owned Arch/Docker x2 and
controlled service integration x2 on the exact clean committed SHA. Hosted CI
is NOT USED FOR VALIDATION, including any automatic push-triggered run. Do not
infer physical device/GPU/Wayland acceptance from synthetic/headless checks.
