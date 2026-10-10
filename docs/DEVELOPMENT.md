# Development and test commands

Set `DISABLE_TELEMETRY=1`. Use Docker-first development and automated headless
tests. The backend is retained; read [new client](NEW_CLIENT.md) before replacement.

## Backend tests

From the repository root:

```powershell
pwsh -NoProfile -File scripts/test-all.ps1
```

```sh
sh scripts/test-all.sh
```

Each entry point uses a fresh Compose project, runs full backend pytest with
the existing 90% branch-aware coverage gate, propagates failure and stops only
its services. Volumes and evidence remain. The retired client suite is not run.

For a focused run, select an unused project name:

```sh
docker compose -p orbitchat-owned-backend-check -f compose.test.yaml --profile test run --build --rm backend-test pytest -q -W error --cov=orbitchat --cov-branch --cov-fail-under=90
```

Do not run an API publisher against pytest's database, prune unrelated networks
or delete existing data volumes. Existing per-test database/Redis isolation remains.

## Contracts and shared evidence

Contract export belongs to the backend and requires no client installation.
Create the ignored `artifacts` directory first; from `server/`:

```sh
uv sync --frozen --no-editable
uv run python scripts/export_openapi.py --output ../artifacts/openapi.generated.yaml
uv run pytest tests/contract -q -W error
```

Compare export with `contracts/openapi.yaml`; do not overwrite canonical schemas
while implementing a replacement client. From the root, shared tooling checks:

```sh
node --test .github/scripts/test-evidence.test.mjs .github/scripts/verify-machine-evidence.test.mjs
python -m unittest discover -s scripts/tests -v
```

Node serves retained evidence tooling, not a selected client runtime.
Client build/UI/package/media checks are pending its implementation.
