# Multipart forward recovery on 20261211_0019

Use this procedure when a deployment must be withdrawn and a downgrade to 0018
is unsafe because a completion may still reach object storage. The recovery target
is a working release on **0019**, with the original database, bucket, object keys
and reconciliation markers. Recovery does not require the pending count to reach
zero. The guard must remain in force.

## Prepare before rollout

1. Retain a known-good API and worker image by digest. Verify its Alembic head is
   exactly `20261211_0019` and that it reconciles terminal transfers with
   `completion_pending`, including rows whose `deleted_at` is set. Keep the matching
   settings, secret references and verified database and bucket backups together.
2. Rehearse the steps below on isolated copies, including an interruption after
   object deletion. Record the approved recovery digest, the expected head and
   a protected, authorized control attachment with a known checksum.
3. If no compatible release is available, hold the rollout. For an incident already
   in progress, keep writes paused and prepare a compatible forward fix.

## Restore service

1. Drain ingress, pause deployment automation and stop all API and worker replicas
   that might write to this database or bucket. Keep the database and storage
   available. Record their identities and the revision at which the migration
   stopped. After a refused downgrade, verify the guard error and wait for the
   migration transaction to roll back. Check the actual state using read-only SQL.

   ```sql
   SELECT version_num FROM alembic_version ORDER BY version_num;
   ```

   Continue only if the result is the single head `20261211_0019`. If it differs,
   keep ingress closed and investigate the migration history before proceeding.
   A previously dropped marker requires trustworthy independent records or a
   consistent recovery copy. Reapplying 0019 cannot reconstruct every lost marker.

2. Take a consistent recovery checkpoint under the existing backup policy.
   Record the pending inventory privately, including transfer IDs and retry
   state. Keep identifiers out of public logs. Verify that every original
   parent record is preserved. Deleting a user or storage row can cascade to its
   transfer and lose the record that drives late cleanup.

   ```sql
   SELECT upload_id, state, finalized_at, lease_until, retry_at, cleanup_failures
   FROM multipart_transfers
   WHERE completion_pending
   ORDER BY upload_id;
   ```

3. Select the previously qualified recovery digest, retaining the same volumes,
   bucket, signing configuration and worker concurrency. Start one instance
   on the existing schema, with the multipart worker enabled. Keep traffic
   drained and block any incompatible migration jobs. Confirm actual digest,
   HTTP 200 and `ready` from `/health/ready` including the database and storage
   components. A schema expecting 0018 cannot pass the required head check.
4. Verify the control attachment from an authorized client, including its
   checksum. Confirm that cancelled content stays inaccessible. Compare the
   inventory with the saved checkpoint. Explain any missing row or marker
   before reopening traffic. A ready transfer may still carry an inherited
   marker and must remain readable under normal authorization.
5. Observe terminal reconciliation. After an expired lease and a due retry,
   the worker checks the unique terminal key, deletes any late object and
   schedules another check. Verify lease release and a later retry time.
   With healthy storage, the current recheck interval is 15 minutes. A missing
   key still requires the pending marker. Investigate stuck leases, repeatedly
   failing storage or overdue checks before restoring traffic.
6. Once the checks pass, restore only compatible replicas and resume traffic.
   Keep monitoring the protected inventory. Retain the checkpoint until the
   recovery has been reviewed.

## Interruption and retry

After an interruption, repeat the drain and identity checks, keeping the original
checkpoint and pending inventory. A deleted object can still have an unacknowledged
database lease. Let it expire naturally. A fresh worker can check the same key
again and record its next retry. Preserve pending even after several negative
checks, as the remote side effect may still become visible.

Do not stamp the version, clear flags, alter lease times, remove parent rows or
force the schema change. Returning to 0018 remains a separate decision and is
blocked while any marker remains. If the checkpoint, control attachment or
pending inventory cannot be accounted for, keep writes paused and escalate for
data reconciliation. Test-only clock changes are confined to
`server/tests/integration/test_multipart_forward_recovery.py`.
