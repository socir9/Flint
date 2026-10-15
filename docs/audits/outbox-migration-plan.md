# OC-14 — separate outbox/payload and reaction protocol migration plan

Status: **DEFERRED; no migration or protocol rewrite included in remediation PRs**.
Evidence is in [the remediation status](backend-remediation-status.md).

## Measured reason and scope

On a disposable PostgreSQL database, the existing allocator persisted the same
5,306-byte synthetic snapshot (4 KiB content, ten reaction items) twice / ten times:
10,612 / 53,060 JSON bytes in 2 / 10 recipient rows. Observed WAL insertion was
1,872 / 9,960 bytes, and allocation/flush 4.675 / 4.554 ms. A controlled 50 ms hold
on one EventSequence caused the second allocator to wait 51.975 ms. JSON
serialization took 36.574 / 27.621 microseconds for the bounded snapshot. These are
single local samples, affected by compression, page state and scheduling; they do
not establish production throughput or a universal WAL ratio. They establish the
payload duplication and per-stream serialization to address.

The allocator already batches sorted groups of 500, preserving lock order. No
additional local rewrite showed a measured improvement sufficient to mix into the
security fixes. Shared payload storage and reaction deltas have different risks
and should be independent, reviewable changes.

## Shared payload: compatible expansion

1. Define a logical fanout ID generated once per enqueue operation, plus a new
   immutable payload table. Keep per-recipient event IDs and sequence semantics.
   Do not deduplicate arbitrary equal JSON across unrelated users/operations.
2. Add a nullable payload reference to recipient rows with an additive Alembic
   migration. Preserve existing data and legacy JSON fields. Test upgrade on a
   restored isolated fixture and recover after partial backfill failure.
3. Deploy a dual reader (reference when present, legacy fields otherwise) before
   enabling any new writer. Reuse the current authorization projection at delivery
   and replay after resolving the payload. Do not cache access with the payload.
4. Initially dual-write behind a server flag; compare reconstructed envelopes and
   measure WAL/SQL/latency with the same fixtures. Expect temporary extra write
   cost; stop the rollout if it is unacceptable. Backfill in small resumable batches
   using logical fanout identity where provable, otherwise retain legacy rows.
5. Enable reference-only new writes only after every reader/publisher/retention
   instance supports them. Keep per-recipient sequence allocation and outbox insert
   atomic; publish only committed rows. Shared payload garbage collection must
   require absence of every recipient reference and respect retention/retry races.

HTTP and realtime v1 envelopes must stay byte-equivalent in meaning; no client
upgrade is needed for shared storage alone. Resolve PostgreSQL pooling/advisory
lock assumptions and cursor/replay behavior before changing allocation locks.

## Reaction deltas: separate client compatibility work

Current v1 events contain full message/reaction snapshots. Any delta design needs
explicit capability/version negotiation, a monotonic reaction revision and an
idempotent snapshot recovery path for gaps/reconnect. Keep v1 snapshots for older
Windows/Linux/Android/Flint clients. Validate shared native decoders before adding
an event name. Do not replace snapshots silently or assume unknown events are
ignored; the clients have a strict whitelist. Roll this out independently of shared
payload storage and the permission fixes.

## Rollback and acceptance

Before reference-only writes, disable the writer flag and fall back to legacy
JSON. After reference-only writes, application rollback must retain the dual reader
or first materialize missing legacy payloads and verify parity. An older binary
cannot be restarted against rows it cannot read. Keep columns/table and backups
through at least the full event-retention and rollback window; no destructive
contraction belongs in the initial PR.

Required small acceptance matrix: old/new rows together; active/revoked recipient;
private-channel invalidation; direct block; concurrent allocate/reconnect/retention;
Redis outage/retry; orphan payload cleanup; upgrade and rollback with interrupted
backfill. Compare total JSON/WAL bytes, SQL count and lock wait for identical
recipient/content/reaction fixtures. Establish production latency/error/backlog
budgets before rollout. No production migration, backfill or benchmark ran here.
