# Database migrations

Run `uv run alembic upgrade head` from `server/`. Production startup never creates tables;
deployment must run this explicit migration command first. Revisions are generated against a clean
PostgreSQL database, formatted, reviewed, and exercised in both upgrade and supported downgrade
directions.
