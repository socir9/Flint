# MCP tooling

Detected 2026-07-13: Docker MCP dynamic/profile tools, Context7, Docker Hub, DuckDuckGo, and Playwright tool groups. Docker Hub tag verification was used for `python:3.12-slim-bookworm`, `node:22-bookworm-slim`, `postgres:17-alpine`, `redis:8-alpine`, `minio/minio:RELEASE.2025-04-22T22-12-26Z`, and `minio/mc:RELEASE.2025-03-12T17-29-24Z`. Docker Hub search returned a tool schema error for LiveKit, so its official documentation was used and the image is marked pending tag verification.

No dynamic server was added. No project profile was created: a profile is optional and host-scoped. Proposed minimum profile is `orbitchat-dev` with GitHub Official, Docker Hub, Context7, DuckDuckGo, and Playwright; it must be created only with owner approval. Never export credentials; local MCP configuration is ignored.
