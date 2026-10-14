"""Real PostgreSQL session-guard workload, synthetic connection counts (not socket load)."""
import asyncio
import json
import statistics
import time
import argparse
from datetime import UTC,datetime,timedelta
from uuid import uuid4

from fastapi.testclient import TestClient
from sqlalchemy import event

from orbitchat.app import create_app
from orbitchat.api.dependencies import authenticate_access_claims
from orbitchat.auth.security import decode_access_token
from orbitchat.config import Settings
from orbitchat.db.session import Database
from orbitchat.db.models import DeviceSession
from orbitchat.auth.checks import SessionCheckBatch
from tests.helpers import register


async def main():
    parser=argparse.ArgumentParser();parser.add_argument("--mode",choices=["before","after"],required=True)
    args=parser.parse_args()
    settings=Settings(environment="test",realtime_publisher_enabled=False,voice_eviction_worker_enabled=False,multipart_worker_enabled=False)
    with TestClient(create_app(settings)) as client:
        token,_,_=register(client,f"guard.{uuid4().hex[:12]}")
        claims=decode_access_token(token,settings)
    database=Database(settings)
    checker=SessionCheckBatch(database)
    claims_list=[]
    now=datetime.now(UTC)
    async with database.sessions() as session:
        for _ in range(1000):
            sid=uuid4()
            session.add(DeviceSession(id=sid,user_id=claims.sub,token_family_id=uuid4(),device_name="synthetic guard device",created_at=now,last_used_at=now,expires_at=now+timedelta(days=1),suspicious_reuse=False))
            claims_list.append(claims.model_copy(update={"sid":sid}))
        await session.commit()
    queries=[0]
    event.listen(database.engine.sync_engine,"after_cursor_execute",lambda *_:queries.__setitem__(0,queries[0]+1))
    gate=asyncio.Semaphore(10)
    async def check(claim):
        if args.mode=="after":
            await checker.check(claim)
        else:
            async with gate,database.sessions() as session:
                await authenticate_access_claims(claim,session)
    results=[]
    for count in (100,500,1000):
        runs=[]
        for _ in range(3):
            queries[0]=0;started=time.perf_counter()
            await asyncio.gather(*(check(claim) for claim in claims_list[:count]))
            runs.append({"sql":queries[0],"milliseconds":(time.perf_counter()-started)*1000})
        results.append({"simulated_connections":count,"period_seconds":2,"sql_per_period":statistics.median(r["sql"] for r in runs),"sql_per_second":statistics.median(r["sql"] for r in runs)/2,"median_burst_ms":statistics.median(r["milliseconds"] for r in runs),"runs":runs})
    await checker.close()
    await database.close()
    print(json.dumps({"mode":args.mode,"scope":"real PostgreSQL guard queries and 1000 distinct device rows; synthetic connection population, not 1000 physical sockets","results":results},indent=2))


asyncio.run(main())
