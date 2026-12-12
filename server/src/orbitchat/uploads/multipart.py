from __future__ import annotations

from datetime import UTC, datetime, timedelta
from typing import Literal, cast
from uuid import UUID

from minio.datatypes import Part
from minio.error import MinioException
from sqlalchemy import select, text

from orbitchat.auth.service import AuthContext
from orbitchat.core.errors import ApiError
from orbitchat.db.models import MultipartTransfer, StorageObject, UploadPurpose, UploadState
from orbitchat.uploads.schemas import (
    MultipartPart,
    MultipartPrepareRequest,
    MultipartResponse,
    MultipartUrl,
)
from orbitchat.uploads.service import UploadService
from orbitchat.uploads.validation import validate_claim

MAX_OBJECT_SIZE = 5 * 1024**4  # conservative S3-compatible 5 TiB protocol capacity


def part_count(size: int, part_size: int) -> int:
    return max(1, (size + part_size - 1) // part_size)


def validate_parts(parts: list[Part], size: int, part_size: int) -> None:
    count = part_count(size, part_size)
    if len(parts) != count:
        raise ApiError(422, "multipart_incomplete", "Some upload parts are missing")
    for number, part in enumerate(parts, 1):
        expected = part_size if number < count else size - (number - 1) * part_size
        if part.part_number != number or part.size != expected:
            raise ApiError(422, "size_mismatch", "Upload parts do not match declared size")


class MultipartService:
    def __init__(self, uploads: UploadService) -> None:
        self.uploads = uploads
        self.session = uploads.session
        self.storage = uploads.storage
        self.settings = uploads.settings

    async def prepare(
        self, context: AuthContext, payload: MultipartPrepareRequest, request_id: str
    ) -> MultipartResponse:
        if self.settings.malware_scanner_mode != "disabled":
            raise ApiError(409, "multipart_policy", "Multipart requires disabled scanner policy")
        if payload.purpose is not UploadPurpose.ATTACHMENT or payload.size > MAX_OBJECT_SIZE:
            raise ApiError(
                422, "multipart_size_or_purpose", "Multipart attachment capacity exceeded"
            )
        # Serialize idempotent creation across instances; never issue POST authority for this key.
        await self.session.execute(
            text("SELECT pg_advisory_xact_lock(hashtext(:key))"),
            {"key": f"multipart:{context.user.id}:{payload.client_nonce}"},
        )
        transfer = await self.session.scalar(
            select(MultipartTransfer).where(
                MultipartTransfer.owner_id == context.user.id,
                MultipartTransfer.client_nonce == payload.client_nonce,
            )
        )
        if transfer is not None:
            upload = await self.uploads.owned_for_update(context.user.id, transfer.upload_id)
            filename, content_type = validate_claim(
                payload.filename, payload.content_type, payload.purpose
            )
            if (
                upload.expected_size != payload.size
                or upload.expected_checksum_sha256 != payload.checksum_sha256.casefold()
                or upload.display_filename != filename
                or upload.claimed_content_type != content_type
                or upload.scope_key
                != (
                    f"c:{payload.channel_id}"
                    if payload.channel_id
                    else f"d:{payload.conversation_id}"
                )
            ):
                raise ApiError(409, "multipart_nonce_conflict", "Transfer selection changed")
            await self._authorize(context, upload)
            upload, transfer = await self._ensure_initialized(context, upload, transfer)
            return await self._status_response(context, upload, transfer)
        upload = await self.uploads.prepare_record(context, payload, request_id)
        await self.session.flush()
        upload.expires_at = datetime.now(UTC) + timedelta(
            seconds=self.settings.multipart_retention_seconds
        )
        # Grow parts to meet 10,000-part capacity, up to the S3 maximum 5 GiB.
        requested = payload.part_size or self.settings.multipart_part_size
        size = max(requested, ((payload.size + 9999) // 10000 + 1048575) // 1048576 * 1048576)
        transfer = MultipartTransfer(
            upload_id=upload.id,
            owner_id=context.user.id,
            client_nonce=payload.client_nonce,
            storage_upload_id="",  # durable intent precedes any external S3 side effect
            part_size=size,
            state="uploading",
            verified_bytes=0,
            attempts=0,
        )
        self.session.add(transfer)
        await self.session.commit()
        upload, transfer = await self._ensure_initialized(context, upload, transfer)
        return self._response(upload, transfer, parts=[])

    async def _ensure_initialized(
        self, context: AuthContext, upload: StorageObject, transfer: MultipartTransfer
    ) -> tuple[StorageObject, MultipartTransfer]:
        if transfer.storage_upload_id or transfer.state != "uploading":
            return upload, transfer
        upload, transfer = await self.owned(context, upload.id)
        self.live(upload, transfer)
        if transfer.storage_upload_id:
            return upload, transfer
        try:
            # This MinIO version lists sessions for an exact key, not a whole
            # prefix. The durable intent guarantees we always know that key.
            sessions = await self.storage.multipart_sessions(upload.object_key)
            storage_id = next((s.upload_id for s in sessions if s.upload_id), None)
            transfer.storage_upload_id = storage_id or await self.storage.create_multipart(
                upload.object_key
            )
        except (MinioException, OSError, RuntimeError) as exc:
            raise ApiError(
                503, "storage_unavailable", "Storage is temporarily unavailable"
            ) from exc
        await self.session.commit()
        return upload, transfer

    async def owned(
        self, context: AuthContext, upload_id: UUID
    ) -> tuple[StorageObject, MultipartTransfer]:
        upload = await self.uploads.owned_for_update(context.user.id, upload_id)
        transfer = await self.session.scalar(
            select(MultipartTransfer)
            .where(MultipartTransfer.upload_id == upload_id)
            .with_for_update()
            .execution_options(populate_existing=True)
        )
        if transfer is None or transfer.owner_id != context.user.id:
            raise ApiError(404, "multipart_not_found", "Multipart transfer not found")
        await self._authorize(context, upload)
        return upload, transfer

    async def _authorize(self, context: AuthContext, upload: StorageObject) -> None:
        if upload.scope_key is None:
            raise ApiError(404, "upload_not_found", "Upload not found")
        from orbitchat.messages.service import MessageService

        messages = MessageService(self.session, self.settings)
        target = UUID(upload.scope_key[2:])
        if upload.scope_key.startswith("c:"):
            await messages.channel_scope(
                context.user.id, target, interactive=True, include_recipients=False, fresh=True
            )
        else:
            await messages.direct_scope(context.user.id, target, interactive=True)

    @staticmethod
    def live(upload: StorageObject, transfer: MultipartTransfer) -> None:
        if transfer.state != "uploading" or upload.state is not UploadState.PENDING:
            raise ApiError(409, "multipart_not_uploading", "Transfer cannot accept parts")
        if upload.expires_at <= datetime.now(UTC):
            raise ApiError(410, "upload_expired", "Transfer retention expired")

    async def urls(
        self, context: AuthContext, upload_id: UUID, numbers: list[int]
    ) -> list[MultipartUrl]:
        upload, transfer = await self.owned(context, upload_id)
        upload, transfer = await self._ensure_initialized(context, upload, transfer)
        upload, transfer = await self.owned(context, upload_id)
        self.live(upload, transfer)
        count = part_count(upload.expected_size, transfer.part_size)
        if len(set(numbers)) != len(numbers) or any(n > count for n in numbers):
            raise ApiError(422, "multipart_part_number", "Invalid part numbers")
        ttl = min(
            self.settings.upload_url_ttl_seconds,
            max(1, int((upload.expires_at - datetime.now(UTC)).total_seconds())),
        )
        object_key, storage_id = upload.object_key, transfer.storage_upload_id
        await self.session.commit()
        result: list[MultipartUrl] = []
        for number in numbers:
            expires_at = datetime.now(UTC) + timedelta(seconds=ttl)
            url = await self.storage.part_url(object_key, storage_id, number, ttl)
            result.append(MultipartUrl(number=number, url=url, expires_at=expires_at))

        current_upload, current_transfer = await self.owned(context, upload_id)
        self.live(current_upload, current_transfer)
        if (
            current_upload.object_key != object_key
            or current_transfer.storage_upload_id != storage_id
        ):
            raise ApiError(409, "multipart_changed", "Resume the transfer before requesting parts")
        if self.storage.metrics:
            self.storage.metrics.increment("multipart_part_urls_total", len(result))
        return result

    async def finalize(self, context: AuthContext, upload_id: UUID) -> MultipartResponse:
        upload, transfer = await self.owned(context, upload_id)
        if transfer.state == "uploading":
            self.live(upload, transfer)
            if not transfer.storage_upload_id:
                raise ApiError(
                    503, "multipart_initialization_pending", "Resume preparation before finalizing"
                )
            transfer.state = "verifying"
            upload.state = UploadState.QUARANTINED
            await self.session.commit()
        elif transfer.state not in {"verifying", "ready"}:
            raise ApiError(409, "multipart_not_completable", "Transfer cannot be finalized")
        # No storage I/O on the 202 path; DB is the durable task queue.
        return self._response(upload, transfer, parts=[])

    async def cancel(self, context: AuthContext, upload_id: UUID) -> None:
        upload, transfer = await self.owned(context, upload_id)
        if transfer.state == "ready":
            raise ApiError(409, "upload_in_use", "Ready transfers use the existing delete API")
        if transfer.state != "cancelled":
            # Fence publication and let a current completion settle before cleanup.
            # A request that outlives the lease keeps its reconciliation marker.
            transfer.state = "cancelled"
            transfer.retry_at = None
        upload.state = UploadState.DELETED
        await self.session.commit()
        # Cleanup worker retries abort/delete after signed URLs have expired.

    async def status(self, context: AuthContext, upload_id: UUID) -> MultipartResponse:
        upload, transfer = await self.owned(context, upload_id)
        return await self._status_response(context, upload, transfer)

    async def _status_response(
        self, context: AuthContext, upload: StorageObject, transfer: MultipartTransfer
    ) -> MultipartResponse:
        if (
            upload.state is not UploadState.PENDING
            or transfer.state != "uploading"
            or not transfer.storage_upload_id
        ):
            return self._response(upload, transfer, parts=[])

        upload_id, object_key, storage_id = upload.id, upload.object_key, transfer.storage_upload_id
        # The read may be slow. Return the connection and release locks acquired by
        # ownership/scope checks before asking object storage for the part list.
        await self.session.commit()
        parts: list[Part] = []
        storage_error: Exception | None = None
        try:
            parts = await self.storage.multipart_parts(object_key, storage_id)
        except (MinioException, OSError, RuntimeError) as exc:
            storage_error = exc

        # Authorization and transfer state may have changed while S3 was reading.
        # Only the still-current upload may use the S3 result (or report its failure).
        upload, transfer = await self.owned(context, upload_id)
        if (
            upload.state is not UploadState.PENDING
            or transfer.state != "uploading"
            or upload.object_key != object_key
            or transfer.storage_upload_id != storage_id
        ):
            return self._response(upload, transfer, parts=[])
        if storage_error is not None:
            raise ApiError(
                503, "storage_unavailable", "Storage is temporarily unavailable"
            ) from storage_error
        return self._response(upload, transfer, parts=parts)

    def _response(
        self, upload: StorageObject, transfer: MultipartTransfer, *, parts: list[Part]
    ) -> MultipartResponse:
        if self.storage.metrics and parts:
            self.storage.metrics.increment("multipart_parts_observed_total", len(parts))
        return MultipartResponse(
            upload=self.uploads.response(upload),
            transfer_state=cast(
                Literal["uploading", "verifying", "ready", "failed", "cancelled"], transfer.state
            ),
            part_size=transfer.part_size,
            part_count=part_count(upload.expected_size, transfer.part_size),
            parts=[
                MultipartPart(number=p.part_number, size=p.size or 0, etag=p.etag) for p in parts
            ],
            verified_bytes=transfer.verified_bytes,
            error_code=transfer.error_code,
        )
