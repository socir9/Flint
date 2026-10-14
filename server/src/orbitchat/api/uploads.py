from __future__ import annotations

import asyncio
import contextlib
from collections.abc import AsyncIterator
from typing import Any
from urllib.parse import quote
from uuid import UUID

from fastapi import APIRouter, Request, Response, status
from fastapi.responses import StreamingResponse

from orbitchat.api.dependencies import (
    AuthDependency,
    RequestIdDependency,
    ScannerDependency,
    SessionDependency,
    SettingsDependency,
    StorageDependency,
    UploadBudgetDependency,
)
from orbitchat.core.async_io import finish_owned_task
from orbitchat.core.errors import ErrorEnvelope
from orbitchat.uploads.multipart import MultipartService
from orbitchat.uploads.schemas import (
    MultipartPrepareRequest,
    MultipartResponse,
    MultipartUrl,
    MultipartUrlsRequest,
    UploadCompleteRequest,
    UploadPrepareRequest,
    UploadPrepareResponse,
    UploadResponse,
)
from orbitchat.uploads.service import AuthorizedDownload, UploadService

router = APIRouter(prefix="/uploads", tags=["uploads"])
ERRORS: dict[int | str, dict[str, Any]] = {
    401: {"model": ErrorEnvelope, "description": "Authentication required"},
    403: {"model": ErrorEnvelope, "description": "Upload target authorization denied"},
    404: {"model": ErrorEnvelope, "description": "Upload not found"},
    409: {"model": ErrorEnvelope, "description": "Upload state conflict"},
    410: {"model": ErrorEnvelope, "description": "Upload authorization expired"},
    413: {"model": ErrorEnvelope, "description": "Upload or quota limit exceeded"},
    422: {"model": ErrorEnvelope, "description": "Upload validation failed"},
    503: {"model": ErrorEnvelope, "description": "Storage or scanner unavailable"},
}


def _service(
    session: SessionDependency,
    storage: StorageDependency,
    scanner: ScannerDependency,
    settings: SettingsDependency,
) -> UploadService:
    return UploadService(session, storage, scanner, settings)


@router.post(
    "/prepare",
    response_model=UploadPrepareResponse,
    status_code=status.HTTP_201_CREATED,
    responses=ERRORS,
    operation_id="uploadsPrepare",
)
async def prepare_upload(
    payload: UploadPrepareRequest,
    context: AuthDependency,
    session: SessionDependency,
    storage: StorageDependency,
    scanner: ScannerDependency,
    settings: SettingsDependency,
    request_id: RequestIdDependency,
) -> UploadPrepareResponse:
    return await _service(session, storage, scanner, settings).prepare(context, payload, request_id)


@router.post(
    "/multipart",
    response_model=MultipartResponse,
    status_code=201,
    responses=ERRORS,
    operation_id="uploadsMultipartPrepare",
)
async def prepare_multipart(
    payload: MultipartPrepareRequest,
    context: AuthDependency,
    session: SessionDependency,
    storage: StorageDependency,
    scanner: ScannerDependency,
    settings: SettingsDependency,
    request_id: RequestIdDependency,
) -> MultipartResponse:
    return await MultipartService(_service(session, storage, scanner, settings)).prepare(
        context, payload, request_id
    )


@router.get(
    "/{upload_id}/multipart",
    response_model=MultipartResponse,
    responses=ERRORS,
    operation_id="uploadsMultipartStatus",
)
async def multipart_status(
    upload_id: UUID,
    context: AuthDependency,
    session: SessionDependency,
    storage: StorageDependency,
    scanner: ScannerDependency,
    settings: SettingsDependency,
) -> MultipartResponse:
    service = MultipartService(_service(session, storage, scanner, settings))
    upload, transfer = await service.owned(context, upload_id)
    return await service.response(upload, transfer)


@router.post(
    "/{upload_id}/multipart/parts",
    response_model=list[MultipartUrl],
    responses=ERRORS,
    operation_id="uploadsMultipartPartUrls",
)
async def multipart_urls(
    upload_id: UUID,
    payload: MultipartUrlsRequest,
    context: AuthDependency,
    session: SessionDependency,
    storage: StorageDependency,
    scanner: ScannerDependency,
    settings: SettingsDependency,
) -> list[MultipartUrl]:
    result = await MultipartService(_service(session, storage, scanner, settings)).urls(
        context, upload_id, payload.numbers
    )
    if payload.retry_reason is not None and storage.metrics is not None:
        storage.metrics.increment("multipart_part_retries_reported_total", len(payload.numbers))
        storage.metrics.increment("multipart_part_errors_reported_total", len(payload.numbers))
    return result


@router.post(
    "/{upload_id}/multipart/finalize",
    response_model=MultipartResponse,
    status_code=202,
    responses=ERRORS,
    operation_id="uploadsMultipartFinalize",
)
async def finalize_multipart(
    upload_id: UUID,
    context: AuthDependency,
    session: SessionDependency,
    storage: StorageDependency,
    scanner: ScannerDependency,
    settings: SettingsDependency,
) -> MultipartResponse:
    return await MultipartService(_service(session, storage, scanner, settings)).finalize(
        context, upload_id
    )


@router.delete(
    "/{upload_id}/multipart",
    status_code=204,
    responses=ERRORS,
    operation_id="uploadsMultipartCancel",
)
async def cancel_multipart(
    upload_id: UUID,
    context: AuthDependency,
    session: SessionDependency,
    storage: StorageDependency,
    scanner: ScannerDependency,
    settings: SettingsDependency,
) -> Response:
    await MultipartService(_service(session, storage, scanner, settings)).cancel(context, upload_id)
    return Response(status_code=204)


@router.post(
    "/{upload_id}/complete",
    response_model=UploadResponse,
    responses=ERRORS,
    operation_id="uploadsComplete",
)
async def complete_upload(
    upload_id: UUID,
    payload: UploadCompleteRequest,
    context: AuthDependency,
    session: SessionDependency,
    storage: StorageDependency,
    scanner: ScannerDependency,
    settings: SettingsDependency,
    request_id: RequestIdDependency,
    budget: UploadBudgetDependency,
) -> UploadResponse:
    return await UploadService(session, storage, scanner, settings, budget).complete(
        context, upload_id, payload, request_id
    )


@router.get(
    "/{upload_id}",
    response_model=UploadResponse,
    responses=ERRORS,
    operation_id="uploadsGet",
)
async def get_upload(
    upload_id: UUID,
    context: AuthDependency,
    session: SessionDependency,
    storage: StorageDependency,
    scanner: ScannerDependency,
    settings: SettingsDependency,
) -> UploadResponse:
    return await _service(session, storage, scanner, settings).get(context.user.id, upload_id)


async def _stream_download(download: AuthorizedDownload) -> AsyncIterator[bytes]:
    try:
        while True:
            reading = asyncio.create_task(asyncio.to_thread(download.response.read, 64 * 1024))
            try:
                chunk = await asyncio.shield(reading)
            except asyncio.CancelledError:
                with contextlib.suppress(Exception):
                    await finish_owned_task(reading)
                raise
            if not chunk:
                break
            yield chunk
    finally:
        with contextlib.suppress(OSError, RuntimeError):
            download.response.close()
        with contextlib.suppress(OSError, RuntimeError):
            download.response.release_conn()


@router.get(
    "/{upload_id}/content",
    responses={
        **ERRORS,
        200: {
            "description": "Authorized attachment bytes",
            "content": {
                "application/octet-stream": {"schema": {"type": "string", "format": "binary"}}
            },
        },
        206: {
            "description": "Authorized single byte range of the original attachment",
            "content": {
                "application/octet-stream": {"schema": {"type": "string", "format": "binary"}}
            },
        },
        416: {"model": ErrorEnvelope, "description": "Authorized byte range is unsatisfiable"},
    },
    operation_id="uploadsDownload",
)
async def download_upload(
    upload_id: UUID,
    request: Request,
    context: AuthDependency,
    session: SessionDependency,
    storage: StorageDependency,
    scanner: ScannerDependency,
    settings: SettingsDependency,
) -> StreamingResponse:
    download = await _service(session, storage, scanner, settings).download(
        context.user.id,
        upload_id,
        range_header=request.headers.get("range"),
        if_range=request.headers.get("if-range"),
    )
    filename = download.upload.display_filename
    ascii_filename = filename.encode("ascii", "ignore").decode().replace('"', "") or "download"
    content_type = download.upload.detected_content_type or "application/octet-stream"
    content_length = str(
        download.length if download.length is not None else download.upload.actual_size
    )
    # Authentication and metadata access are complete. Slow storage/client streams must
    # not retain the request's SQL connection for the lifetime of the download.
    try:
        await session.close()
    except BaseException:
        with contextlib.suppress(OSError, RuntimeError):
            download.response.close()
        with contextlib.suppress(OSError, RuntimeError):
            download.response.release_conn()
        raise
    return StreamingResponse(
        _stream_download(download),
        status_code=206 if download.length is not None else 200,
        media_type=content_type,
        headers={
            "Content-Length": content_length,
            "Accept-Ranges": "bytes",
            "ETag": f'"sha256:{download.upload.actual_checksum_sha256}"',
            **(
                {
                    "Content-Range": (
                        f"bytes {download.offset}-{download.offset + download.length - 1}"
                        f"/{download.upload.actual_size}"
                    )
                }
                if download.length is not None
                else {}
            ),
            "Content-Disposition": (
                f"attachment; filename=\"{ascii_filename}\"; filename*=UTF-8''{quote(filename)}"
            ),
            "Content-Security-Policy": "default-src 'none'; sandbox",
            "X-Content-Type-Options": "nosniff",
            "Cache-Control": "private, no-store",
        },
    )


@router.delete(
    "/{upload_id}",
    status_code=status.HTTP_204_NO_CONTENT,
    responses=ERRORS,
    operation_id="uploadsDelete",
)
async def delete_upload(
    upload_id: UUID,
    context: AuthDependency,
    session: SessionDependency,
    storage: StorageDependency,
    scanner: ScannerDependency,
    settings: SettingsDependency,
    request_id: RequestIdDependency,
) -> Response:
    await _service(session, storage, scanner, settings).delete(context, upload_id, request_id)
    return Response(status_code=status.HTTP_204_NO_CONTENT)
