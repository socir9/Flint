FROM rust:slim-trixie
RUN --mount=type=secret,id=proxy_ca,required=true SSL_CERT_FILE=/run/secrets/proxy_ca apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends pkg-config clang cmake libfontconfig1-dev libfreetype6-dev libudev-dev libpulse-dev libxkbcommon-x11-dev libglib2.0-dev libssl-dev libasound2-dev libdbus-1-dev libx11-dev libxext-dev libxfixes-dev libxrandr-dev libxcb1-dev libxkbcommon-dev libwayland-dev ffmpeg fonts-noto-core python3 nodejs && rm -rf /var/lib/apt/lists/*
RUN --mount=type=secret,id=proxy_ca,required=true SSL_CERT_FILE=/run/secrets/proxy_ca rustup component add rustfmt
RUN --mount=type=secret,id=proxy_ca,required=true echo "deb http://deb.debian.org/debian trixie-backports main" > /etc/apt/sources.list.d/backports.list && SSL_CERT_FILE=/run/secrets/proxy_ca apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends clang-21 && rm -rf /var/lib/apt/lists/*
ENV CC=clang-21 CXX=clang++-21
ENV DISABLE_TELEMETRY=1 CARGO_BUILD_JOBS=4 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
WORKDIR /repo
