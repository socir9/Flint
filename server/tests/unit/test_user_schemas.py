from __future__ import annotations

from orbitchat.users.schemas import UpdateMeRequest


def test_profile_text_normalization_handles_null_blank_and_value() -> None:
    assert UpdateMeRequest.strip_text(None) is None
    assert UpdateMeRequest.strip_text("   ") is None
    assert UpdateMeRequest.strip_text("  orbiting  ") == "orbiting"
