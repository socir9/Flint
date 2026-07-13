from __future__ import annotations

import pytest
from pydantic import ValidationError

from orbitchat.config import Settings


def test_production_rejects_development_secrets() -> None:
    with pytest.raises(ValidationError, match="production credentials"):
        Settings(environment="production")


def test_production_requires_secure_dependency_urls() -> None:
    with pytest.raises(ValidationError, match="object storage must use TLS"):
        Settings(
            environment="production",
            jwt_secret="secure-jwt-value-with-at-least-32-characters",
            privacy_hmac_secret="secure-privacy-value-with-at-least-32-characters",
            minio_secret_key="secure-minio-value-with-at-least-32-characters",
            livekit_api_secret="secure-livekit-value-with-at-least-32-characters",
        )


def test_production_requires_https_livekit() -> None:
    with pytest.raises(ValidationError, match="LiveKit URL must use HTTPS"):
        Settings(
            environment="production",
            jwt_secret="secure-jwt-value-with-at-least-32-characters",
            privacy_hmac_secret="secure-privacy-value-with-at-least-32-characters",
            minio_secret_key="secure-minio-value-with-at-least-32-characters",
            minio_secure=True,
            livekit_api_secret="secure-livekit-value-with-at-least-32-characters",
        )
