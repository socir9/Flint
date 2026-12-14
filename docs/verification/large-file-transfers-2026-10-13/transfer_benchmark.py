"""Owned 16 MiB real MinIO transfers; Python allocations, not system RSS."""
import asyncio
import hashlib
import json
import os
import statistics
import time
import tracemalloc
import logging
from pathlib import Path
from uuid import uuid4

from fastapi.testclient import TestClient

from orbitchat.app import create_app
from orbitchat.config import Settings
from orbitchat.db.session import Database
from orbitchat.uploads.worker import MultipartWorker
from tests.helpers import authorization
from tests.integration.test_uploads_api import _account,_community,_prepare,_upload
from tests.integration.test_multipart_api import prepare,put


async def main():
    settings=Settings(environment="test",multipart_worker_enabled=False,realtime_publisher_enabled=False,voice_eviction_worker_enabled=False,minio_public_endpoint="minio:9000")
    results={"scope":"16 MiB real byte transfers; Python tracemalloc allocations, not whole-process RSS; three repetitions","legacy":[],"multipart":[]}
    data=b"x"*(16*1024*1024)
    with TestClient(create_app(settings)) as client:
        logging.getLogger("httpx2").setLevel(logging.WARNING)
        suffix=uuid4().hex[:8]
        owner,_=_account(client,f"bench.{suffix}")
        peer,_=_account(client,f"benchpeer.{suffix}")
        _,channel=_community(client,owner,peer)
        storage=client.app.state.resources.storage
        original_get=storage.get;original_put=storage.put_file
        stats={"read":0,"put":0,"spool":0}
        async def observed_get(key,**kwargs):
            response=await original_get(key,**kwargs)
            class Response:
                def read(self,amount=None):
                    chunk=response.read(amount);stats["read"]+=len(chunk);return chunk
                def close(self): response.close()
                def release_conn(self): response.release_conn()
            return Response()
        async def observed_put(key,file,size,mime):
            stats["put"]+=size
            stats["spool"]=max(stats["spool"],os.fstat(file.fileno()).st_blocks*512)
            await original_put(key,file,size,mime)
        storage.get=observed_get;storage.put_file=observed_put
        database=Database(settings);worker=MultipartWorker(database,storage,settings)
        for protocol in ("legacy","multipart"):
            for _ in range(3):
                if protocol=="legacy":
                    metadata=_prepare(client,owner,channel,data,filename="measure.bin",content_type="application/octet-stream").json()
                    assert _upload(metadata,data,"measure.bin","application/octet-stream") in (200,204)
                    upload=metadata["id"]
                else:
                    metadata=prepare(client,owner,channel,data)
                    upload=metadata["upload"]["id"]
                    for number in range(1,metadata["part_count"]+1):
                        begin=(number-1)*metadata["part_size"]
                        put(client,owner,upload,number,data[begin:begin+metadata["part_size"]])
                stats.update(read=0,put=0,spool=0)
                tracemalloc.start();started=time.perf_counter()
                if protocol=="legacy":
                    response=client.post(f"/api/v1/uploads/{upload}/complete",headers=authorization(owner),json={})
                    assert response.status_code==200,response.text
                    acceptance=(time.perf_counter()-started)*1000
                else:
                    response=client.post(f"/api/v1/uploads/{upload}/multipart/finalize",headers=authorization(owner))
                    assert response.status_code==202,response.text
                    acceptance=(time.perf_counter()-started)*1000
                    assert await worker.run_once()
                elapsed=(time.perf_counter()-started)*1000
                _,peak=tracemalloc.get_traced_memory();tracemalloc.stop()
                ready=client.get(f"/api/v1/uploads/{upload}",headers=authorization(owner)).json()
                assert ready["state"]=="ready" and ready["checksum_sha256"]==hashlib.sha256(data).hexdigest()
                results[protocol].append({"acceptance_ms":acceptance,"ready_ms":elapsed,"python_peak_bytes":peak,"storage_read_bytes":stats["read"],"api_to_storage_publish_bytes":stats["put"],"spool_allocated_bytes":stats["spool"]})
                assert client.delete(f"/api/v1/uploads/{upload}",headers=authorization(owner)).status_code==204
                await worker.cleanup_once()
        await database.close()
    for protocol in ("legacy","multipart"):
        results[protocol+"_medians"]={key:statistics.median(row[key] for row in results[protocol]) for key in results[protocol][0]}
    Path("/results/transfers.json").write_text(json.dumps(results,indent=2)+"\n")
    print(json.dumps(results,indent=2))


asyncio.run(main())
