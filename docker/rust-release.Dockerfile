# syntax=docker/dockerfile:1.4
# Builds the Linux x64 release binaries, whatever the architecture of the host.
#
# The CI runner is ARM64, so everything here cross-compiles: Rust through the
# x86_64 target, C and C++ dependencies through Debian's cross compiler and
# amd64 (multiarch) libraries. Build scripts run on the host and need its own
# OpenSSL too. On an x86_64 host the same commands are native.
#
# The binaries need this base's glibc (2.39). An older base does not work: the
# prebuilt ONNX Runtime in two MCP servers fails to link on Debian 12.
#
# Used by automation/ci-cd/build-release-binaries.sh

FROM rust:1.99-slim

RUN dpkg --add-architecture amd64 \
    && apt-get update && apt-get install -y --no-install-recommends \
    pkg-config \
    g++-x86-64-linux-gnu \
    libssl-dev \
    libssl-dev:amd64 \
    && rm -rf /var/lib/apt/lists/*

RUN rustup target add x86_64-unknown-linux-gnu

# Writable by any UID (docker compose runs this as the calling user)
RUN mkdir -p /tmp/cargo && chmod 1777 /tmp/cargo

ENV CARGO_HOME=/tmp/cargo \
    CARGO_NET_RETRY=10 \
    CARGO_BUILD_TARGET=x86_64-unknown-linux-gnu \
    CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER=x86_64-linux-gnu-gcc \
    CC_x86_64_unknown_linux_gnu=x86_64-linux-gnu-gcc \
    CXX_x86_64_unknown_linux_gnu=x86_64-linux-gnu-g++ \
    AR_x86_64_unknown_linux_gnu=x86_64-linux-gnu-ar \
    PKG_CONFIG_ALLOW_CROSS=1 \
    PKG_CONFIG_LIBDIR_x86_64_unknown_linux_gnu=/usr/lib/x86_64-linux-gnu/pkgconfig:/usr/share/pkgconfig

WORKDIR /app
CMD ["bash"]
