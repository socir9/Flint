#!/bin/sh
set -eu
apt-get -o APT::Sandbox::User=root update -qq
DEBIAN_FRONTEND=noninteractive apt-get -o APT::Sandbox::User=root install \
  -y -qq --no-install-recommends \
  ca-certificates curl genisoimage openssh-client qemu-system-x86 qemu-utils
printf 'ROLE_A_TOOLS_READY\n'
exec tail -f /dev/null