# Performance report

Review date: 2026-07-13. Result: **structural checks pass; runtime release gate not executed**.

## Measured candidate build

The unmerged client candidate reported a default renderer bundle of 418.26 kB minified / 134.09 kB
gzip plus 56.45 kB / 10.95 kB gzip CSS. The default JavaScript is below the documented 500 KiB gzip
per-route budget. React is 231.99 kB / 74.24 kB gzip; workspace is 23.05 kB / 6.84 kB, settings
17.40 kB / 5.55 kB, and call UI 13.74 kB / 4.33 kB. LiveKit is a separate lazy 507.94 kB /
131.97 kB gzip chunk and is absent from the default route.

Renderer E2E completed 5 workflows in 6.5-7.1 seconds in prior candidate runs. Hidden Electron/Xvfb
completed its single security/synthetic-media workflow in 30.1 seconds. These suite durations are
not cold-start, interaction-latency, frame-rate, or memory benchmarks.

## Inspected safeguards

- Message/member lists use bounded virtualization rather than rendering the complete history.
- Settings, friends, conversations, calls/media, and LiveKit are route/feature lazy-loaded.
- Realtime sequencing/deduplication uses bounded state and avoids polling.
- Stale requests, recording streams, media tracks, DOM attachments, and WebSocket listeners have
  cancellation/disposal paths covered by focused tests.
- Thumbnail-oriented attachment rendering and bounded upload queues avoid eager full-file UI work.

These findings apply to `agent/client`; they are not present in the current integrated client M0.

## Not measured

- Cold usable startup under 3 seconds on reference Windows and Ubuntu hardware.
- Interaction latency under 100 ms, scroll frame rate, message insertion, and channel switching.
- Long-history/long-session memory growth and bounded-cache behavior under production traffic.
- Participant-grid update cost, screen-share transition, image decode/thumbnail memory, and upload
  responsiveness under constrained CPU/network.
- Reconnect recovery latency and main-process responsiveness.

## Recommendation

Do not pass the performance release gate. After the real client is integrated, add reproducible
reference-hardware measurements, record percentile timings and peak/steady memory, exercise long
histories and participant grids, and retain machine-readable results. The bundle-size evidence and
structural safeguards are promising but insufficient for release acceptance.

