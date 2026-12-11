from __future__ import annotations

import asyncio
import contextlib
import hashlib
import hmac
import io
import logging
import time
from dataclasses import dataclass
from datetime import UTC, datetime, timedelta
from threading import Event
from uuid import UUID

from minio.error import MinioException, S3Error
from sqlalchemy import func, select, text
from urllib3.exceptions import HTTPError

from orbitchat.adapters.storage import StorageAdapter
from orbitchat.config import Settings
from orbitchat.core.async_io import finish_owned_task
from orbitchat.core.errors import ApiError
from orbitchat.core.ids import uuid7
from orbitchat.db.models import MultipartTransfer, StorageObject, UploadPurpose, UploadState
from orbitchat.db.session import Database
from orbitchat.uploads.multipart import validate_parts
from orbitchat.uploads.validation import UploadInspection, inspect_upload_file

logger = logging.getLogger(__name__)
LEASE_SECONDS = 90
IDLE_POLL_SECONDS = 2.0
CLEANUP_BACKOFF_SECONDS = 5
CLEANUP_MAX_BACKOFF_SECONDS = 300
CLEANUP_MAX_FAILURES = 7
COMPLETION_RECHECK_SECONDS = 900


@dataclass(frozen=True)
class CleanupClaim:
    upload_id: UUID
    object_key: str
    storage_upload_id: str
    token: UUID
    recheck: bool


class MultipartWorker:
    """Bounded local readers; PostgreSQL leases enforce a shared instance budget.

    Storage I/O and hashing hold no database connection. A periodic lease renewal
    fences publication; crash recovery re-reads the frozen object with a fresh hash.
    """

    def __init__(self, database: Database, storage: StorageAdapter, settings: Settings) -> None:
        self.database = database
        self.storage = storage
        self.settings = settings
        self._task: asyncio.Task[None] | None = None

    async def start(self) -> None:
        if self._task is None and self.settings.multipart_worker_enabled:
            self._task = asyncio.create_task(self._run(), name="orbitchat-multipart-worker")

    async def close(self) -> None:
        if self._task is not None:
            self._task.cancel()
            with contextlib.suppress(asyncio.CancelledError):
                await self._task
            self._task = None

    async def _run(self) -> None:
        # Empty admission checks share an advisory lock. Phase the first idle
        # waits without holding a reader back when work is already queued.
        concurrency = self.settings.multipart_verification_concurrency
        spacing = IDLE_POLL_SECONDS / concurrency
        async with asyncio.TaskGroup() as tasks:
            for index in range(concurrency):
                tasks.create_task(
                    self._verification_loop(idle_offset=index * spacing),
                    name=f"orbitchat-multipart-reader-{index}",
                )
            tasks.create_task(
                self._cleanup_loop(idle_offset=spacing / 2), name="orbitchat-multipart-cleanup"
            )

    async def _verification_loop(self, *, idle_offset: float = 0.0) -> None:
        while True:
            try:
                worked = await self.run_once()
            except Exception:
                logger.exception("multipart_worker_iteration_failed")
                worked = False
            if worked:
                await asyncio.sleep(0.25)
            else:
                await asyncio.sleep(IDLE_POLL_SECONDS + idle_offset)
                idle_offset = 0.0

    async def _cleanup_loop(self, *, idle_offset: float = 0.0) -> None:
        while True:
            try:
                await self.cleanup_once()
            except Exception:
                logger.exception("multipart_cleanup_iteration_failed")
            await asyncio.sleep(IDLE_POLL_SECONDS + idle_offset)
            idle_offset = 0.0

    async def claim(self) -> tuple[StorageObject, MultipartTransfer, UUID] | None:
        async with self.database.sessions() as session, session.begin():
            # All instances must use the same concurrency setting. Leases expire
            # after a crash; no process-local counter is used for admission.
            await session.execute(text("SELECT pg_advisory_xact_lock(741369852)"))
            now = await session.scalar(select(func.clock_timestamp()))
            assert isinstance(now, datetime)
            active = await session.scalar(
                select(func.count())
                .select_from(MultipartTransfer)
                .where(MultipartTransfer.state == "verifying", MultipartTransfer.lease_until > now)
            )
            if int(active or 0) >= self.settings.multipart_verification_concurrency:
                return None
            row = (
                await session.execute(
                    select(StorageObject, MultipartTransfer)
                    .join(MultipartTransfer, MultipartTransfer.upload_id == StorageObject.id)
                    .where(
                        MultipartTransfer.state == "verifying",
                        (
                            MultipartTransfer.lease_until.is_(None)
                            | (MultipartTransfer.lease_until <= now)
                        ),
                        (
                            MultipartTransfer.retry_at.is_(None)
                            | (MultipartTransfer.retry_at <= now)
                        ),
                    )
                    .order_by(StorageObject.created_at)
                    .limit(1)
                    .with_for_update(skip_locked=True)
                )
            ).first()
            if row is None:
                return None
            upload, transfer = row
            token = uuid7()
            transfer.lease_token = token
            transfer.lease_until = now + timedelta(seconds=LEASE_SECONDS)
            transfer.verified_bytes = 0
            transfer.attempts += 1
            await session.flush()
            return upload, transfer, token

    async def renew(
        self, upload_id: UUID, token: UUID, verified: int, *, dispatching_completion: bool = False
    ) -> None:
        async with self.database.sessions() as session, session.begin():
            transfer = await session.scalar(
                select(MultipartTransfer)
                .where(MultipartTransfer.upload_id == upload_id)
                .with_for_update()
            )
            if transfer is None or transfer.lease_token != token or transfer.state != "verifying":
                raise ApiError(
                    409, "multipart_claim_lost", "Verification was cancelled or reclaimed"
                )
            now = await session.scalar(select(func.clock_timestamp()))
            assert isinstance(now, datetime)
            if transfer.lease_until is None or transfer.lease_until <= now:
                raise ApiError(409, "multipart_claim_lost", "Verification lease expired")
            transfer.lease_until = now + timedelta(seconds=LEASE_SECONDS)
            transfer.verified_bytes = verified
            if dispatching_completion:
                # MinIO can complete after the caller times out or loses its lease.
                transfer.completion_pending = True

    async def run_once(self) -> bool:
        if self.settings.malware_scanner_mode != "disabled":
            return False
        claiming = asyncio.create_task(self.claim())
        try:
            claimed = await asyncio.shield(claiming)
        except asyncio.CancelledError:
            with contextlib.suppress(Exception):
                await finish_owned_task(claiming)
            raise
        if claimed is None:
            return False
        upload, transfer, token = claimed
        started = time.perf_counter()
        verified = [0]
        stopping = Event()

        async def heartbeat() -> None:
            while True:
                await asyncio.sleep(15)
                await self.renew(upload.id, token, verified[0])

        async def verify() -> None:
            if transfer.finalized_at is None:
                completion_confirmed = False
                try:
                    parts = await self.storage.multipart_parts(
                        upload.object_key, transfer.storage_upload_id
                    )
                    validate_parts(parts, upload.expected_size, transfer.part_size)
                    await self.renew(upload.id, token, 0, dispatching_completion=True)
                    await self.storage.complete_multipart(
                        upload.object_key, transfer.storage_upload_id, parts
                    )
                    completion_confirmed = True
                except S3Error as exc:
                    if exc.code != "NoSuchUpload":
                        raise
                    # Completion may have succeeded before the previous worker/DB died.
                    # Only this unique protocol-v2 key exists; no POST/PUT authority can replace it.
                    await self.storage.stat(upload.object_key)
                async with self.database.sessions() as session, session.begin():
                    current = await session.get(MultipartTransfer, upload.id, with_for_update=True)
                    if current is None or current.lease_token != token:
                        raise ApiError(409, "multipart_claim_lost", "Verification claim lost")
                    # Preserve any uncertainty inherited from a previous lease. The
                    # original lease owner can settle a known result before cleanup claims it.
                    if completion_confirmed and not transfer.completion_pending:
                        current.completion_pending = False
                    still_verifying = current.state == "verifying"
                    if still_verifying:
                        current.finalized_at = datetime.now(UTC)
                if not still_verifying:
                    raise ApiError(409, "multipart_claim_lost", "Verification claim lost")
                if self.storage.metrics:
                    self.storage.metrics.increment(
                        "multipart_finalization_seconds_sum", time.perf_counter() - started
                    )
            stat = await self.storage.stat(upload.object_key)
            if stat.size != upload.expected_size:
                raise ApiError(422, "size_mismatch", "Size does not match preparation")
            response = await self.storage.get(upload.object_key)

            def digest() -> tuple[str, bytes]:
                hash_ = hashlib.sha256()
                preview = bytearray()
                try:
                    while chunk := response.read(64 * 1024):
                        if stopping.is_set():
                            raise ApiError(409, "multipart_claim_lost", "Verification interrupted")
                        verified[0] += len(chunk)
                        if verified[0] > upload.expected_size:
                            raise ApiError(422, "size_mismatch", "Size does not match preparation")
                        hash_.update(chunk)
                        # Only small files keep an inspection body; large attachments
                        # remain opaque downloads. No file-sized API spool exists.
                        if upload.expected_size <= 8 * 1024 * 1024:
                            preview.extend(chunk)
                    return hash_.hexdigest(), bytes(preview)
                finally:
                    response.close()
                    response.release_conn()

            reading = asyncio.create_task(asyncio.to_thread(digest))
            try:
                checksum, preview = await asyncio.shield(reading)
            except asyncio.CancelledError:
                stopping.set()
                with contextlib.suppress(Exception):
                    await finish_owned_task(reading)
                raise
            if verified[0] != upload.expected_size:
                raise ApiError(422, "size_mismatch", "Size does not match preparation")
            if not hmac.compare_digest(checksum, upload.expected_checksum_sha256):
                raise ApiError(422, "checksum_mismatch", "Checksum does not match preparation")
            inspection = UploadInspection(content_type="application/octet-stream")
            if upload.expected_size <= 8 * 1024 * 1024:
                inspection = inspect_upload_file(
                    io.BytesIO(preview), upload.claimed_content_type, UploadPurpose.ATTACHMENT
                )
            await self.renew(upload.id, token, verified[0])
            async with self.database.sessions() as session, session.begin():
                stored = await session.get(StorageObject, upload.id, with_for_update=True)
                current = await session.get(MultipartTransfer, upload.id, with_for_update=True)
                if (
                    stored is None
                    or current is None
                    or current.lease_token != token
                    or current.state != "verifying"
                ):
                    raise ApiError(409, "multipart_claim_lost", "Verification claim lost")
                stored.actual_size = verified[0]
                stored.actual_checksum_sha256 = checksum
                stored.detected_content_type = inspection.content_type
                stored.image_width = inspection.image_width
                stored.image_height = inspection.image_height
                stored.state = UploadState.READY
                stored.scan_result = "not_scanned"
                stored.completed_at = datetime.now(UTC)
                current.state = "ready"
                current.error_code = None
                current.lease_token = None
                current.lease_until = None

        work = asyncio.create_task(verify())
        renewing = asyncio.create_task(heartbeat())
        try:
            done, _ = await asyncio.wait({work, renewing}, return_when=asyncio.FIRST_COMPLETED)
            for task in done:
                await task
        except ApiError as exc:
            await self._failed(upload.id, token, exc.code, permanent=exc.status_code == 422)
        except (S3Error, OSError, RuntimeError, HTTPError) as exc:
            logger.warning("multipart_storage_retry error_type=%s", type(exc).__name__)
            await self._failed(upload.id, token, "storage_unavailable", permanent=False)
        finally:
            stopping.set()
            work.cancel()
            renewing.cancel()
            # Own threads/HTTP responses until completion; no abandoned pool connections.
            await asyncio.gather(work, renewing, return_exceptions=True)
            if self.storage.metrics:
                self.storage.metrics.increment("multipart_bytes_verified_total", verified[0])
                self.storage.metrics.increment(
                    "multipart_verification_seconds_sum", time.perf_counter() - started
                )
        return True

    async def _failed(self, upload_id: UUID, token: UUID, code: str, *, permanent: bool) -> None:
        async with self.database.sessions() as session, session.begin():
            upload = await session.get(StorageObject, upload_id, with_for_update=True)
            transfer = await session.get(MultipartTransfer, upload_id, with_for_update=True)
            if (
                upload is None
                or transfer is None
                or transfer.lease_token != token
                or transfer.state != "verifying"
            ):
                return
            transfer.error_code = code
            transfer.lease_token = None
            transfer.lease_until = None
            if permanent:
                transfer.state = "failed"
                upload.state = UploadState.REJECTED
                upload.scan_result = code
            else:
                transfer.retry_at = datetime.now(UTC) + timedelta(
                    seconds=min(60, 2 ** min(transfer.attempts, 6))
                )
                if self.storage.metrics:
                    self.storage.metrics.increment("multipart_verification_retries_total")
                    self.storage.metrics.increment("multipart_storage_errors_total")

    async def cleanup_once(self, *, limit: int = 20) -> int:
        cleaning = asyncio.create_task(self._cleanup_once(limit=limit))
        try:
            return await asyncio.shield(cleaning)
        except asyncio.CancelledError:
            with contextlib.suppress(Exception):
                await finish_owned_task(cleaning)
            raise

    async def _cleanup_once(self, *, limit: int) -> int:
        if self.storage.metrics:
            async with self.database.sessions() as session:
                active = await session.scalar(
                    select(func.count())
                    .select_from(MultipartTransfer)
                    .where(MultipartTransfer.state.in_(("uploading", "verifying")))
                )
            self.storage.metrics.gauge("multipart_active_uploads", float(active or 0))

        cleaned = 0
        attempted: set[UUID] = set()
        for _ in range(limit):
            claim = await self._claim_cleanup(attempted)
            if claim is None:
                break
            attempted.add(claim.upload_id)
            try:
                if claim.recheck:
                    await self._delete_late_object(claim.object_key)
                else:
                    await self._delete_abandoned(claim)
            except (MinioException, OSError, HTTPError, RuntimeError) as exc:
                logger.warning("multipart_cleanup_storage_retry error_type=%s", type(exc).__name__)
                if self.storage.metrics:
                    self.storage.metrics.increment("multipart_cleanup_retries_total")
                await self._finish_cleanup(claim, deleted=False)
            else:
                cleaned += await self._finish_cleanup(claim, deleted=True)

        if self.storage.metrics:
            self.storage.metrics.increment("multipart_abandoned_total", cleaned)
        return cleaned

    async def _claim_cleanup(self, attempted: set[UUID]) -> CleanupClaim | None:
        async with self.database.sessions() as session, session.begin():
            now = await session.scalar(select(func.clock_timestamp()))
            assert isinstance(now, datetime)
            stale_verifying_before = now - timedelta(
                seconds=self.settings.upload_completion_grace_seconds
            )
            row = (
                await session.execute(
                    select(StorageObject, MultipartTransfer)
                    .join(MultipartTransfer, MultipartTransfer.upload_id == StorageObject.id)
                    .where(
                        StorageObject.id.not_in(attempted),
                        StorageObject.deleted_at.is_(None) | MultipartTransfer.completion_pending,
                        (
                            MultipartTransfer.lease_until.is_(None)
                            | (MultipartTransfer.lease_until <= now)
                        ),
                        (
                            MultipartTransfer.retry_at.is_(None)
                            | (MultipartTransfer.retry_at <= now)
                            | (MultipartTransfer.state == "verifying")
                        ),
                        (
                            MultipartTransfer.state.in_(("failed", "cancelled"))
                            | (StorageObject.state == UploadState.DELETED)
                            | (
                                (MultipartTransfer.state == "verifying")
                                & (StorageObject.expires_at <= stale_verifying_before)
                            )
                            | (
                                (MultipartTransfer.state == "uploading")
                                & (StorageObject.expires_at <= now)
                            )
                        ),
                    )
                    # A retry returns to the queue at its due time. It cannot keep the
                    # creation-time priority ahead of transfers that are already waiting.
                    .order_by(
                        func.coalesce(MultipartTransfer.retry_at, StorageObject.created_at),
                        StorageObject.id,
                    )
                    .limit(1)
                    .with_for_update(skip_locked=True)
                )
            ).first()
            if row is None:
                return None

            upload, transfer = row
            if transfer.state == "verifying":
                transfer.state = "failed"
                transfer.error_code = "upload_expired"
                upload.state = UploadState.EXPIRED
            if upload.state is UploadState.DELETED:
                transfer.state = "cancelled"
            if transfer.state == "uploading":
                transfer.state = "cancelled"
                upload.state = UploadState.EXPIRED
            # Reserve one terminal key. It is never reused, so even after a crash or
            # an expired lease a worker can retry the S3 operations safely.
            token = uuid7()
            transfer.lease_token = token
            transfer.lease_until = now + timedelta(seconds=LEASE_SECONDS)
            return CleanupClaim(
                upload.id,
                upload.object_key,
                transfer.storage_upload_id,
                token,
                recheck=upload.deleted_at is not None,
            )

    async def _delete_abandoned(self, claim: CleanupClaim) -> None:
        try:
            sessions = await self.storage.multipart_sessions(claim.object_key)
        except S3Error as exc:
            if exc.code != "NoSuchUpload":
                raise
            sessions = []

        storage_ids = {upload.upload_id for upload in sessions if upload.upload_id}
        if claim.storage_upload_id:
            storage_ids.add(claim.storage_upload_id)
        for storage_id in storage_ids:
            try:
                await self.storage.abort_multipart(claim.object_key, storage_id)
            except S3Error as exc:
                if exc.code != "NoSuchUpload":
                    raise
        await self.storage.delete(claim.object_key)

    async def _delete_late_object(self, object_key: str) -> None:
        try:
            await self.storage.stat(object_key)
        except S3Error as exc:
            if exc.code not in {"NoSuchKey", "NoSuchObject"}:
                raise
            return
        await self.storage.delete(object_key)

    async def _finish_cleanup(self, claim: CleanupClaim, *, deleted: bool) -> bool:
        async with self.database.sessions() as session, session.begin():
            upload = await session.get(StorageObject, claim.upload_id, with_for_update=True)
            transfer = await session.get(MultipartTransfer, claim.upload_id, with_for_update=True)
            if (
                upload is None
                or transfer is None
                or upload.object_key != claim.object_key
                or transfer.state not in {"failed", "cancelled"}
                or transfer.lease_token != claim.token
            ):
                return False
            now = await session.scalar(select(func.clock_timestamp()))
            assert isinstance(now, datetime)
            transfer.lease_token = None
            transfer.lease_until = None
            if not deleted:
                transfer.cleanup_failures = min(transfer.cleanup_failures + 1, CLEANUP_MAX_FAILURES)
                delay = min(
                    CLEANUP_BACKOFF_SECONDS * 2 ** (transfer.cleanup_failures - 1),
                    CLEANUP_MAX_BACKOFF_SECONDS,
                )
                transfer.retry_at = now + timedelta(seconds=delay)
                return False
            transfer.cleanup_failures = 0
            if transfer.completion_pending:
                # S3 has no settlement signal for an abandoned request. Keep sparse,
                # durable rechecks even after observing the key absent once.
                transfer.retry_at = now + timedelta(seconds=COMPLETION_RECHECK_SECONDS)
            else:
                transfer.retry_at = None
            if upload.deleted_at is not None:
                return False
            upload.deleted_at = now
            return True
