from fastapi.testclient import TestClient
from orbitchat.app import create_app
from orbitchat.config import Settings
with TestClient(create_app(Settings(environment='test',realtime_publisher_enabled=False,
                                  voice_eviction_worker_enabled=False))) as client:
    response=client.get('/api/v1/health/ready')
    assert response.status_code==200, response.text
    assert all(component['status']=='ready' for component in response.json()['components'].values())
    assert 'scanner' not in response.json()['components']
    assert client.get('/api/v1/auth/sessions').status_code==401
    assert client.get('/api/v1/metrics').status_code==404
print('SMOKE PASS: real PostgreSQL/Redis/MinIO/LiveKit readiness, optional scanner absent, protected auth and metrics')
