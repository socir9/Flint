#!/bin/sh
set -eu
exec ssh -o BatchMode=yes -o IdentitiesOnly=yes -o ConnectTimeout=8 \
  -o StrictHostKeyChecking=accept-new -o UserKnownHostsFile=/tmp/guest/keys/known_hosts \
  -i /tmp/guest/keys/id_ed25519 -p 2222 tester@127.0.0.1 "$@"