#!/usr/bin/env sh
set -eu
project=${1:-}
case "$project" in
  orbitchat-suite-*) ;;
  *) echo 'Specify the exact owned orbitchat-suite-* project; unrelated stacks are refused' >&2; exit 1 ;;
esac
case "$project" in *[!a-z0-9-]*) echo 'Invalid test project' >&2; exit 1 ;; esac
if [ "$#" -gt 2 ] || { [ "$#" -eq 2 ] && [ "$2" != '--delete-test-data' ]; }; then
  echo 'Usage: clean-test-env.sh OWNED_PROJECT [--delete-test-data]' >&2
  exit 1
fi
cd "$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)"
if [ "${2:-}" = '--delete-test-data' ]; then
  exec docker compose -p "$project" -f compose.test.yaml --profile test down --volumes
fi
exec docker compose -p "$project" -f compose.test.yaml --profile test down
