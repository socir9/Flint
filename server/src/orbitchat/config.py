from __future__ import annotations

from functools import lru_cache
from pathlib import Path
from typing import Literal, Self

from pydantic import AnyHttpUrl, AnyUrl, Field, SecretStr, model_validator
from pydantic_settings import BaseSettings, SettingsConfigDict


class Settings(BaseSettings):
    """Validated runtime configuration.

    Committed defaults are intentionally limited to local development. Production mode rejects
    every default credential so an accidental example deployment fails closed.
    """

    app_name: str = "OrbitChat API"
    environment: Literal["development", "test", "production"] = "development"
    log_format: Literal["human", "json"] = "human"
    log_level: str = "INFO"
    max_request_body_bytes: int = Field(default=1024 * 1024, ge=64 * 1024, le=10 * 1024 * 1024)
    metrics_enabled: bool = False
    metrics_token: SecretStr = SecretStr("development-only-metrics-token-change-me")

    database_url: str = (
        "postgresql+asyncpg://orbitchat_dev:dev-only-password@postgres:5432/orbitchat_dev"
    )
    database_pool_size: int = Field(default=10, ge=1, le=100)
    database_pool_timeout_seconds: float = Field(default=5.0, gt=0, le=60)
    redis_url: str = "redis://redis:6379/0"
    dependency_timeout_seconds: float = Field(default=2.0, gt=0, le=30)

    jwt_secret: SecretStr = SecretStr("development-only-jwt-secret-change-me")
    privacy_hmac_secret: SecretStr = SecretStr("development-only-privacy-hmac-change-me")
    jwt_issuer: str = "orbitchat-api"
    jwt_audience: str = "orbitchat-desktop"
    access_token_ttl_seconds: int = Field(default=900, ge=60, le=3600)
    refresh_token_ttl_seconds: int = Field(default=2_592_000, ge=3600, le=31_536_000)
    token_clock_skew_seconds: int = Field(default=30, ge=0, le=300)

    auth_rate_limit_attempts: int = Field(default=10, ge=1, le=100)
    auth_rate_limit_window_seconds: int = Field(default=60, ge=1, le=3600)
    auth_ip_rate_limit_attempts: int = Field(default=100, ge=1, le=10000)
    registration_global_rate_limit_attempts: int = Field(default=100, ge=1, le=10000)
    message_budget_mode: Literal["off", "observe", "enforce"] = "off"
    message_budget_attempts: int = Field(default=60, ge=1, le=100_000)
    message_budget_window_seconds: int = Field(default=60, ge=1, le=3600)
    invite_rate_limit_attempts: int = Field(default=20, ge=1, le=100)
    invite_rate_limit_window_seconds: int = Field(default=60, ge=1, le=3600)

    minio_endpoint: str = "minio:9000"
    minio_public_endpoint: str = "localhost:9000"
    minio_access_key: str = "orbitchat_dev"
    minio_secret_key: SecretStr = SecretStr("development-only-minio-secret")
    minio_secure: bool = False
    minio_public_secure: bool = False
    minio_bucket: str = "orbitchat"
    minio_region: str = "us-east-1"
    upload_url_ttl_seconds: int = Field(default=900, ge=60, le=3600)
    upload_completion_grace_seconds: int = Field(default=86_400, ge=0)
    upload_spool_directory: Path | None = None
    upload_spool_max_concurrent: int = Field(default=4, ge=1, le=128)
    upload_spool_max_bytes: int = Field(default=0, ge=0)
    upload_spool_min_free_bytes: int = Field(default=64 * 1024 * 1024, ge=0)
    multipart_part_size: int = Field(
        default=64 * 1024 * 1024, ge=5 * 1024 * 1024, le=128 * 1024 * 1024
    )
    multipart_retention_seconds: int = Field(default=7 * 86400, ge=86400, le=30 * 86400)
    multipart_verification_concurrency: int = Field(default=4, ge=1, le=32)
    multipart_worker_enabled: bool = True
    # Legacy limits apply only to avatar/voice purposes, never ordinary attachments.
    upload_max_bytes: int = Field(default=0, ge=0)
    voice_max_bytes: int = Field(default=0, ge=0)
    voice_max_duration_ms: int = Field(default=10 * 60 * 1000, ge=1000, le=3_600_000)
    user_storage_quota_bytes: int = Field(default=0, ge=0)
    server_storage_quota_bytes: int = Field(default=0, ge=0)
    malware_scanner_mode: Literal["disabled", "development_allow", "clamav"] = "disabled"
    clamav_host: str = "clamav"
    clamav_port: int = Field(default=3310, ge=1, le=65535)
    clamav_timeout_seconds: float = Field(default=15.0, gt=0, le=120)
    # Scanner capabilities, not upload ceilings. Keep these aligned with clamd.conf.
    clamav_stream_max_bytes: int = Field(default=100 * 1024 * 1024, ge=0)
    clamav_max_file_bytes: int = Field(default=100 * 1024 * 1024, ge=0)
    clamav_max_scan_bytes: int = Field(default=400 * 1024 * 1024, ge=0)
    clamav_limits_verified: bool = False
    allow_unscanned_large_uploads: bool = False

    livekit_url: AnyHttpUrl = AnyHttpUrl("http://livekit:7880")
    livekit_public_url: AnyUrl = AnyUrl("ws://localhost:7880")
    livekit_api_key: str = "devkey"
    livekit_api_secret: SecretStr = SecretStr("development-only-livekit-secret-change-me")
    livekit_token_ttl_seconds: int = Field(default=300, ge=30, le=900)
    livekit_webhook_clock_skew_seconds: int = Field(default=30, ge=0, le=300)
    livekit_webhook_max_bytes: int = Field(default=256 * 1024, ge=1024, le=1024 * 1024)
    fcm_project_id: str | None = None
    fcm_service_account_json: SecretStr | None = None
    media_token_rate_limit_attempts: int = Field(default=20, ge=1, le=100)
    media_token_rate_limit_window_seconds: int = Field(default=60, ge=1, le=3600)
    media_event_retention_days: int = Field(default=7, ge=1, le=90)

    realtime_heartbeat_seconds: int = Field(default=25, ge=5, le=120)
    realtime_idle_timeout_seconds: int = Field(default=75, ge=15, le=300)
    realtime_session_check_seconds: float = Field(default=2.0, ge=0.05, le=10)
    realtime_queue_size: int = Field(default=128, ge=8, le=2048)
    realtime_replay_limit: int = Field(default=500, ge=1, le=5000)
    realtime_event_retention_days: int = Field(default=7, ge=1, le=90)
    realtime_publisher_enabled: bool = True
    realtime_outbox_poll_seconds: float = Field(default=0.1, ge=0.01, le=5)
    voice_eviction_poll_seconds: float = Field(default=5, ge=0.5, le=300)
    voice_eviction_worker_enabled: bool = True
    voice_reconcile_seconds: float = Field(default=60, ge=5, le=3600)
    presence_ttl_seconds: int = Field(default=90, ge=30, le=600)
    typing_throttle_seconds: int = Field(default=3, ge=1, le=30)
    typing_timeout_seconds: int = Field(default=8, ge=3, le=30)

    allowed_origins: list[str] = Field(default_factory=list)
    allowed_hosts: list[str] = Field(
        default_factory=lambda: ["localhost", "127.0.0.1", "testserver", "api"]
    )

    model_config = SettingsConfigDict(
        env_file=".env",
        env_file_encoding="utf-8",
        env_prefix="ORBITCHAT_",
        extra="ignore",
        case_sensitive=False,
    )

    @model_validator(mode="after")
    def reject_development_secrets_in_production(self) -> Self:
        if self.environment != "production":
            return self
        secrets = (
            self.jwt_secret.get_secret_value(),
            self.privacy_hmac_secret.get_secret_value(),
            self.minio_secret_key.get_secret_value(),
            self.livekit_api_secret.get_secret_value(),
        )
        if any("development-only" in value or "change-me" in value for value in secrets):
            raise ValueError("production credentials must be supplied through the environment")
        if any(len(value) < 32 for value in secrets):
            raise ValueError("production secrets must contain at least 32 characters")
        if not self.minio_secure and self.minio_endpoint != "minio:9000":
            raise ValueError(
                "production object storage must use TLS unless endpoint is the private "
                "minio:9000 service"
            )
        if not self.minio_public_secure:
            raise ValueError("production public object storage must use TLS")
        if self.malware_scanner_mode == "development_allow":
            raise ValueError("production uploads require disabled or ClamAV scanner policy")
        private_livekit_http = (
            self.livekit_url.scheme == "http"
            and self.livekit_url.host == "livekit"
            and self.livekit_url.port == 7880
        )
        if self.livekit_url.scheme != "https" and not private_livekit_http:
            raise ValueError(
                "production LiveKit URL must use HTTPS or the private livekit:7880 service"
            )
        if self.livekit_public_url.scheme not in {"wss", "https"}:
            raise ValueError("production public LiveKit URL must use TLS")
        metrics_token = self.metrics_token.get_secret_value()
        if self.metrics_enabled and (
            "development-only" in metrics_token
            or "change-me" in metrics_token
            or len(metrics_token) < 32
        ):
            raise ValueError("production metrics require a strong authentication token")
        if self.allowed_hosts != ["ghostdrive.zapto.org"]:
            raise ValueError('production allowed hosts must be exactly ["ghostdrive.zapto.org"]')
        if self.allowed_origins != ["orbitchat://app"]:
            raise ValueError('production allowed origins must be exactly ["orbitchat://app"]')
        if self.livekit_public_url.host != "ghostdrive.zapto.org":
            raise ValueError("production public LiveKit URL must use ghostdrive.zapto.org DDNS")
        return self


@lru_cache(maxsize=1)
def get_settings() -> Settings:
    return Settings()
