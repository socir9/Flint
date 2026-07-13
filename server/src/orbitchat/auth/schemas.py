from __future__ import annotations

from datetime import datetime
from typing import Literal
from uuid import UUID

from pydantic import BaseModel, Field, SecretStr, field_validator

from orbitchat.auth.security import normalize_username


class RegisterRequest(BaseModel):
    username: str = Field(
        min_length=3,
        max_length=32,
        pattern=r"^[A-Za-z0-9_.]+$",
        examples=["ada.lovelace"],
    )
    display_name: str = Field(min_length=1, max_length=64, examples=["Ada"])
    password: SecretStr = Field(min_length=12, max_length=1024)
    device_name: str = Field(min_length=1, max_length=100, examples=["Ada's laptop"])

    @field_validator("username")
    @classmethod
    def validate_username(cls, value: str) -> str:
        display, _ = normalize_username(value)
        return display

    @field_validator("display_name", "device_name")
    @classmethod
    def strip_required_text(cls, value: str) -> str:
        stripped = value.strip()
        if not stripped:
            raise ValueError("value cannot be blank")
        return stripped


class LoginRequest(BaseModel):
    username: str = Field(min_length=1, max_length=64)
    password: SecretStr = Field(min_length=1, max_length=1024)
    device_name: str = Field(min_length=1, max_length=100)

    @field_validator("device_name")
    @classmethod
    def strip_device_name(cls, value: str) -> str:
        stripped = value.strip()
        if not stripped:
            raise ValueError("device name cannot be blank")
        return stripped


class ChangePasswordRequest(BaseModel):
    current_password: SecretStr = Field(min_length=1, max_length=1024)
    new_password: SecretStr = Field(min_length=12, max_length=1024)


class SessionResponse(BaseModel):
    id: UUID
    device_name: str
    created_at: datetime
    last_used_at: datetime
    expires_at: datetime
    current: bool


class AuthResponse(BaseModel):
    access_token: str = Field(description="Short-lived JWT access token")
    token_type: Literal["Bearer"] = "Bearer"
    expires_in: int = Field(gt=0, description="Access-token lifetime in seconds")
    session: SessionResponse


class SessionsResponse(BaseModel):
    items: list[SessionResponse]
