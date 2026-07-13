FROM python:3.12-slim-bookworm AS runtime
ENV PYTHONDONTWRITEBYTECODE=1 PYTHONUNBUFFERED=1
WORKDIR /app
RUN groupadd --system app && useradd --system --gid app --home-dir /app app
COPY pyproject.toml ./
RUN pip install --no-cache-dir .
COPY src ./src
USER app
EXPOSE 8000
CMD ["uvicorn", "orbitchat.app:app", "--host", "0.0.0.0", "--port", "8000"]
