#!/usr/bin/env sh
set -eu
docker compose -f compose.yaml -f compose.test.yaml --profile test run --rm backend-test
docker compose -f compose.yaml -f compose.e2e.yaml --profile e2e run --rm renderer-test
