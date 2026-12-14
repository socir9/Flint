# RAM attachment playback and large transfers

Implemented against `integration` at `f783730a79a4d20e04cb6407f627e7ae8d49e1f3`.
The original attachment and its verified SHA-256 remain unchanged.

## User behavior

Play on a remote video/audio attachment opens a revocable loopback source rather
than downloading an original to the attachment cache. Compressed source blocks
use a 16 MiB LRU in RAM, plus bounded active response/decoder buffers. No media
spool or original preview file is created for streaming. First-frame/probe output
also uses a bounded RAM pipe. This limit is the source cache budget, not a claim
that the entire native decoder/UI uses only 16 MiB.

Pause stops further source reads at a block/chunk boundary. Close, logout,
conversation change or removal of the message cancels the source and drops its
RAM. End of playback clears the source cache; Android releases its native player.
Replay obtains bytes again. An explicit Download still saves and verifies the
complete original. Desktop selects the destination before a network download,
stages privately on that filesystem and publishes by rename after verification.

Visible image thumbnails retain their existing disk-cache behavior. Audio/video
originals are no longer automatically downloaded for row previews or copied into
the outgoing-preview cache after upload.

## Fast startup across formats

`GET /uploads/{id}/playback` authorizes a READY attachment and returns the size,
representation ETag, mode and block size. Every block request rechecks access.
`GET /uploads/{id}/playback/content` accepts a single Range of at most 1 MiB and
returns `206`, `Content-Range`, the representation ETag and `X-Block-SHA256`.
Clients verify each block before exposing it to their decoder. The representation
ETag is distinct from the original file's whole SHA-256.

For MP4-family containers the backend reads top-level atom headers and at most
8 MiB of movie index. If `moov` follows media data, a virtual faststart layout
moves that index to the beginning and fixes `stco`/`co64` offsets in RAM. Original
storage bytes and the download endpoint are untouched. MP4, MOV, MP4-contained
M4V, 3GP, 3G2, M4A and M4B use the same container-aware implementation; extensions
alone never determine whether rewriting is safe. Already optimized, fragmented,
compressed, oversized or unsupported indexes use native Range seeking instead.

MKV, WebM, AVI, MPEG/TS, FLV, OGV, ASF/WMV and supported audio containers can seek
their native indexes through Range requests. Elementary M4V/M2V streams also have
explicit safe demuxers; a missing duration permits playback without claiming a
known seekable timeline.

Android requests `compatible=true`. A bounded FFprobe check selects original
streaming for conservatively supported containers/codecs. Otherwise
`GET /uploads/{id}/playback/transcode?start=...&quality=720` produces H.264/AAC
fragmented MP4 in flight. Its initialization metadata precedes media fragments,
so decoding starts without waiting for a whole conversion. Seek restarts this
stream at the selected timestamp. The endpoint accepts 480/720/1080 quality
profiles; automatic adaptive-bitrate switching/HLS playlists are not implemented.
This fallback can change picture quality; the original remains downloadable.
It uses at most two concurrent conversion jobs, no media spool, private storage
authority and explicit input demuxer/protocol/allocation limits. Response-level
ownership kills/reaps the process even if sending headers fails before the first
body chunk. A file must still be valid and decodable by the installed FFmpeg.

Backend images now include FFmpeg/FFprobe. Client playback and the backend update
must be deployed together; there is no silent full-file download fallback when
the new streaming API is absent. Only loopback `127.0.0.1` gains Android cleartext
permission. API/storage credentials never enter decoder arguments on the client.

## Transfer changes

- Multipart signs batches and runs two streamed parts concurrently under a global
  transfer budget. Playback has a separate reserved HTTP lane.
- Whole SHA-256 and each negotiated part's Content-MD5 are calculated in one read
  pass. The fingerprint handles short reads and part-boundary crossings. A server
  negotiating another geometry retains the bounded per-part compatibility path.
- Durable partial-download checkpoints occur every 64 MiB or five seconds,
  whichever comes first, including a stalled stream with dirty data. UI progress
  uses a separate clock. A crash can require retransferring uncommitted bytes.
- Original API download reads use 256 KiB rather than one thread dispatch per
  64 KiB. Final whole-file verification and cancellation/account boundaries remain.

## Verification

Source tests cover bounded cache/first-block startup, pause, revocation, corrupt
blocks, cleanup, the real FFmpeg RAM input, short-read part fingerprints, indexed
MP4 relocation and 64-bit offsets, native/compatible real media formats, process
cleanup before first response iteration, existing transfers and backend auth.
Process receipts from the existing headless runner live locally under
`screenshare/artifacts/ram-streaming/`; generated logs/binaries are not committed.
See `docs/verification/ram-playback-test-evidence.json` for outcomes and limits.

No production deployment, signed release or physical-device acceptance is part
of this code change. Windows and a full Android APK/device run require their
respective build/test environments.
