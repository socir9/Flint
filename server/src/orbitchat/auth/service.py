from __future__ import annotations

from dataclasses import dataclass
from datetime import UTC, datetime, timedelta
from uuid import UUID

from redis.exceptions import RedisError
from sqlalchemy import Select, select, update
from sqlalchemy.exc import IntegrityError
from sqlalchemy.ext.asyncio import AsyncSession

from orbitchat.adapters.redis import RedisAdapter
from orbitchat.audit.service import add_audit_event
from orbitchat.auth.security import (
    AccessClaims,
    IssuedAccessToken,
    PasswordManager,
    generate_refresh_token,
    hash_refresh_token,
    issue_access_token,
    normalize_username,
    privacy_hash,
)
from orbitchat.config import Settings
from orbitchat.core.errors import ApiError
from orbitchat.core.ids import uuid7
from orbitchat.db.models import (
    AccountState,
    DeviceSession,
    EventSequence,
    RefreshToken,
    User,
    UserProfile,
)
from orbitchat.moderation.evictions import schedule_user_media_evictions


@dataclass(frozen=True, slots=True)
class ClientMetadata:
    device_name: str
    user_agent: str | None
    ip_address: str
    request_id: str


@dataclass(frozen=True, slots=True)
class AuthResult:
    access: IssuedAccessToken
    refresh_token: str
    session: DeviceSession


@dataclass(frozen=True, slots=True)
class AuthContext:
    user: User
    session: DeviceSession
    claims: AccessClaims


class AuthService:
    def __init__(
        self,
        session: AsyncSession,
        redis: RedisAdapter,
        settings: Settings,
        password_manager: PasswordManager | None = None,
    ) -> None:
        self.session = session
        self.redis = redis
        self.settings = settings
        self.passwords = password_manager or PasswordManager()

    async def _rate_limit(
        self, category: str, identifier: str, *, limit: int | None = None
    ) -> None:
        digest = privacy_hash(identifier, self.settings).hex()
        key = f"rate:{category}:{digest}"
        try:
            allowed, retry_after = await self.redis.rate_limit(
                key,
                limit if limit is not None else self.settings.auth_rate_limit_attempts,
                self.settings.auth_rate_limit_window_seconds,
            )
        except (RedisError, OSError, ConnectionError, TimeoutError) as exc:
            raise ApiError(
                503,
                "rate_limiter_unavailable",
                "Authentication is temporarily unavailable",
            ) from exc
        if not allowed:
            raise ApiError(
                429,
                "rate_limit_exceeded",
                "Too many authentication attempts",
                headers={"Retry-After": str(retry_after)},
            )

    async def _new_session(
        self, user: User, metadata: ClientMetadata, now: datetime
    ) -> tuple[DeviceSession, str]:
        expires_at = now + timedelta(seconds=self.settings.refresh_token_ttl_seconds)
        device_session = DeviceSession(
            id=uuid7(),
            user_id=user.id,
            token_family_id=uuid7(),
            device_name=metadata.device_name.strip()[:100],
            user_agent=metadata.user_agent[:512] if metadata.user_agent else None,
            ip_hash=privacy_hash(metadata.ip_address, self.settings),
            created_at=now,
            last_used_at=now,
            expires_at=expires_at,
            suspicious_reuse=False,
        )
        self.session.add(device_session)
        await self.session.flush()
        plaintext = generate_refresh_token()
        refresh = RefreshToken(
            id=uuid7(),
            session_id=device_session.id,
            token_hash=hash_refresh_token(plaintext),
            created_at=now,
            expires_at=expires_at,
        )
        self.session.add(refresh)
        await self.session.flush()
        return device_session, plaintext

    async def register(
        self,
        *,
        username: str,
        display_name: str,
        password: str,
        metadata: ClientMetadata,
    ) -> AuthResult:
        normalized_display, normalized = normalize_username(username)
        await self._rate_limit(
            "register_ip", metadata.ip_address, limit=self.settings.auth_ip_rate_limit_attempts
        )
        await self._rate_limit(
            "register_global", "global", limit=self.settings.registration_global_rate_limit_attempts
        )
        await self._rate_limit("register", normalized)
        try:
            self.passwords.validate_password(password, normalized)
        except ValueError as exc:
            raise ApiError(
                422,
                "weak_password",
                "Password does not meet the security policy",
                {"reason": str(exc)},
            ) from exc

        existing = await self.session.scalar(
            select(User.id).where(User.normalized_username == normalized)
        )
        if existing is not None:
            raise ApiError(409, "username_unavailable", "Username is unavailable")

        now = datetime.now(UTC)
        user = User(
            id=uuid7(),
            username=normalized_display,
            normalized_username=normalized,
            display_name=display_name.strip(),
            password_hash=await self.passwords.hash(password),
            state=AccountState.ACTIVE,
            created_at=now,
            updated_at=now,
        )
        profile = UserProfile(user_id=user.id, created_at=now, updated_at=now)
        try:
            self.session.add(user)
            await self.session.flush()
            self.session.add_all([profile, EventSequence(user_id=user.id, last_sequence=0)])
            await self.session.flush()
        except IntegrityError as exc:
            await self.session.rollback()
            if "uq_users_normalized_username" in str(exc.orig):
                raise ApiError(409, "username_unavailable", "Username is unavailable") from exc
            raise ApiError(500, "registration_failed", "Account could not be created") from exc
        device_session, plaintext = await self._new_session(user, metadata, now)
        add_audit_event(
            self.session,
            action="auth.registered",
            request_id=metadata.request_id,
            occurred_at=now,
            actor_id=user.id,
            session_id=device_session.id,
            target_type="user",
            target_id=user.id,
            metadata_safe={"device_name": device_session.device_name},
        )
        try:
            await self.session.commit()
        except IntegrityError as exc:
            await self.session.rollback()
            if "uq_users_normalized_username" in str(exc.orig):
                raise ApiError(409, "username_unavailable", "Username is unavailable") from exc
            raise ApiError(500, "registration_failed", "Account could not be created") from exc
        return AuthResult(
            access=issue_access_token(user.id, device_session.id, self.settings, now),
            refresh_token=plaintext,
            session=device_session,
        )

    async def login(self, *, username: str, password: str, metadata: ClientMetadata) -> AuthResult:
        try:
            _, normalized = normalize_username(username)
        except ValueError:
            normalized = username.strip().casefold()[:64]
        await self._rate_limit(
            "login_ip", metadata.ip_address, limit=self.settings.auth_ip_rate_limit_attempts
        )
        await self._rate_limit("login", normalized)

        user = await self.session.scalar(select(User).where(User.normalized_username == normalized))
        verified_hash = user.password_hash if user is not None else None
        password_matches = await self.passwords.verify(verified_hash, password)
        if user is None or not password_matches or user.state is not AccountState.ACTIVE:
            raise ApiError(401, "invalid_credentials", "Invalid username or password")

        # Password verification runs outside the row lock. Refresh the ORM
        # identity before minting a session or rehashing credentials so a
        # concurrent password change/account disable cannot be overwritten.
        user = await self.session.scalar(
            select(User)
            .where(User.id == user.id)
            .with_for_update()
            .execution_options(populate_existing=True)
        )
        if (
            user is None
            or user.state is not AccountState.ACTIVE
            or (
                user.password_hash != verified_hash
                and not await self.passwords.verify(user.password_hash, password)
            )
        ):
            raise ApiError(401, "invalid_credentials", "Invalid username or password")

        now = datetime.now(UTC)
        if self.passwords.needs_rehash(user.password_hash):
            user.password_hash = await self.passwords.hash(password)
            user.updated_at = now
        device_session, plaintext = await self._new_session(user, metadata, now)
        add_audit_event(
            self.session,
            action="auth.logged_in",
            request_id=metadata.request_id,
            occurred_at=now,
            actor_id=user.id,
            session_id=device_session.id,
            target_type="session",
            target_id=device_session.id,
            metadata_safe={"device_name": device_session.device_name},
        )
        await self.session.commit()
        return AuthResult(
            access=issue_access_token(user.id, device_session.id, self.settings, now),
            refresh_token=plaintext,
            session=device_session,
        )

    async def refresh(self, refresh_token: str, *, ip_address: str, request_id: str) -> AuthResult:
        try:
            token_hash = hash_refresh_token(refresh_token)
        except UnicodeEncodeError as exc:
            raise ApiError(401, "invalid_refresh_token", "Refresh token is invalid") from exc
        await self._rate_limit(
            "refresh_ip", ip_address, limit=self.settings.auth_ip_rate_limit_attempts
        )
        await self._rate_limit("refresh", token_hash.hex())
        statement = (
            select(RefreshToken, DeviceSession, User)
            .join(DeviceSession, DeviceSession.id == RefreshToken.session_id)
            .join(User, User.id == DeviceSession.user_id)
            .where(RefreshToken.token_hash == token_hash)
            .with_for_update()
        )
        row = (await self.session.execute(statement)).one_or_none()
        if row is None:
            raise ApiError(401, "invalid_refresh_token", "Refresh token is invalid")

        stored, device_session, user = row
        await self._rate_limit("refresh_session", str(device_session.id))
        now = datetime.now(UTC)
        if stored.used_at is not None or stored.revoked_at is not None:
            device_session.suspicious_reuse = True
            device_session.revoked_at = device_session.revoked_at or now
            await schedule_user_media_evictions(
                self.session, user_id=user.id, session_id=device_session.id, now=now
            )
            await self.session.execute(
                update(RefreshToken)
                .where(RefreshToken.session_id == device_session.id)
                .values(revoked_at=now)
            )
            add_audit_event(
                self.session,
                action="auth.refresh_reuse_detected",
                request_id=request_id,
                occurred_at=now,
                actor_id=user.id,
                session_id=device_session.id,
                target_type="session",
                target_id=device_session.id,
            )
            await self.session.commit()
            raise ApiError(
                401,
                "refresh_reuse_detected",
                "Session was revoked due to refresh token reuse",
            )

        if (
            stored.expires_at <= now
            or device_session.expires_at <= now
            or device_session.revoked_at is not None
            or user.state is not AccountState.ACTIVE
        ):
            stored.revoked_at = stored.revoked_at or now
            await schedule_user_media_evictions(
                self.session, user_id=user.id, session_id=device_session.id, now=now
            )
            await self.session.commit()
            raise ApiError(401, "invalid_refresh_token", "Refresh token is invalid")

        stored.used_at = now
        plaintext = generate_refresh_token()
        self.session.add(
            RefreshToken(
                id=uuid7(),
                session_id=device_session.id,
                parent_token_id=stored.id,
                token_hash=hash_refresh_token(plaintext),
                created_at=now,
                expires_at=device_session.expires_at,
            )
        )
        device_session.last_used_at = now
        device_session.ip_hash = privacy_hash(ip_address, self.settings)
        add_audit_event(
            self.session,
            action="auth.refreshed",
            request_id=request_id,
            occurred_at=now,
            actor_id=user.id,
            session_id=device_session.id,
            target_type="session",
            target_id=device_session.id,
        )
        await self.session.commit()
        return AuthResult(
            access=issue_access_token(user.id, device_session.id, self.settings, now),
            refresh_token=plaintext,
            session=device_session,
        )

    async def logout(self, context: AuthContext, request_id: str) -> None:
        now = datetime.now(UTC)
        device_session = await self.session.scalar(
            select(DeviceSession).where(DeviceSession.id == context.session.id).with_for_update()
        )
        if device_session is None or device_session.user_id != context.user.id:
            raise ApiError(401, "invalid_access_token", "Authentication is required")
        device_session.revoked_at = device_session.revoked_at or now
        await schedule_user_media_evictions(
            self.session, user_id=context.user.id, session_id=device_session.id, now=now
        )
        await self.session.execute(
            update(RefreshToken)
            .where(RefreshToken.session_id == device_session.id, RefreshToken.revoked_at.is_(None))
            .values(revoked_at=now)
        )
        add_audit_event(
            self.session,
            action="auth.logged_out",
            request_id=request_id,
            occurred_at=now,
            actor_id=context.user.id,
            session_id=device_session.id,
            target_type="session",
            target_id=device_session.id,
        )
        await self.session.commit()

    async def logout_all(self, context: AuthContext, request_id: str) -> None:
        now = datetime.now(UTC)
        await schedule_user_media_evictions(self.session, user_id=context.user.id, now=now)
        session_ids = select(DeviceSession.id).where(DeviceSession.user_id == context.user.id)
        await self.session.execute(
            update(DeviceSession)
            .where(DeviceSession.user_id == context.user.id, DeviceSession.revoked_at.is_(None))
            .values(revoked_at=now)
        )
        await self.session.execute(
            update(RefreshToken)
            .where(RefreshToken.session_id.in_(session_ids), RefreshToken.revoked_at.is_(None))
            .values(revoked_at=now)
        )
        add_audit_event(
            self.session,
            action="auth.logged_out_all",
            request_id=request_id,
            occurred_at=now,
            actor_id=context.user.id,
            session_id=context.session.id,
            target_type="user",
            target_id=context.user.id,
        )
        await self.session.commit()

    async def list_sessions(self, context: AuthContext) -> list[DeviceSession]:
        now = datetime.now(UTC)
        statement: Select[tuple[DeviceSession]] = (
            select(DeviceSession)
            .where(
                DeviceSession.user_id == context.user.id,
                DeviceSession.revoked_at.is_(None),
                DeviceSession.expires_at > now,
            )
            .order_by(DeviceSession.last_used_at.desc(), DeviceSession.id.desc())
        )
        return list((await self.session.scalars(statement)).all())

    async def terminate_session(
        self, context: AuthContext, session_id: UUID, request_id: str
    ) -> None:
        device_session = await self.session.scalar(
            select(DeviceSession)
            .where(DeviceSession.id == session_id, DeviceSession.user_id == context.user.id)
            .with_for_update()
        )
        if device_session is None:
            raise ApiError(404, "session_not_found", "Session not found")
        now = datetime.now(UTC)
        device_session.revoked_at = device_session.revoked_at or now
        await schedule_user_media_evictions(
            self.session, user_id=context.user.id, session_id=device_session.id, now=now
        )
        await self.session.execute(
            update(RefreshToken)
            .where(RefreshToken.session_id == device_session.id, RefreshToken.revoked_at.is_(None))
            .values(revoked_at=now)
        )
        add_audit_event(
            self.session,
            action="auth.session_terminated",
            request_id=request_id,
            occurred_at=now,
            actor_id=context.user.id,
            session_id=context.session.id,
            target_type="session",
            target_id=device_session.id,
        )
        await self.session.commit()

    async def change_password(
        self,
        context: AuthContext,
        *,
        current_password: str,
        new_password: str,
        request_id: str,
    ) -> None:
        verified_hash = context.user.password_hash
        if not await self.passwords.verify(verified_hash, current_password):
            raise ApiError(401, "invalid_credentials", "Current password is invalid")
        try:
            self.passwords.validate_password(new_password, context.user.normalized_username)
        except ValueError as exc:
            raise ApiError(
                422,
                "weak_password",
                "Password does not meet the security policy",
                {"reason": str(exc)},
            ) from exc
        user = await self.session.scalar(
            select(User)
            .where(User.id == context.user.id)
            .with_for_update()
            .execution_options(populate_existing=True)
        )
        if user is None or user.state is not AccountState.ACTIVE:
            raise ApiError(401, "invalid_access_token", "Authentication is required")
        if user.password_hash != verified_hash and not await self.passwords.verify(
            user.password_hash, current_password
        ):
            raise ApiError(401, "invalid_credentials", "Current password is invalid")
        now = datetime.now(UTC)
        user.password_hash = await self.passwords.hash(new_password)
        await schedule_user_media_evictions(
            self.session, user_id=user.id, exclude_session_id=context.session.id, now=now
        )
        user.password_changed_at = now
        user.updated_at = now
        other_sessions = select(DeviceSession.id).where(
            DeviceSession.user_id == user.id, DeviceSession.id != context.session.id
        )
        await self.session.execute(
            update(DeviceSession)
            .where(
                DeviceSession.user_id == user.id,
                DeviceSession.id != context.session.id,
                DeviceSession.revoked_at.is_(None),
            )
            .values(revoked_at=now)
        )
        await self.session.execute(
            update(RefreshToken)
            .where(RefreshToken.session_id.in_(other_sessions), RefreshToken.revoked_at.is_(None))
            .values(revoked_at=now)
        )
        add_audit_event(
            self.session,
            action="auth.password_changed",
            request_id=request_id,
            occurred_at=now,
            actor_id=user.id,
            session_id=context.session.id,
            target_type="user",
            target_id=user.id,
        )
        await self.session.commit()
