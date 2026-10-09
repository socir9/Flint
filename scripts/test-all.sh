#!/usr/bin/env sh
set -eu
cd "$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)"
project="orbitchat-suite-$(date +%s)-$$"
# Stop only this invocation's services. Preserve volumes and historical reports.
trap 'docker compose -p "$project" -f compose.test.yaml --profile test down >/dev/null' EXIT
docker compose -p "$project" -f compose.test.yaml --profile test run --build --rm backend-test \
  pytest -q -W error --cov=orbitchat --cov-branch --cov-fail-under=90
docker compose -p "$project" -f compose.e2e.yaml --profile e2e run --build --rm native-quality
