from __future__ import annotations

from datetime import datetime
from uuid import UUID

from sqlalchemy import and_, or_, select
from sqlalchemy.ext.asyncio import AsyncSession
from sqlalchemy.orm import aliased

from orbitchat.config import Settings
from orbitchat.core.errors import ApiError
from orbitchat.core.pagination import decode_cursor, encode_cursor
from orbitchat.db.models import Permission, ServerBan, User
from orbitchat.moderation.schemas import BanIdentity, ServerBanPage, ServerBanResponse
from orbitchat.permissions.service import require_permission


class BanListService:
    def __init__(self, session: AsyncSession, settings: Settings) -> None:
        self.session = session
        self.settings = settings

    async def list(
        self,
        user_id: UUID,
        server_id: UUID,
        *,
        search: str | None,
        limit: int,
        cursor: str | None,
    ) -> ServerBanPage:
        await require_permission(
            self.session,
            server_id=server_id,
            user_id=user_id,
            permission=Permission.BAN_MEMBERS,
        )
        term = search.strip().casefold() if search else ""
        moderator = aliased(User)
        statement = (
            select(ServerBan, User, moderator)
            .join(User, User.id == ServerBan.user_id)
            .outerjoin(moderator, moderator.id == ServerBan.moderator_id)
            .where(ServerBan.server_id == server_id, ServerBan.revoked_at.is_(None))
        )
        if term:
            statement = statement.where(
                or_(
                    User.username.icontains(term, autoescape=True),
                    User.display_name.icontains(term, autoescape=True),
                )
            )
        if cursor is not None:
            payload = decode_cursor(cursor, self.settings)
            try:
                if (
                    set(payload) != {"server_id", "search", "created_at", "id"}
                    or payload["server_id"] != str(server_id)
                    or payload["search"] != term
                ):
                    raise ValueError("cursor scope mismatch")
                last_time = datetime.fromisoformat(payload["created_at"])
                last_id = UUID(payload["id"])
                if last_time.utcoffset() is None:
                    raise ValueError("cursor requires a timezone")
            except (KeyError, ValueError) as exc:
                raise ApiError(400, "invalid_cursor", "Pagination cursor is invalid") from exc
            statement = statement.where(
                or_(
                    ServerBan.created_at < last_time,
                    and_(ServerBan.created_at == last_time, ServerBan.id < last_id),
                )
            )
        rows = (
            await self.session.execute(
                statement.order_by(ServerBan.created_at.desc(), ServerBan.id.desc()).limit(
                    limit + 1
                )
            )
        ).all()
        selected = rows[:limit]
        next_cursor = None
        if len(rows) > limit:
            last = selected[-1][0]
            next_cursor = encode_cursor(
                {
                    "server_id": str(server_id),
                    "search": term,
                    "created_at": last.created_at.isoformat(),
                    "id": str(last.id),
                },
                self.settings,
            )
        return ServerBanPage(
            items=[
                ServerBanResponse(
                    id=ban.id,
                    server_id=server_id,
                    user=BanIdentity(
                        id=banned.id,
                        username=banned.username,
                        display_name=banned.display_name,
                    ),
                    moderator=(
                        BanIdentity(
                            id=actor.id,
                            username=actor.username,
                            display_name=actor.display_name,
                        )
                        if actor is not None
                        else None
                    ),
                    reason=ban.reason,
                    created_at=ban.created_at,
                )
                for ban, banned, actor in selected
            ],
            next_cursor=next_cursor,
        )
