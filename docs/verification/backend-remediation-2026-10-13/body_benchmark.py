import asyncio, importlib.util, json, tracemalloc
from fastapi import Request
from orbitchat.core.middleware import RequestContextMiddleware
from orbitchat.core.metrics import HttpMetrics

spec=importlib.util.spec_from_file_location('old_middleware','/evidence/middleware_before.py')
old=importlib.util.module_from_spec(spec);spec.loader.exec_module(old)
async def unused(*args): pass
async def measure(cls, chunk_size):
    body=b'x'*1024*1024
    chunks=[body[i:i+chunk_size] for i in range(0,len(body),chunk_size)]
    async def receive():
        chunk=chunks.pop(0)
        return {'type':'http.request','body':chunk,'more_body':bool(chunks)}
    request=Request({'type':'http','headers':[]},receive)
    middleware=cls(unused,max_body_bytes=len(body),production=False,metrics=HttpMetrics())
    tracemalloc.start()
    assert await middleware._body_within_limit(request)
    peak=tracemalloc.get_traced_memory()[1];tracemalloc.stop()
    assert await request.body()==body
    return peak
async def main():
    results=[]
    for size in [1024*1024,16*1024]:
        results.append({'chunk_bytes':size,'before_peak_bytes':await measure(old.RequestContextMiddleware,size),
                        'after_peak_bytes':await measure(RequestContextMiddleware,size)})
    print(json.dumps(results,indent=2))
asyncio.run(main())
