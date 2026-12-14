from __future__ import annotations

import pytest
from pydantic import ValidationError

from orbitchat.config import Settings


def _canonical_production_settings(**overrides: object) -> Settings:
    values: dict[str, object] = {
        "environment": "production",
        "jwt_secret": "secure-jwt-value-with-at-least-32-characters",
        "privacy_hmac_secret": "secure-privacy-value-with-at-least-32-characters",
        "minio_secret_key": "secure-minio-value-with-at-least-32-characters",
        "minio_secure": True,
        "minio_public_secure": True,
        "malware_scanner_mode": "clamav",
        "livekit_url": "https://livekit.internal",
        "livekit_public_url": "wss://ghostdrive.zapto.org:9447",
        "livekit_api_secret": "secure-livekit-value-with-at-least-32-characters",
        "allowed_hosts": ["ghostdrive.zapto.org"],
        "allowed_origins": ["orbitchat://app"],
    }
    values.update(overrides)
    return Settings(**values)  # type: ignore[arg-type]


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


def test_production_rejects_external_plaintext_livekit() -> None:
    with pytest.raises(ValidationError, match="private livekit:7880 service"):
        Settings(
            environment="production",
            jwt_secret="secure-jwt-value-with-at-least-32-characters",
            privacy_hmac_secret="secure-privacy-value-with-at-least-32-characters",
            minio_secret_key="secure-minio-value-with-at-least-32-characters",
            minio_secure=True,
            minio_public_secure=True,
            malware_scanner_mode="clamav",
            livekit_url="http://livekit.example.test:7880",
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
    with pytest.raises(ValidationError, match="disabled or ClamAV"):
        Settings(  # type: ignore[arg-type]
            **credentials, minio_public_secure=True, malware_scanner_mode="development_allow"
        )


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


def test_production_requires_the_canonical_allowed_host() -> None:
    with pytest.raises(ValidationError, match="production allowed hosts must be exactly"):
        _canonical_production_settings(allowed_hosts=["*"])


def test_production_requires_the_packaged_renderer_origin() -> None:
    with pytest.raises(ValidationError, match="production allowed origins must be exactly"):
        _canonical_production_settings(allowed_origins=["http://127.0.0.1:5173"])


def test_production_accepts_only_the_canonical_host_and_renderer_origin() -> None:
    settings = _canonical_production_settings()

    assert settings.allowed_hosts == ["ghostdrive.zapto.org"]
    assert settings.allowed_origins == ["orbitchat://app"]


def test_production_allows_only_the_private_docker_service_http_endpoints() -> None:
    settings = _canonical_production_settings(
        minio_endpoint="minio:9000",
        minio_secure=False,
        livekit_url="http://livekit:7880",
    )

    assert settings.minio_endpoint == "minio:9000"
    assert settings.minio_secure is False
    assert settings.livekit_url.host == "livekit"


def test_development_keeps_the_loopback_renderer_origin() -> None:
    settings = Settings(
        environment="development",
        allowed_origins=["http://127.0.0.1:5173"],
    )

    assert settings.allowed_origins == ["http://127.0.0.1:5173"]


@pytest.mark.parametrize(
    "url",
    ["wss://203.0.113.10:9447", "wss://[2001:db8::10]:9447", "wss://livekit.example.test"],
)
def test_production_livekit_rejects_fixed_ips_and_other_hosts(url: str) -> None:
    with pytest.raises(ValidationError, match=r"must use ghostdrive\.zapto\.org DDNS"):
        _canonical_production_settings(livekit_public_url=url)


def test_development_livekit_still_accepts_local_signaling() -> None:
    settings = Settings(livekit_public_url="ws://127.0.0.1:7880")
    assert settings.livekit_public_url.host == "127.0.0.1"
