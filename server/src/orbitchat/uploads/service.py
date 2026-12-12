from __future__ import annotations

import asyncio
import contextlib
import hmac
from dataclasses import dataclass
from datetime import UTC, datetime, timedelta
from uuid import UUID

from minio.error import S3Error
from sqlalchemy import func, or_, select
from sqlalchemy.ext.asyncio import AsyncSession

from orbitchat.adapters.storage import StorageAdapter, StorageResponse
from orbitchat.audit.service import add_audit_event
from orbitchat.auth.service import AuthContext
from orbitchat.config import Settings
from orbitchat.core.async_io import finish_owned_task
from orbitchat.core.errors import ApiError
from orbitchat.core.ids import uuid7
from orbitchat.db.models import (
    CommunityServer,
    Message,
    MessageAttachment,
    MultipartTransfer,
    StorageObject,
    UploadPurpose,
    UploadState,
    User,
    UserProfile,
)
from orbitchat.messages.service import MessageScope, MessageService
from orbitchat.uploads.budget import SharedSpoolBudget
from orbitchat.uploads.ranges import byte_range
from orbitchat.uploads.scanner import MalwareScanner, ScanLimitExceeded, ScanResult, ScanStatus
from orbitchat.uploads.schemas import (
    UploadCompleteRequest,
    UploadPrepareRequest,
    UploadPrepareResponse,
    UploadResponse,
    VoiceMetadataResponse,
    upload_scan_status,
)
from orbitchat.uploads.spool import UploadSpool, reserve_spool, spool_response
from orbitchat.uploads.validation import (
    UploadInspection,
    UploadValidationError,
    inspect_upload_file,
    validate_claim,
)

COUNTED_QUOTA_STATES = (UploadState.PENDING, UploadState.QUARANTINED, UploadState.READY)


@dataclass(frozen=True, slots=True)
class AuthorizedDownload:
    upload: StorageObject
    response: StorageResponse
    offset: int = 0
    length: int | None = None


class UploadService:
    def __init__(
        self,
        session: AsyncSession,
        storage: StorageAdapter,
        scanner: MalwareScanner,
        settings: Settings,
        budget: SharedSpoolBudget | None = None,
    ) -> None:
        self.session = session
        self.storage = storage
        self.scanner = scanner
        self.settings = settings
        self.budget = budget

    async def prepare_record(
        self,
        context: AuthContext,
        payload: UploadPrepareRequest,
        request_id: str,
    ) -> StorageObject:
        try:
            filename, content_type = validate_claim(
                payload.filename, payload.content_type, payload.purpose
            )
        except UploadValidationError as exc:
            raise ApiError(422, exc.code, exc.message) from exc
        if payload.size >= 1 << 63:
            raise ApiError(422, "upload_size_unsupported", "Size exceeds storage metadata capacity")
        maximum_size = (
            self.settings.voice_max_bytes
            if payload.purpose is UploadPurpose.VOICE_MESSAGE
            else self.settings.upload_max_bytes
        )
        if (
            payload.purpose is not UploadPurpose.ATTACHMENT
            and maximum_size
            and payload.size > maximum_size
        ):
            raise ApiError(413, "upload_too_large", "Upload exceeds the allowed size")
        scope = await self._target_scope(context, payload)
        if payload.purpose is not UploadPurpose.ATTACHMENT:
            await self._reserve_quota(context.user.id, scope, payload.size)
        now = datetime.now(UTC)
        upload_id = uuid7()
        upload = StorageObject(
            id=upload_id,
            owner_id=context.user.id,
            server_id=scope.channel.server_id if scope.channel is not None else None,
            scope_key=scope.key,
            bucket=self.settings.minio_bucket,
            object_key=(f"uploads/{context.user.id}/{now:%Y/%m/%d}/{upload_id.hex}"),
            display_filename=filename,
            claimed_content_type=content_type,
            detected_content_type=None,
            expected_size=payload.size,
            actual_size=None,
            expected_checksum_sha256=payload.checksum_sha256.casefold(),
            actual_checksum_sha256=None,
            state=UploadState.PENDING,
            purpose=payload.purpose,
            created_at=now,
            expires_at=now + timedelta(seconds=self.settings.upload_url_ttl_seconds),
            completed_at=None,
            deleted_at=None,
            scan_result=None,
            image_width=None,
            image_height=None,
            audio_duration_ms=None,
            audio_codec=None,
            waveform=None,
        )
        self.session.add(upload)
        add_audit_event(
            self.session,
            action="upload.prepared",
            request_id=request_id,
            occurred_at=now,
            actor_id=context.user.id,
            session_id=context.session.id,
            target_type="storage_object",
            target_id=upload.id,
            metadata_safe={"purpose": payload.purpose.value, "size": payload.size},
        )
        return upload

    async def prepare(
        self, context: AuthContext, payload: UploadPrepareRequest, request_id: str
    ) -> UploadPrepareResponse:
        upload = await self.prepare_record(context, payload, request_id)
        await self.session.commit()
        try:
            upload_url, upload_fields = await self.storage.presigned_post(
                upload.object_key,
                upload.claimed_content_type,
                upload.expected_size,
                self.settings.upload_url_ttl_seconds,
            )
        except (OSError, RuntimeError, ValueError, S3Error) as exc:
            upload.state = UploadState.REJECTED
            upload.scan_result = "prepare_failed"
            await self.session.commit()
            raise ApiError(503, "storage_unavailable", "Upload storage is unavailable") from exc
        return UploadPrepareResponse(
            **self._response(upload).model_dump(),
            upload_url=upload_url,
            upload_fields=upload_fields,
        )

    async def complete(
        self,
        context: AuthContext,
        upload_id: UUID,
        payload: UploadCompleteRequest,
        request_id: str,
    ) -> UploadResponse:
        upload = await self._owned_for_update(context.user.id, upload_id)
        if await self.session.get(MultipartTransfer, upload_id) is not None:
            raise ApiError(409, "multipart_protocol_required", "Use multipart finalization")
        if upload.state is UploadState.READY:
            return self._response(upload)
        if upload.state not in {UploadState.PENDING, UploadState.QUARANTINED}:
            raise ApiError(409, "upload_not_completable", "Upload cannot be completed")
        with reserve_spool(
            upload.expected_size, self.settings, getattr(self.storage, "metrics", None)
        ):
            if self.budget is not None:
                return await self.budget.run(
                    upload.expected_size,
                    lambda: self._complete(context, upload_id, payload, request_id, upload),
                )
            return await self._complete(context, upload_id, payload, request_id, upload)

    async def _complete(
        self,
        context: AuthContext,
        upload_id: UUID,
        payload: UploadCompleteRequest,
        request_id: str,
        upload: StorageObject,
    ) -> UploadResponse:
        now = datetime.now(UTC)
        expired_authorization = upload.expires_at <= now
        cleanup_deadline = upload.expires_at + timedelta(
            seconds=self.settings.upload_completion_grace_seconds
        )
        if cleanup_deadline <= now:
            upload.state = UploadState.EXPIRED
            await self.session.commit()
            await self._delete_physical(upload)
            raise ApiError(410, "upload_expired", "Upload authorization has expired")
        if payload.waveform is not None and upload.purpose is not UploadPurpose.VOICE_MESSAGE:
            raise ApiError(422, "waveform_not_allowed", "Waveform is only valid for voice messages")
        owner_id = context.user.id
        session_id = context.session.id
        # Each retry claims its own generation. No DB connection/row lock is held while
        # a potentially large object is downloaded, parsed or scanned.
        claim = f"pending:{uuid7().hex}"
        upload.state = UploadState.QUARANTINED
        upload.scan_result = claim
        upload.expires_at = max(
            upload.expires_at,
            datetime.now(UTC)
            + timedelta(seconds=max(300, int(self.settings.clamav_timeout_seconds * 2))),
        )
        await self.session.commit()
        await self.session.close()
        spool: UploadSpool | None = None
        published_key: str | None = None
        try:
            spool = await self._verified_file(upload)
            # Avatars cannot use the visibly-unscanned attachment exception. Refuse
            # unsupported scanner sizes/outages before invoking an image decoder.
            verdict = (
                await self._scan(spool, upload.purpose)
                if upload.purpose is UploadPurpose.AVATAR
                else None
            )
            try:
                inspection_task = asyncio.create_task(
                    asyncio.to_thread(
                        inspect_upload_file, spool.file, upload.claimed_content_type, upload.purpose
                    )
                )
                try:
                    inspection = await asyncio.shield(inspection_task)
                except asyncio.CancelledError:
                    with contextlib.suppress(UploadValidationError, OSError, ValueError):
                        await finish_owned_task(inspection_task)
                    raise
            except UploadValidationError as exc:
                raise ApiError(422, exc.code, exc.message) from exc
            except OSError as exc:
                raise ApiError(503, "storage_unavailable", "Upload storage is unavailable") from exc
            if (
                inspection.audio_duration_ms is not None
                and inspection.audio_duration_ms > self.settings.voice_max_duration_ms
            ):
                raise ApiError(422, "voice_duration_exceeded", "Voice message is too long")
            if verdict is None:
                verdict = await self._scan(spool, upload.purpose)

            # Publish exactly the verified spool under a unique key absent from the POST
            # policy. A replay of the original signed POST can never change READY bytes.
            source_key = upload.object_key
            published_key = f"verified/{upload.id.hex}/{uuid7().hex}"
            try:
                await self.storage.put_file(
                    published_key, spool.file, spool.size, inspection.content_type
                )
            except (S3Error, OSError, RuntimeError, ValueError) as exc:
                raise ApiError(503, "storage_unavailable", "Upload storage is unavailable") from exc
            upload = await self._owned_for_update(owner_id, upload_id)
            if upload.state is UploadState.READY:
                return self._response(upload)
            if upload.state is not UploadState.QUARANTINED or upload.scan_result != claim:
                raise ApiError(409, "upload_not_completable", "Upload cannot be completed")
            self._record_inspection(upload, inspection, payload)
            upload.actual_size = spool.size
            upload.actual_checksum_sha256 = spool.checksum
            upload.object_key = published_key
            completed_at = datetime.now(UTC)
            upload.state = UploadState.READY
            upload.scan_result = verdict.detail[:64]
            upload.completed_at = completed_at
            add_audit_event(
                self.session,
                action="upload.completed",
                request_id=request_id,
                occurred_at=completed_at,
                actor_id=owner_id,
                session_id=session_id,
                target_type="storage_object",
                target_id=upload.id,
                metadata_safe={
                    "content_type": upload.detected_content_type,
                    "size": upload.actual_size,
                },
            )
            # An interrupted COMMIT can have succeeded remotely. Never delete a candidate
            # after entering this boundary; recovery may safely retain an orphan, but must
            # never remove bytes belonging to a committed READY row.
            published_key = None
            await self.session.commit()
            with contextlib.suppress(S3Error, OSError, RuntimeError):
                await self.storage.delete(source_key)
            return self._response(upload)
        except ApiError as exc:
            if exc.code == "upload_object_missing":
                current = await self._owned_for_update(owner_id, upload_id)
                if current.state is UploadState.QUARANTINED and current.scan_result == claim:
                    current.state = (
                        UploadState.EXPIRED if expired_authorization else UploadState.PENDING
                    )
                    current.scan_result = None
                    await self.session.commit()
                    if expired_authorization:
                        await self._delete_physical(current)
                        raise ApiError(
                            410, "upload_expired", "Upload authorization has expired"
                        ) from exc
            if exc.status_code == 422:
                current = await self._owned_for_update(owner_id, upload_id)
                if current.state is UploadState.QUARANTINED and current.scan_result == claim:
                    current.actual_size = upload.actual_size
                    current.actual_checksum_sha256 = upload.actual_checksum_sha256
                    await self._reject(current, exc.code)
            raise
        finally:
            if spool is not None:
                spool.file.close()
            if published_key is not None:
                with contextlib.suppress(S3Error, OSError, RuntimeError):
                    await self.storage.delete(published_key)

    async def _scan(self, spool: UploadSpool, purpose: UploadPurpose) -> ScanResult:
        if self.settings.malware_scanner_mode == "disabled":
            return ScanResult(ScanStatus.NOT_SCANNED, "not_scanned")
        try:
            verdict = await self.scanner.scan(spool.file)
        except ScanLimitExceeded as exc:
            if not self.settings.allow_unscanned_large_uploads or purpose is UploadPurpose.AVATAR:
                raise ApiError(
                    503, "scanner_limit_exceeded", "The scanner cannot fully inspect this file"
                ) from exc
            verdict = ScanResult(ScanStatus.NOT_SCANNED_SIZE, "not_scanned_size")
        except (OSError, ConnectionError, TimeoutError) as exc:
            raise ApiError(503, "scanner_unavailable", "Upload scanner is unavailable") from exc
        if verdict.status is ScanStatus.INFECTED:
            raise ApiError(422, "malware_detected", "Upload was rejected by the safety scanner")
        return verdict

    async def get(self, user_id: UUID, upload_id: UUID) -> UploadResponse:
        upload = await self._authorized(user_id, upload_id)
        return self._response(upload)

    async def authorize_playback(self, user_id: UUID, upload_id: UUID) -> StorageObject:
        upload = await self._authorized(user_id, upload_id)
        if upload.state is not UploadState.READY:
            raise ApiError(404, "upload_not_found", "Upload not found")
        return upload

    async def download(
        self,
        user_id: UUID,
        upload_id: UUID,
        *,
        range_header: str | None = None,
        if_range: str | None = None,
    ) -> AuthorizedDownload:
        upload = await self._authorized(user_id, upload_id)
        if upload.state is not UploadState.READY:
            raise ApiError(404, "upload_not_found", "Upload not found")
        validator = f'"sha256:{upload.actual_checksum_sha256}"'
        selected = byte_range(
            range_header if if_range is None or if_range == validator else None,
            upload.actual_size or 0,
        )
        try:
            response = (
                await self.storage.get(upload.object_key, offset=selected[0], length=selected[1])
                if selected is not None
                else await self.storage.get(upload.object_key)
            )
        except (S3Error, OSError, RuntimeError) as exc:
            raise ApiError(503, "storage_unavailable", "Upload storage is unavailable") from exc
        return AuthorizedDownload(
            upload=upload,
            response=response,
            offset=selected[0] if selected else 0,
            length=selected[1] if selected else None,
        )

    async def delete(self, context: AuthContext, upload_id: UUID, request_id: str) -> None:
        upload = await self._owned_for_update(context.user.id, upload_id)
        transfer = await self.session.get(MultipartTransfer, upload_id)
        if transfer is not None and transfer.state not in {"ready", "cancelled"}:
            # Leave cleanup fenced until any S3 completion already in flight can settle.
            transfer.state = "cancelled"
            transfer.retry_at = None
        if upload.state is UploadState.DELETED:
            return
        attached = await self.session.scalar(
            select(MessageAttachment.id).where(MessageAttachment.storage_object_id == upload.id)
        )
        avatar_profile = await self.session.scalar(
            select(UserProfile.user_id).where(
                (UserProfile.avatar_storage_id == upload.id)
                | (UserProfile.banner_storage_id == upload.id)
            )
        )
        if avatar_profile is not None:
            raise ApiError(409, "upload_in_use", "Change the profile image before deleting it")
        if attached is not None:
            raise ApiError(409, "upload_in_use", "Attached uploads are deleted with their message")
        now = datetime.now(UTC)
        upload.state = UploadState.DELETED
        add_audit_event(
            self.session,
            action="upload.deleted",
            request_id=request_id,
            occurred_at=now,
            actor_id=context.user.id,
            session_id=context.session.id,
            target_type="storage_object",
            target_id=upload.id,
        )
        await self.session.commit()
        if transfer is not None and transfer.state == "cancelled":
            return
        await self._delete_physical(upload)

    async def cleanup_abandoned(self, *, limit: int = 100) -> int:
        now = datetime.now(UTC)
        abandoned_before = now - timedelta(seconds=self.settings.upload_completion_grace_seconds)
        uploads = list(
            (
                await self.session.scalars(
                    select(StorageObject)
                    .where(
                        StorageObject.deleted_at.is_(None),
                        ~select(MultipartTransfer.upload_id)
                        .where(MultipartTransfer.upload_id == StorageObject.id)
                        .exists(),
                        or_(
                            StorageObject.state.in_(
                                (UploadState.REJECTED, UploadState.EXPIRED, UploadState.DELETED)
                            ),
                            (
                                StorageObject.state.in_(
                                    (UploadState.PENDING, UploadState.QUARANTINED)
                                )
                                & (StorageObject.expires_at <= abandoned_before)
                            ),
                        ),
                    )
                    .order_by(StorageObject.created_at, StorageObject.id)
                    .limit(limit)
                    .with_for_update(skip_locked=True)
                )
            ).all()
        )
        for upload in uploads:
            if upload.state in {UploadState.PENDING, UploadState.QUARANTINED}:
                upload.state = UploadState.EXPIRED
        await self.session.commit()
        deleted = 0
        for upload in uploads:
            if await self._delete_physical(upload):
                deleted += 1
        return deleted

    async def _target_scope(
        self, context: AuthContext, payload: UploadPrepareRequest
    ) -> MessageScope:
        if payload.purpose is UploadPurpose.AVATAR:
            return MessageScope(
                key=f"u:{context.user.id}",
                channel=None,
                conversation=None,
                recipients=frozenset({context.user.id}),
            )
        messages = MessageService(self.session, self.settings)
        if payload.channel_id is not None:
            return await messages.channel_scope(
                context.user.id, payload.channel_id, interactive=True, include_recipients=False
            )
        if payload.conversation_id is not None:
            return await messages.direct_scope(
                context.user.id, payload.conversation_id, interactive=True
            )
        raise ApiError(422, "upload_target_required", "Upload target is required")

    async def _reserve_quota(self, user_id: UUID, scope: MessageScope, size: int) -> None:
        if (
            not self.settings.user_storage_quota_bytes
            and not self.settings.server_storage_quota_bytes
        ):
            return
        user = await self.session.scalar(select(User).where(User.id == user_id).with_for_update())
        if user is None:  # pragma: no cover - authenticated user invariant
            raise RuntimeError("upload owner is unavailable")
        user_usage = int(
            await self.session.scalar(
                select(func.coalesce(func.sum(StorageObject.expected_size), 0)).where(
                    StorageObject.owner_id == user_id,
                    StorageObject.state.in_(COUNTED_QUOTA_STATES),
                )
            )
            or 0
        )
        if (
            self.settings.user_storage_quota_bytes
            and user_usage + size > self.settings.user_storage_quota_bytes
        ):
            raise ApiError(413, "user_storage_quota_exceeded", "User storage quota exceeded")
        if scope.channel is None or not self.settings.server_storage_quota_bytes:
            return
        server = await self.session.scalar(
            select(CommunityServer)
            .where(CommunityServer.id == scope.channel.server_id)
            .with_for_update()
        )
        if server is None:  # pragma: no cover - channel foreign key invariant
            raise RuntimeError("upload server is unavailable")
        server_usage = int(
            await self.session.scalar(
                select(func.coalesce(func.sum(StorageObject.expected_size), 0)).where(
                    StorageObject.server_id == server.id,
                    StorageObject.state.in_(COUNTED_QUOTA_STATES),
                )
            )
            or 0
        )
        if server_usage + size > self.settings.server_storage_quota_bytes:
            raise ApiError(413, "server_storage_quota_exceeded", "Server storage quota exceeded")

    async def _owned_for_update(self, owner_id: UUID, upload_id: UUID) -> StorageObject:
        upload = await self.session.scalar(
            select(StorageObject)
            .where(StorageObject.id == upload_id)
            .with_for_update()
            .execution_options(populate_existing=True)
        )
        if upload is None or upload.owner_id != owner_id:
            raise ApiError(404, "upload_not_found", "Upload not found")
        return upload

    async def owned_for_update(self, owner_id: UUID, upload_id: UUID) -> StorageObject:
        return await self._owned_for_update(owner_id, upload_id)

    def response(self, upload: StorageObject) -> UploadResponse:
        return self._response(upload)

    async def _authorized(self, user_id: UUID, upload_id: UUID) -> StorageObject:
        upload = await self.session.get(StorageObject, upload_id)
        if upload is None:
            raise ApiError(404, "upload_not_found", "Upload not found")
        if upload.owner_id == user_id:
            return upload
        if upload.purpose is UploadPurpose.AVATAR:
            from orbitchat.users.service import UserService

            profile = await UserService(self.session, self.settings).get_user(
                user_id, upload.owner_id
            )
            stored = await self.session.get(UserProfile, upload.owner_id)
            visible_banner = (
                stored.banner_storage_id if stored is not None and stored.pill_style == 2 else None
            )
            if upload.id not in {profile.avatar_storage_id, visible_banner}:
                raise ApiError(404, "upload_not_found", "Upload not found")
            return upload
        message = await self.session.scalar(
            select(Message)
            .join(MessageAttachment, MessageAttachment.message_id == Message.id)
            .where(MessageAttachment.storage_object_id == upload.id)
        )
        if message is None:
            raise ApiError(404, "upload_not_found", "Upload not found")
        await MessageService(self.session, self.settings).scope_for_message(
            user_id, message, interactive=False, include_recipients=False
        )
        return upload

    async def _verified_file(self, upload: StorageObject) -> UploadSpool:
        try:
            stat = await self.storage.stat(upload.object_key)
        except S3Error as exc:
            if exc.code in {"NoSuchKey", "NoSuchObject"}:
                raise ApiError(
                    409, "upload_object_missing", "Uploaded object is not available"
                ) from exc
            raise ApiError(503, "storage_unavailable", "Upload storage is unavailable") from exc
        except (OSError, RuntimeError) as exc:
            raise ApiError(503, "storage_unavailable", "Upload storage is unavailable") from exc
        if stat.size != upload.expected_size:
            upload.actual_size = stat.size
            raise ApiError(422, "size_mismatch", "Uploaded size does not match preparation")
        try:
            response = await self.storage.get(upload.object_key)
        except (S3Error, OSError, RuntimeError) as exc:
            raise ApiError(503, "storage_unavailable", "Upload storage is unavailable") from exc
        try:
            spool = await spool_response(
                response,
                upload.expected_size,
                directory=self.settings.upload_spool_directory,
                min_free_bytes=self.settings.upload_spool_min_free_bytes,
            )
        except (S3Error, OSError, RuntimeError) as exc:
            raise ApiError(503, "storage_unavailable", "Upload storage is unavailable") from exc
        upload.actual_size = spool.size
        upload.actual_checksum_sha256 = spool.checksum
        if spool.size != upload.expected_size:
            spool.file.close()
            raise ApiError(422, "size_mismatch", "Uploaded size does not match preparation")
        if not hmac.compare_digest(spool.checksum, upload.expected_checksum_sha256):
            spool.file.close()
            raise ApiError(422, "checksum_mismatch", "Uploaded checksum does not match preparation")
        return spool

    @staticmethod
    def _record_inspection(
        upload: StorageObject,
        inspection: UploadInspection,
        payload: UploadCompleteRequest,
    ) -> None:
        upload.detected_content_type = inspection.content_type
        upload.image_width = inspection.image_width
        upload.image_height = inspection.image_height
        upload.audio_duration_ms = inspection.audio_duration_ms
        upload.audio_codec = inspection.audio_codec
        upload.waveform = payload.waveform

    async def _reject(self, upload: StorageObject, reason: str) -> None:
        upload.state = UploadState.REJECTED
        upload.scan_result = reason[:64]
        await self.session.commit()
        await self._delete_physical(upload)

    async def _delete_physical(self, upload: StorageObject) -> bool:
        try:
            await self.storage.delete(upload.object_key)
        except S3Error as exc:
            if exc.code not in {"NoSuchKey", "NoSuchObject"}:
                return False
        except (OSError, RuntimeError):
            return False
        upload.deleted_at = datetime.now(UTC)
        await self.session.commit()
        return True

    @staticmethod
    def _response(upload: StorageObject) -> UploadResponse:
        voice = None
        if upload.audio_duration_ms is not None and upload.audio_codec is not None:
            voice = VoiceMetadataResponse(
                duration_ms=upload.audio_duration_ms,
                codec=upload.audio_codec,
                mime_type=upload.detected_content_type or upload.claimed_content_type,
                waveform=upload.waveform,
            )
        return UploadResponse(
            id=upload.id,
            state=upload.state,
            purpose=upload.purpose,
            filename=upload.display_filename,
            claimed_content_type=upload.claimed_content_type,
            detected_content_type=upload.detected_content_type,
            expected_size=upload.expected_size,
            actual_size=upload.actual_size,
            checksum_sha256=upload.actual_checksum_sha256,
            scan_status=upload_scan_status(upload.state, upload.scan_result),
            created_at=upload.created_at,
            expires_at=upload.expires_at,
            completed_at=upload.completed_at,
            image_width=upload.image_width,
            image_height=upload.image_height,
            voice=voice,
            download_path=(
                f"/api/v1/uploads/{upload.id}/content"
                if upload.state is UploadState.READY
                else None
            ),
        )
