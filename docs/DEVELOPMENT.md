# Development and test commands

All commands assume the canonical repository and do not reference the external agent worktrees.
Set `DISABLE_TELEMETRY=1`; use fake media and headless rendering only.

## Backend

```powershell
Set-Location "I:\orbi chat"
$project='orbitchat-backend-test-local'
docker compose -p $project -f compose.test.yaml --profile test run --build --rm backend-test `
  sh -ec "ruff format --check . && ruff check . && pyright && pytest -q -W error -p no:cacheprovider --cov=orbitchat --cov-branch --cov-fail-under=100"
docker compose -p $project -f compose.test.yaml --profile test down --volumes --remove-orphans
```

Use a unique project name and remove volumes only for that disposable project. Contract, migration,
PostgreSQL, Redis, MinIO, LiveKit authorization, concurrency, WebSocket, and acceptance tests are
part of the full suite.

## Client

```powershell
Set-Location "I:\orbi chat\client"
npm ci --no-audit --no-fund
npm run contracts:generate
npm run contracts:check
npm run test:release
npm run test:e2e:renderer
$env:CI='1'; $env:ELECTRON_TEST_MODE='1'; $env:PLAYWRIGHT_HTML_OPEN='never'
npm run test:e2e:electron
```

## Real integrated renderer

Start an isolated root Compose project with the API published on loopback, then:

```powershell
Set-Location "I:\orbi chat\client"
$env:ORBITCHAT_INTEGRATION_API='http://127.0.0.1:18000/api/v1/'
$env:CI='1'; $env:PLAYWRIGHT_HTML_OPEN='never'
npm run test:e2e:integration
```

The test dynamically registers accounts and uses the production service mode. It validates refresh
cookie persistence, friendship/direct conversation, realtime v1 connection and events, message
creation, direct-to-MinIO upload completion/attachment, and logout. Never point it at development
or production data.
