# Native client architecture

The canonical architecture is Rust actors/typed HTTP/WS state, compiled Slint
views, native GStreamer/libwebrtc and the independent signed updater helper.
See [RUST_CLIENT.md](native/docs/RUST_CLIENT.md) and
[final migration coverage](docs/verification/rust-final-coverage.md).
Account/profile/epoch boundaries, bounded persistent drafts, permission-guarded
canonical UI refresh, native PTT and visibility-gated read receipts are covered
by native software tests. No React/Electron application runtime remains.

The following is preserved historical architecture/measurement evidence from
the retired implementation. It is not a current build path or native PASS.

## Historical React/Electron architecture

Linux uses Electron 43's native Wayland session default, with a narrowly scoped
fallback for launchers supplying only WAYLAND_DISPLAY and an explicit user X11
override. The window maps after the renderer document loads; native Wayland can
otherwise stall waiting for ready-to-show on a hidden surface. The additional
Arch pacman target bundles the existing Electron runtime; see [the Arch guide](docs/ARCH_LINUX.md).

The application retains the modular-monolith API and existing LiveKit SDK. No privileged Electron objects enter the renderer. Architecture reference: ../docs/ARCHITECTURE.md.

| Context                         | Responsibility                                                                                     | Limits and cleanup                                                                                                                                                       |
| ------------------------------- | -------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| React renderer                  | State, virtualized views, light formatting, asynchronous API orchestration                         | Collection mapping: four workers with a macrotask yield every eight items. HTTP: six active calls, 128 queued, 30-second abort timeout.                                  |
| Preload                         | Validate typed allowlisted IPC and return minimal results                                          | No generic filesystem, process, shell or GPU object exposure.                                                                                                            |
| Electron main                   | Async filesystem and OS coordination, sanitized GPU summary                                        | Existing native file reads are 1 MiB chunks and close file descriptors in finally. GPU query is coalesced once per application and resolves unknown after three seconds. |
| Worker thread / utility process | Future measured CPU-heavy workloads                                                                | No new worker is justified by the measured fan-out defect. Moving an unbounded request burst to main would not solve it.                                                 |
| Backend                         | Storage authorization, image decoding, content inspection, profile persistence and realtime outbox | Avatar: PNG/JPEG, 5 MiB, max 4096px per side, decoder verification/load in a thread; SQL authorization remains in the API request transaction.                           |

Uploads reserve two concurrent slots, with eight queued requests. The slot covers native reads, Blob construction, asynchronous WebCrypto hashing and storage upload. Cancellation is checked between native chunks, before queue admission and after hashing; request/storage I/O receives AbortSignal. Upload lifetime is capped at 120 seconds. Session clear aborts outstanding API work and creates a new session cancellation scope. Queued work rejects visibly when full. Promise.all remains only for small fixed sets and bounded workers.

## Measurements

Before implementation: Windows win32, Node 24.19.0; actual transpiled ApiClient.listServers, 100 communities, empty channels/members, simulated 2ms transport: 301 requests total, peak 300 concurrent, 60.109ms total, maximum heartbeat gap 23.804ms. This is a controlled JavaScript-path measurement, not a claim about Electron renderer or Linux timings. The supported CI runtime is Node 22. After implementation, same Windows runtime/scenario: 301 requests, peak 6 concurrent, 784.745ms total, maximum heartbeat gap 16.106ms. This limits server load and reduces the observed longest event-loop gap, but increases total completion time substantially; it is not a throughput improvement. Windows timer granularity and bounded transport concurrency affect this synthetic result. Native Electron performance was not measured in this verification.

## Profile and overlays

One provider-owned sibling portal escapes transformed/clipped app ancestors. Semantic stack layers and modal inert state govern focus and interaction. Nested overlays register and unregister; only the top overlay handles Escape/outside clicks. The current member profile is selected by ID, so profile state changes update an open overlay.

Avatar selection uses the existing upload service; PATCH users/me assigns its immutable READY storage ID. user.profile_updated is persisted in the same transaction and delivered to authorized related accounts. Realtime sequencing precedes cache normalization. The existing profile reducer updates friends, requests, conversations, messages, members and session. Avatar components fetch authenticated bytes and own/revoke their Blob URLs; initials remain through loading and errors.

## Media evidence

GPU diagnostics use a narrow validated IPC response. Feature availability does not prove the active codec's hardware path. The LiveKit driver intersects browser send capabilities with SDK support checks, prefers AV1 when compatible, and configures a supported VP8/H264 backup. When GPU encoding is unavailable, a compatible basic codec is preferred to avoid expensive software AV1. The SDK negotiates final codecs; outgoing RTP codec stats report the actual sending codec where available. Encoder implementation and power-efficiency hints are separate from hardware confirmation, which remains unknown. Stats requests are coalesced.

Sources: https://www.electronjs.org/docs/latest/api/app ; https://www.electronjs.org/docs/latest/api/structures/gpu-feature-status/ ; https://docs.livekit.io/transport/media/advanced/ ; installed livekit-client 2.20.1 options/LocalTrack types. Current web documentation can describe a newer SDK; installed types govern implementation.

Diagnostics remain accessible in the active call device dialog. Media tiles are enabled only once a publication has an actual track, preventing attachment before subscription. In the verified two-account Linux run, VP8/libvpx was negotiated with GPU video features unavailable. Native Windows negotiated AV1/libaom while GPU video features were available; neither result establishes hardware encoding or decoding. Realtime normal closure uses browser-valid 1000 and transport failures use application code 4002.
