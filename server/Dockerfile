# syntax=docker/dockerfile:1.7
FROM python:3.12.16-alpine3.25@sha256:5d6f524024bca435ef0e1202bdc601fa883718491fc0a53bd139d08aeef2d419 AS builder

ENV PYTHONDONTWRITEBYTECODE=1 \
    PYTHONUNBUFFERED=1 \
    UV_COMPILE_BYTECODE=1 \
    UV_LINK_MODE=copy \
    UV_NO_PROGRESS=1
WORKDIR /app
RUN --mount=type=cache,target=/root/.cache/pip \
    python -m pip install --disable-pip-version-check "pip==26.3.1" "uv==0.13.14"
COPY pyproject.toml uv.lock README.md LICENSE ./
# Source-only edits must not reinstall the complete third-party environment.
RUN --mount=type=cache,target=/root/.cache/uv \
    uv sync --frozen --no-dev --no-install-project --no-editable
COPY src ./src
RUN --mount=type=cache,target=/root/.cache/uv \
    uv sync --frozen --no-dev --no-editable

FROM python:3.12.16-alpine3.25@sha256:5d6f524024bca435ef0e1202bdc601fa883718491fc0a53bd139d08aeef2d419 AS runtime

RUN apk add --no-cache ffmpeg=9.1-r0 \
    && python -m pip uninstall --yes pip

ENV PATH="/app/.venv/bin:$PATH" \
    PYTHONDONTWRITEBYTECODE=1 \
    PYTHONUNBUFFERED=1 \
    TMPDIR=/var/lib/orbitchat/upload-spool \
    ORBITCHAT_UPLOAD_SPOOL_DIRECTORY=/var/lib/orbitchat/upload-spool
WORKDIR /app
RUN addgroup --system --gid 10001 app \
    && adduser --system --disabled-password --no-create-home --uid 10001 --ingroup app app \
    && mkdir -p /var/lib/orbitchat/upload-spool \
    && chown app:app /var/lib/orbitchat/upload-spool \
    && chmod 0700 /var/lib/orbitchat/upload-spool
COPY --from=builder --chown=app:app /app/.venv /app/.venv
COPY --chown=app:app alembic.ini ./
COPY --chown=app:app migrations ./migrations
USER 10001:10001
EXPOSE 8000
HEALTHCHECK --interval=10s --timeout=3s --start-period=10s --retries=3 \
    CMD ["python", "-c", "import urllib.request; urllib.request.urlopen('http://127.0.0.1:8000/health/live', timeout=2)"]
CMD ["uvicorn", "orbitchat.app:app", "--host", "0.0.0.0", "--port", "8000", "--no-access-log"]
