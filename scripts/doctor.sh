#!/usr/bin/env sh
set -eu
for command in git docker node npm python; do command -v "$command" >/dev/null || { echo "Missing: $command"; exit 1; }; done
docker compose --env-file .env.example config --quiet
git status --short --branch
git worktree list
