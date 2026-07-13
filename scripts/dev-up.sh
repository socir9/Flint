#!/usr/bin/env sh
set -eu
test -f .env || { echo 'Copy .env.example to .env first.'; exit 1; }
docker compose up -d "$@"
