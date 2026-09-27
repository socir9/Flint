FROM node:22.23.1-trixie-slim@sha256:4228fca437e45714a3ebd1d4ecd1dcc583cf79f5a940aa025e286b472d93b67c

ENV DISABLE_TELEMETRY=1 DEBIAN_FRONTEND=noninteractive

RUN apt-get update \
    && apt-get install -y --no-install-recommends \
      ca-certificates curl genisoimage openssh-client qemu-system-x86 qemu-utils \
    && rm -rf /var/lib/apt/lists/*

COPY --chown=node:node start.sh probe.sh /opt/virtual-devices/

USER node

CMD ["sh", "/opt/virtual-devices/start.sh"]