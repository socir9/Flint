# MinIO

Development bucket initialization is idempotent. Never reuse development credentials in production.

The production example provisions a separate API user and attaches
[the bucket-scoped policy](api-policy.example.json). Only the one-shot initializer
receives root credentials. The API can inspect the `orbitchat` bucket, sign POSTs,
stream objects, complete/abort multipart uploads and delete its objects; it cannot
administer MinIO, create buckets or access another bucket. Supply independent
`ORBITCHAT_MINIO_ACCESS_KEY` / `ORBITCHAT_MINIO_SECRET_KEY` values. Provisioning an
existing installation is an operator action: this repository change does not
rotate or modify deployed credentials. Adapt both resource ARNs when changing
`ORBITCHAT_MINIO_BUCKET`.

For a bounded physical storage budget, an operator may configure a MinIO bucket
quota, for example `mc quota set --size 1TiB local/orbitchat`, on a dedicated volume
with disk alerts. Choose capacity from actual usage. This is an aggregate resource
budget; ordinary attachments retain no application per-file size ceiling.

Metadata-backed deletion remains `python -m orbitchat.uploads.cleanup --limit 100`.
To inspect crash/replayed-POST orphans, run
`python -m orbitchat.uploads.orphans --prefix verified/ --limit 100`, then continue
with its `--after` cursor; inspect `uploads/` separately. Dry-run is the default.
`--delete` removes only unreferenced keys older than a day, while holding the upload
row lock. Quarantined uploads and referenced/recent/unrecognized keys are retained.
A scheduler must persist the cursor, wrap after an empty page and report failures;
no recursive whole-bucket deletion or production scheduling is performed here.
