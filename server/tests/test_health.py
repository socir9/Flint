from fastapi.testclient import TestClient

from orbitchat.app import create_app
from orbitchat.config import Settings


def test_live_health() -> None:
    app = create_app(Settings(environment="test"))
    response = TestClient(app).get("/api/v1/health/live")
    assert response.status_code == 200
    assert response.json() == {"status": "live", "components": None}


def test_unversioned_live_alias_for_container_healthcheck() -> None:
    app = create_app(Settings(environment="test"))
    response = TestClient(app).get("/health/live")
    assert response.status_code == 200
