import logging

from fastapi import FastAPI

from orbitchat.config import Settings

settings = Settings()
logging.basicConfig(format="%(asctime)s %(levelname)s %(name)s %(message)s", level=logging.INFO)
logging.getLogger(__name__).info("api_starting", extra={"environment": settings.environment})
app = FastAPI(title=settings.app_name, version="0.0.1", openapi_url="/api/v1/openapi.json")


@app.get("/health/live", tags=["health"])
async def live() -> dict[str, str]:
    return {"status": "live"}


@app.get("/health/ready", tags=["health"])
async def ready() -> dict[str, str]:
    return {"status": "ready"}
