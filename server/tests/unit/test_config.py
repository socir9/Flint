from __future__ import annotations

import pytest
from pydantic import ValidationError

from orbitchat.config import Settings


def test_production_rejects_development_secrets() -> None:
    with pytest.raises(ValidationError, match="production credentials"):
        Settings(environment="production")


def test_production_rejects_non_default_but_short_secrets() -> None:
    with pytest.raises(ValidationError, match="at least 32 characters"):
        Settings(
            environment="production",
            jwt_secret="short-jwt-secret",
            privacy_hmac_secret="short-privacy-secret",
            minio_secret_key="short-minio-secret",
            livekit_api_secret="short-livekit-secret",
        )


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
            minio_public_secure=True,
            malware_scanner_mode="clamav",
            livekit_api_secret="secure-livekit-value-with-at-least-32-characters",
        )


def test_production_requires_tls_public_livekit() -> None:
    with pytest.raises(ValidationError, match="public LiveKit URL must use TLS"):
        Settings(
            environment="production",
            jwt_secret="secure-jwt-value-with-at-least-32-characters",
            privacy_hmac_secret="secure-privacy-value-with-at-least-32-characters",
            minio_secret_key="secure-minio-value-with-at-least-32-characters",
            minio_secure=True,
            minio_public_secure=True,
            malware_scanner_mode="clamav",
            livekit_url="https://livekit.internal",
            livekit_api_secret="secure-livekit-value-with-at-least-32-characters",
        )


def test_production_requires_secure_public_storage_and_scanner() -> None:
    credentials = {
        "environment": "production",
        "jwt_secret": "secure-jwt-value-with-at-least-32-characters",
        "privacy_hmac_secret": "secure-privacy-value-with-at-least-32-characters",
        "minio_secret_key": "secure-minio-value-with-at-least-32-characters",
        "minio_secure": True,
        "livekit_api_secret": "secure-livekit-value-with-at-least-32-characters",
    }
    with pytest.raises(ValidationError, match="public object storage must use TLS"):
        Settings(**credentials)  # type: ignore[arg-type]
    with pytest.raises(ValidationError, match="ClamAV scanner"):
        Settings(**credentials, minio_public_secure=True)  # type: ignore[arg-type]


def test_production_metrics_require_a_distinct_strong_token() -> None:
    with pytest.raises(ValidationError, match="metrics require a strong authentication token"):
        Settings(
            environment="production",
            jwt_secret="secure-jwt-value-with-at-least-32-characters",
            privacy_hmac_secret="secure-privacy-value-with-at-least-32-characters",
            minio_secret_key="secure-minio-value-with-at-least-32-characters",
            minio_secure=True,
            minio_public_secure=True,
            malware_scanner_mode="clamav",
            livekit_url="https://livekit.internal",
            livekit_public_url="wss://livekit.example.test",
            livekit_api_secret="secure-livekit-value-with-at-least-32-characters",
            metrics_enabled=True,
        )
