> Historical backend/shared report. Previous client references are retired;
> see [replacement integration](NEW_CLIENT.md). No acceptance of a new client is established here.

# Performance report

Measured 2026-07-13 on Windows 11 Pro 10.0.26200, Docker Desktop client/server 29.6.1, 64-bit host
with 64 GiB visible RAM. These are local observations, not reference-hardware release benchmarks.

## Results

- Fresh API-container restart to healthy: 6.45 s. Readiness included PostgreSQL, Redis, MinIO,
  upload scanner, and LiveKit.
- Warm readiness request, 30 samples: mean 11.45 ms, p50 7.85 ms, p95 11.60 ms, max 109.60 ms.
- Idle snapshot: API 104.7 MiB/1.71% CPU, PostgreSQL 56.52 MiB/2.79%, Redis 13.03 MiB/1.91%,
  MinIO 229.5 MiB/0.06%, LiveKit 22.52 MiB/0.13%. `docker stats --no-stream` was used.
- Production renderer real-stack flow (registration/login, refresh reload, WebSocket, friendship,
  message, PNG upload, logout): 1/1 in 7.3 s after API restart.
- Final Windows packaged process reached input-idle in 0.98 s and remained running for the hidden
  smoke. This is process readiness under test mode, not measured time to a visually usable login.
- Renderer E2E: 5/5 in 6.8 s. Hidden host Electron E2E: 1/1 in 33.7 s; hardened Linux container
  Electron E2E: 1/1 in 30.8 s. These are suite durations, not cold usable-startup metrics.
- Final renderer build: default chunks include React 231.99 kB/74.24 kB gzip and state 116.75
  kB/32.15 kB; LiveKit remains a separate lazy 507.94 kB/131.97 kB gzip chunk. Vite warns that
  the LiveKit chunk exceeds 500 kB minified, while its gzip size remains below the route budget.

## Structural review

Message/member lists are virtualized; route/media code is lazy; realtime replaces polling; upload
queues and caches are bounded; abort/disposal paths exist for requests, media tracks, WebSocket
listeners, and recordings. Focused tests cover sequencing, deduplication, reconnect, and cleanup.

## Not measured

No trustworthy isolated values were collected for time-to-login-screen of the final installer,
renderer FPS, long-history insertion/channel switching, sustained active-client memory, two-party
LiveKit track latency, screen-share transition, representative upload throughput, or precise
WebSocket/message percentile latency. No value is estimated. These require dedicated Windows and
Ubuntu reference VMs with an instrumented production server; the performance release gate remains
incomplete.
