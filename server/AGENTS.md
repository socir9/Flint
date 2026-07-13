# Backend ownership

Own `server/**`, backend infrastructure, migrations, OpenAPI/realtime schemas, backend workflow, and `docs/coordination/backend.md`. Use `docker compose -f compose.yaml ...` or scripts; do not run host services. Keep FastAPI adapters thin, use async SQLAlchemy, validate all authorization server-side, and test positive/negative permission paths. Commands: `python -m pytest`, `ruff check .`, `pyright` (inside the backend image when dependencies are available).
