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


def test_configured_origin_receives_only_the_explicit_cors_policy() -> None:
    app = create_app(
        Settings(environment="test", allowed_origins=["https://desktop.orbitchat.example"])
    )
    response = TestClient(app).options(
        "/api/v1/health/live",
        headers={
            "Origin": "https://desktop.orbitchat.example",
            "Access-Control-Request-Method": "GET",
            "Access-Control-Request-Headers": "Authorization,X-Request-ID",
        },
    )

    assert response.status_code == 200
    assert response.headers["access-control-allow-origin"] == ("https://desktop.orbitchat.example")
    assert response.headers["access-control-allow-credentials"] == "true"
    assert "GET" in response.headers["access-control-allow-methods"]
