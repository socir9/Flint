#!/usr/bin/env sh
set -eu
docker compose -f compose.yaml -f compose.test.yaml -f compose.e2e.yaml --profile test --profile e2e down --volumes --remove-orphans
