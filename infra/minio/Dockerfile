# syntax=docker/dockerfile:1.7
FROM busybox:1.37.0-musl@sha256:f6a95d611e0a8780fabdb2aec43e31275b2720dfefa3e41b16835bfc42454478 AS bootstrap-tools
RUN mkdir /seed && touch /seed/.orbitchat-volume

FROM cgr.dev/chainguard/minio@sha256:1d62b9f15204c202bb495aab15a1ab9e07b436cb14a9b31fc2934efe36166bfe AS storage
COPY --from=bootstrap-tools /bin/busybox /usr/local/bin/busybox
# Docker initializes new named volumes from this directory. Existing data keeps its ownership.
COPY --from=bootstrap-tools --chown=65532:65532 /seed/ /data/

FROM cgr.dev/chainguard/minio-client@sha256:22eb4134f7aeea47620be87eb369e39734a19aa4bd7914d58391e70c7b483dd0 AS bootstrap
COPY --from=bootstrap-tools /bin/busybox /usr/local/bin/busybox
ENV MC_CONFIG_DIR=/tmp/.mc
