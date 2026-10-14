import asyncio
import json
import time
from datetime import UTC,datetime
from uuid import UUID,uuid4

from fastapi.testclient import TestClient
from sqlalchemy import text

from orbitchat.app import create_app
from orbitchat.adapters.redis import RedisAdapter
from orbitchat.config import Settings
from orbitchat.db.session import Database
from orbitchat.realtime.outbox import enqueue_events
from orbitchat.realtime.publisher import OutboxPublisher
from tests.helpers import register,authorization


async def main():
    settings=Settings(environment="test",realtime_publisher_enabled=False,voice_eviction_worker_enabled=False,multipart_worker_enabled=False)
    with TestClient(create_app(settings)) as client:
        token,_,_=register(client,f"outbox.{uuid4().hex[:12]}")
        owner=UUID(client.get("/api/v1/users/me",headers=authorization(token)).json()["id"])
    database=Database(settings)
    redis=RedisAdapter(settings.redis_url)
    async with database.sessions() as session:
        await enqueue_events(session,recipient_user_ids={owner},event_type="message.created",occurred_at=datetime.now(UTC),data={"owned_fixture":True})
        await session.commit()
    entered=asyncio.Event();release=asyncio.Event()
    original=redis.publish_batch
    async def delayed(channel,payloads):
        entered.set();await release.wait();await original(channel,payloads)
    redis.publish_batch=delayed
    publisher=OutboxPublisher(database,redis,poll_seconds=.1)
    started=time.perf_counter();publishing=asyncio.create_task(publisher.publish_once())
    await asyncio.wait_for(entered.wait(),5)
    await asyncio.sleep(.25)
    async with database.sessions() as session:
        count=await session.scalar(text("SELECT count(*) FROM pg_stat_activity WHERE datname=current_database() AND state='idle in transaction' AND query LIKE '%outbox_events%'"))
        started_insert=time.perf_counter()
        await enqueue_events(session,recipient_user_ids={owner},event_type="message.created",occurred_at=datetime.now(UTC),data={"owned_fixture":True})
        await session.commit()
        insertion_ms=(time.perf_counter()-started_insert)*1000
    release.set();published=await publishing
    print(json.dumps({"redis_pause_ms":250,"open_outbox_transactions_during_redis":count,"producer_insert_ms":insertion_ms,"publisher_wall_ms":(time.perf_counter()-started)*1000,"published":published}))
    await publisher.publish_once()
    await redis.close();await database.close()


asyncio.run(main())
