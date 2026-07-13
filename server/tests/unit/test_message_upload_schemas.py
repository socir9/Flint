from __future__ import annotations

import pytest
from pydantic import ValidationError

from orbitchat.core.ids import uuid7
from orbitchat.messages.schemas import MessageCreate, MessageUpdate, ReactionCreate
from orbitchat.uploads.schemas import UploadPrepareRequest


def test_message_content_and_attachment_validation() -> None:
    attachment_id = uuid7()
    assert MessageCreate(content="  hello  ").content == "hello"
    assert MessageCreate(attachment_ids=[attachment_id]).content is None
    for payload in (
        {},
        {"content": "   "},
        {"attachment_ids": [attachment_id, attachment_id]},
    ):
        with pytest.raises(ValidationError):
            MessageCreate.model_validate(payload)
    with pytest.raises(ValidationError):
        MessageUpdate(content="  ")
    with pytest.raises(ValidationError):
        ReactionCreate(emoji="  ")

    assert MessageCreate.content_must_not_be_blank(None) is None
    assert MessageCreate.content_must_not_be_blank("  direct  ") == "direct"
    with pytest.raises(ValueError, match="cannot be blank"):
        MessageCreate.content_must_not_be_blank("   ")
    assert MessageUpdate.content_must_not_be_blank("  edited  ") == "edited"
    with pytest.raises(ValueError, match="cannot be blank"):
        MessageUpdate.content_must_not_be_blank("   ")
    assert ReactionCreate.emoji_must_not_be_blank("  rocket  ") == "rocket"
    with pytest.raises(ValueError, match="cannot be blank"):
        ReactionCreate.emoji_must_not_be_blank("   ")


def test_upload_prepare_requires_exactly_one_authorized_target() -> None:
    base = {
        "filename": "orbit.png",
        "content_type": "image/png",
        "size": 68,
        "checksum_sha256": "0" * 64,
        "purpose": "attachment",
    }
    channel_id = uuid7()
    conversation_id = uuid7()
    assert UploadPrepareRequest(**base, channel_id=channel_id).channel_id == channel_id
    for targets in ({}, {"channel_id": channel_id, "conversation_id": conversation_id}):
        with pytest.raises(ValidationError):
            UploadPrepareRequest.model_validate({**base, **targets})
