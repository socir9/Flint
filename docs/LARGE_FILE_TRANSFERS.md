# Resumable file transfers, protocol 2

Protocol 2 adds ordinary attachments without replacing the legacy POST/complete API.
Deploy migrations through **20261013_0016** and the backend before updating Flint.
New Flint uses multipart for attachments of at least 16 MiB; a server without v2
falls back to legacy POST up to the S3 single-object request capacity of 5 GiB.
Larger transfers require protocol 2. Avatars, voice and small attachments keep
their existing validation and legacy behavior.

**Scanner policy is disabled.** No scanner is invoked by protocol 2; it reports
`not_scanned`. Multipart preparation refuses another scanner policy rather than
silently bypassing it. The standard production env already sets
`ORBITCHAT_MALWARE_SCANNER_MODE=disabled`; the optional scanner profile is not part
of a standard start. This task neither installs nor starts an antivirus.

## Wire protocol

All API routes use normal bearer authentication and current target permissions.
All IDs, nonces and object keys are generated/validated separately from filenames.

| Method/path under `/api/v1` | Behavior |
| --- | --- |
| POST `/uploads/multipart` | Legacy prepare fields plus stable `client_nonce` and optional `part_size`; returns 201 with protocol 2, legacy upload metadata, transfer state, geometry and storage-confirmed parts. Reusing a nonce with another selection is 409. |
| GET `/uploads/{id}/multipart` | Owner and current send permissions required; lists authoritative MinIO parts while uploading, verification progress thereafter. |
| POST `/uploads/{id}/multipart/parts` | `numbers` contains up to 32 unique part numbers; returns short-lived PUT URLs with expiry. Optional `retry_reason` is telemetry only. |
| POST `/uploads/{id}/multipart/finalize` | Idempotent 202; records a durable verification task. No file body or storage RPC in this request. |
| DELETE `/uploads/{id}/multipart` | Cancels an unfinished transfer; bounded worker cleanup aborts parts and removes the unpublished object. Ready files use the existing delete/message lifecycle. |
| GET `/uploads/{id}/content` | Existing authorized Range response plus strong `ETag: "sha256:<digest>"`. Matching If-Range permits a single range; a mismatch yields the full body. |

`transfer_state` is `uploading`, `verifying`, `ready`, `failed`, or `cancelled`.
Existing upload states remain `pending`, `quarantined`, `ready`, `rejected`,
`expired`, `deleted`; no old response enum or realtime-v1 shape changes.
An attachment cannot be used in a message or downloaded before READY.

```mermaid
sequenceDiagram
    participant C as Flint
    participant A as API
    participant S as MinIO
    participant W as Verification worker
    C->>A: Prepare with size, SHA-256 and stable nonce
    A->>S: CreateMultipartUpload on a unique private key
    C->>A: Query confirmed parts / renew part URLs
    C->>S: UploadPart, Content-MD5, streamed from disk
    C->>A: Finalize
    A-->>C: 202, verifying
    W->>S: ListParts, validate geometry, CompleteMultipartUpload
    Note over S: Old UploadPart URLs now return NoSuchUpload
    W->>S: Read frozen object once, stream SHA-256
    W->>A: Commit READY after size/hash checks and lease fencing
    C->>A: Poll authenticated progress until ready
```

The final multipart ETag is never used as a whole-file SHA-256. Flint supplies
Content-MD5 on each part; MinIO checks transport integrity. The backend checks
contiguous part numbers and exact individual sizes, then hashes the final object.
Completed multipart authority cannot replace that unique object. No POST or
general PUT URL is issued for its key. Concurrent cancellation/worker recovery
is fenced by durable state and a fresh lease token. Ready metadata commits only
after successful verification. Database connections are released during file I/O.

For attachments larger than 8 MiB the verified content remains an opaque download;
small files retain bounded media inspection. Original bytes and quality are kept.

## Capacity and restart behavior

The protocol supports up to the conservative S3-compatible 5 TiB capacity and
10,000 parts, each 5 MiB–5 GiB except the final part. Default parts are 64 MiB;
operators can configure 5–128 MiB. Geometry grows automatically for very large
objects to stay within 10,000 parts. Metadata and counters are signed 64-bit on
the backend and u64 on Flint; tested synthetic sizes include >2^32, 10/50/100 GB
and 5 TiB. These metadata tests are not byte-transfer acceptance at those sizes.

Flint persists only owner/API identity, selection metadata, whole-file digest and
nonce in a private atomic journal. No bearer, cookie, storage key or signed URL is
stored. After restarting/signing in, reselect the same file and target: the journal
finds the original session and MinIO lists saved parts. Selecting a changed file,
account, origin or target cannot reuse it. The local file is rehashed on resume;
already stored parts are not retransmitted. One part streams per transfer, with
the existing two file-operation slots bounding concurrent upload bodies. Retry
uses exponential backoff and fresh signatures; API authentication uses the normal
single-flight token refresh. A lost part ACK can safely overwrite that same part.

Cancel pauses network work and preserves resumable state. Discard removes the
local journal independently of best-effort server cancellation. Abandoned server
sessions expire after seven days by default. Backend verification has no fixed
five-minute deadline; leases renew every 15 seconds and expire after 90 seconds
without renewal. A replacement worker restarts SHA-256 over the frozen object.
This adds a full verification read after a crash; it does not retransmit parts.
Active leases protect verification from retention cleanup; stale jobs are removed
only after retention plus the existing completion grace.

Large private downloads checkpoint synced bytes about every 8 MiB. Fresh metadata,
account/API/upload/size/hash identity, exact Content-Range and final whole SHA-256
protect resume. Unconfirmed tail bytes are truncated on restart. A server ignoring
Range causes a safe restart from zero. Partial files remain hidden/private and are
never returned as ready. Finalization atomically moves verified bytes to a unique
temp path, so another download cannot truncate a returned file. A checksum failure
resets the partial checkpoint; no corrupted final file is exposed.

The current Save UI first obtains an account-private verified file, then stages a
copy beside the selected destination. Saving may need two client disk copies if
the cache and destination are separate; use a sufficiently large client volume.
The API transport also exposes `download_resumable_file` with a selected directory.
Playback remains local after explicit download; remote Range playback is not
implemented. Background preview limits remain 32 MiB images / 8 MiB video and
uploaded-original preview copying is limited to 64 MiB. No automatic 100 GB cache
copy or full post-upload video read is performed. Existing local frame thumbnails
remain available on explicit selection/preview.

## Operator configuration

Production changes are operator actions; none are applied by this implementation.

| Setting | Default and effect |
| --- | --- |
| `ORBITCHAT_MULTIPART_PART_SIZE` | 67108864 bytes; geometry can grow to protocol capacity. |
| `ORBITCHAT_MULTIPART_RETENTION_SECONDS` | 604800; seven-day resumability before abandonment. |
| `ORBITCHAT_MULTIPART_VERIFICATION_CONCURRENCY` | 4 globally shared leases; set identically across API instances. Each instance has one verification reader. |
| `ORBITCHAT_MULTIPART_WORKER_ENABLED` | true; at least one instance must run a worker. |
| `ORBITCHAT_UPLOAD_SPOOL_MAX_CONCURRENT/MAX_BYTES` | Shared PostgreSQL leases for legacy completions, plus local disk/free-space guards. The byte budget is disabled at zero; no per-attachment application ceiling. |

Protocol 2 needs **zero file-sized API spool**. It needs one original object in
MinIO (plus erasure-code/versioning overhead), with incomplete parts retained until
completion/abort. API SHA-256 reads the full original once; it does not send a
second copy back to MinIO. Streams use 64 KiB chunks; Python retains at most 8 MiB
for small-file inspection, and no body for large files. Runtime/library/socket and
SQL metadata overhead also consume RAM; this is not a promise of 64 KiB total RSS.

MinIO must expose the existing bucket-scoped policy actions for multipart
initiation/parts/complete/abort/list. Configure TLS, reachable public signing origin,
CORS for PUT/ETag if web clients are used, sufficient free storage and a hard
filesystem/bucket capacity budget. Presigned PUTs do not encode a body-size ceiling;
final size validation prevents publication but cannot prevent a malicious client
from consuming temporary storage. MinIO capacity guards/quotas and operator alerts
therefore remain essential. Do not apply lifecycle deletion to READY objects or
unconditionally abort all incomplete uploads within the resumability period.

Caddy's storage route must pass PUT and query parameters unchanged, allow a part
body of the negotiated size, stream without a file-sized request buffer, and use
idle timeouts compatible with the link. Existing storage reverse_proxy has no
application body-size cap. The API's small JSON request limit stays in place: no
file bytes pass through its JSON routes. Check real deployment-specific proxy/S3
limits before a 100 GB acceptance run.

Known abandoned sessions and logically deleted multipart attachments are swept
automatically in bounded batches of 20 with row locking. A creation intent is
committed **before** S3 initiation. If the S3 reply/next DB commit is lost, the
backend adopts the existing multipart session for that exact unique object key
when the same nonce is resumed. Expiry/cancellation aborts all sessions for that
key, including an initialization whose ID never reached PostgreSQL.

MinIO RELEASE.2025-09-07 lists multipart sessions by exact object key: a namespace
prefix listing returned empty in the real fixture, so a generic prefix-sweep CLI
would be ineffective and is not shipped. See its [implementation](https://github.com/minio/minio/blob/RELEASE.2025-09-07T16-13-09Z/cmd/erasure-multipart.go#L261).
Configure `MINIO_API_STALE_UPLOADS_EXPIRY` beyond API retention plus completion
grace; the production example uses **192h** (8 days) and a **1h** cleanup interval.
Increase it when extending API retention. This provider cleanup is a backstop for
untracked historical incomplete parts, not a lifecycle deletion policy for ready
objects. The existing `uploads.orphans` janitor handles unreferenced completed
objects with its own grace, references and dry-run safeguards. No production or
historical user object was deleted by this task.

Metrics have fixed names and no account/file/key labels. Multipart metrics expose
active transfers, observed parts, signed URLs, reported part retries/errors,
storage errors, verified bytes, verification/finalization duration and abandonment.
Part retry telemetry is explicitly client-reported; direct MinIO ingress throughput
must be collected from MinIO's own metrics. Verified bytes/duration measure API
verification throughput. HTTP and legacy disk metrics keep their existing meaning.
Scrape every API instance and aggregate process-local counters; do not sum the
global active-transfer gauge across replicas.

WebSocket checks batch current PostgreSQL rows in a 10 ms window, up to 1,000 per
batch; they do not cache authorization or depend on Redis invalidation delivery.
Logout/logout-all/password/device/account controls keep the existing guard interval.
Outbox holds an ordering advisory lock on one physical connection with no open
transaction during Redis publication (two-second timeout). Short transactions
record attempts and published markers. Ambiguous failures remain at-least-once and
replay/sequence deduplication stays required. Transaction-pooling middleware is
incompatible with session advisory locks; use direct PostgreSQL or session pooling.
