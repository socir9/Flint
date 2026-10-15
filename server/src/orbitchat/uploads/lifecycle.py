from __future__ import annotations

from uuid import UUID

from sqlalchemy import Select, exists, or_, select, update
from sqlalchemy.ext.asyncio import AsyncSession

from orbitchat.db.models import (
    CommunityServer,
    Message,
    MessageAttachment,
    StorageObject,
    UploadPurpose,
    UploadState,
    UserProfile,
)


async def retire_message_files(session: AsyncSession, messages: Select[tuple[UUID]]) -> None:
    """Mark attached bytes before message cascades, in the caller's transaction.

    Callers lock the owning channels first, preventing concurrent attachment
    insertion. Lock messages before storage, matching individual message deletion.
    Physical deletion stays with the existing retryable cleanup workers.
    """
    await session.execute(
        select(Message.id).where(Message.id.in_(messages)).order_by(Message.id).with_for_update()
    )
    attached = select(MessageAttachment.storage_object_id).where(
        MessageAttachment.message_id.in_(messages)
    )
    await session.execute(
        update(StorageObject)
        .where(
            StorageObject.id.in_(attached),
            StorageObject.state == UploadState.READY,
            StorageObject.purpose.in_((UploadPurpose.ATTACHMENT, UploadPurpose.VOICE_MESSAGE)),
            ~exists().where(
                or_(
                    UserProfile.avatar_storage_id == StorageObject.id,
                    UserProfile.banner_storage_id == StorageObject.id,
                )
            ),
            ~exists().where(CommunityServer.icon_storage_id == StorageObject.id),
            ~exists().where(
                MessageAttachment.storage_object_id == StorageObject.id,
                MessageAttachment.message_id.not_in(messages),
            ),
        )
        .values(state=UploadState.DELETED, deleted_at=None)
    )
