# Attachment policy deployment, 0.1.12

This recipe is prepared locally. It does not claim deployment. The parent release
operator owns production actions and must bind these steps to the reviewed final
source and runtime image. Do not reuse the 0.1.10 API-only updater unchanged: it
requires an unchanged database revision, while this change requires `20261009_0013`.

The new image defaults to `ORBITCHAT_MALWARE_SCANNER_MODE=disabled`. Set it explicitly
in the persisted deployment configuration so an old `clamav` environment entry does
not override the new default. API completion and readiness then make no scanner
calls. Retain the scanner image/configuration for recovery; stop its service only
after the new API has passed readiness and a file roundtrip. No change to LiveKit,
Redis, PostgreSQL/MinIO images, credentials, public binaries or user objects is needed.

1. Inspect the actual API container, its Compose project/configuration, image ID,
   database revision, UID/read-only mode, mounted disk spool and service inventory.
   Confirm the reviewed current head is `20260928_0012` (or already `20261009_0013`).
   Preserve the exact current resolved Compose JSON and image in a mode-0700
   recovery directory, with files mode 0600. Do not print/store resolved secrets in
   logs or repository artifacts. Retain consistent PostgreSQL and MinIO backups.
2. Build/load the reviewed Linux amd64 image, record its immutable `sha256:` image
   ID, and verify its source/lock hashes and migration inventory. Use the existing
   release process to hash/export the image and source archives. Validate adequate
   disk space for upload spooling, existing objects and recovery images.
3. Produce a candidate from the exact current sealed Compose JSON:

   ```sh
   python3 server/scripts/prepare_upload_policy_config.py \
     --current-config "$STATE/current.compose.json" \
     --image-id "$IMAGE_ID" --output "$STATE/candidate.compose.json"
   ```

   The helper only changes the API image, removes its build directive and ClamAV
   dependency, and sets its scanner mode to `disabled`. It preserves every other
   service, setting and volume; it refuses to overwrite a checkpoint. Review the
   diff and confirm Compose resolves literal dollar values exactly as before.
   The input must already be the deployed sealed, safely escaped Compose JSON,
   not a newly generated example or an environment dump.
4. Using the new image and the candidate's existing private environment/networks,
   run `alembic upgrade head` as a one-shot API container (`compose run --rm
   --no-deps --entrypoint alembic api upgrade head`). Revision `0013` replaces three
   positive-size CHECK constraints with nonnegative versions. It does not rewrite
   or delete rows. Confirm `alembic current` reports `20261009_0013` and `alembic check`
   reports no model/schema difference. Restrict the DDL window to the API update;
   the previous API's readiness expects the previous head until it is replaced.
5. Activate only `api` with the reviewed candidate (`compose up -d --no-deps api`),
   preserving its current ports, UID, read-only filesystem, disk-spool mount,
   network membership and security settings. Persist the candidate as the active
   operations input so old automation cannot re-enable the old image/policy.
6. Read back `/api/v1/health/ready`: database, Redis, storage and LiveKit must be
   ready; there must be no scanner component. In the running image, read back
   `Settings().malware_scanner_mode == 'disabled'` and revision `20261009_0013`.
   Through the authenticated API test empty and opaque files, a >101 MiB streamed
   file, message attachment, recipient SHA-256 download, and outsider refusal.
   Every new file must report `not_scanned`, never `clean`.
7. Only after step 6, stop the existing ClamAV service without deleting its volume,
   image or configuration. Recheck readiness and an upload with the scanner
   stopped. Do not stop or recreate other services. Record image/source hashes,
   process exits, safe readiness/probe results and the recovery checkpoint.

## Recovery

Keep the new-schema-compatible image/config checkpoint available. A code rollback
to 0.1.10 is not an unconditional database downgrade: after an empty attachment has
been created, the old positive-size CHECKs cannot represent it. The `0013` downgrade
adds old checks first and fails atomically if any zero-byte object/attachment exists;
it never deletes or rewrites user data. Prefer a forward repair compatible with
`0013`. If no zero-byte rows exist and a controlled rollback is selected, restore
the previous scanner policy/service, downgrade to `20260928_0012`, then restore
the previous API image/config and verify its readiness. A consistent backup restore
is a separate operator decision; do not perform one automatically.

Application attachment ceilings are removed, including the empty-file restriction.
Signed 64-bit metadata, storage protocol/object capacity, transport timeouts and
available disk/RAM remain real technical limits. Avatar and voice parsing/nonempty
guards remain in force. Historical rejected or expired uploads are not revived.
