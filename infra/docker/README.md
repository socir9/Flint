# Docker hardening

Do not mount Docker sockets, display/audio sockets, media devices, or host capture resources. Prefer non-root processes, no-new-privileges and small pinned images.

## Incremental backend builds

Both backend Dockerfiles install locked dependencies before copying `src/`,
then install the application non-editably. A source-only change now reuses the
dependency layer; dependency/lockfile changes still invalidate it. Existing uv/pip
BuildKit cache mounts, pinned Python/uv, runtime user and health checks remain.
`server/.dockerignore` keeps local environments, caches and credentials out of the
actual Compose build context, without excluding tests needed by Dockerfile.test.
This follows the [uv intermediate-layer guidance](https://docs.astral.sh/uv/guides/integration/docker/#intermediate-layers).

```powershell
# Syntax/policy only, no dependency install or services:
docker buildx build --check -f server/Dockerfile server
# Build an image only when needed (uses the existing builder/cache):
docker build -f server/Dockerfile -t orbitchat-api:YOUR_UNIQUE_TAG server
```

Do not add `--no-cache`, prune caches, or rebuild during deployment of an already
verified image. Reuse the existing deployment runbook with an immutable image ID,
saved previous config/image, migrations and health/client-facing readback. These
changes do not deploy anything, mutate Compose services or replace rollback.

## Test Evidence

```json
{
  "version":1,
  "tests":[
    {"platform":"Windows","kind":"automated","area":"infrastructure","command":"python -m unittest discover -s server/tests/unit -p test_build_cache.py; git diff --check","environment":"Windows, Python 3; static Dockerfile/context invariants","result":"PASS","source":"self-reported","artifact":"server/tests/unit/test_build_cache.py"},
    {"platform":"Linux","kind":"automated","area":"backend","command":"pytest -q /source/tests/unit/test_build_cache.py -p no:cacheprovider; ruff check --config /source/pyproject.toml /source/tests/unit/test_build_cache.py","environment":"Existing local backend test container; no network/services, read-only source","result":"PASS","source":"self-reported","artifact":"server/tests/unit/test_build_cache.py"},
    {"platform":"Linux","kind":"automated","area":"infrastructure","command":"docker buildx build --check -f server/Dockerfile server; docker buildx build --check -f server/Dockerfile.test server","environment":"Docker Desktop Linux BuildKit, existing builder/cache","result":"PASS","source":"self-reported","artifact":"server/Dockerfile; server/Dockerfile.test"}
  ],
  "limitations":["No production deployment, full backend suite or end-to-end image timing comparison. Layer separation is an expected cache benefit, not a measured complete-build speedup.","Two backend fixture tests passed in 0.30s in Linux; BuildKit checks completed without warnings. Initial import-order lint failure corrected and rechecked."]
}
```
