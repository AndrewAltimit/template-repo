# syntax=docker/dockerfile:1.4
# Rust CI/CD Image for Rust workspace projects
# Performance optimizations:
# - BuildKit cache mounts for apt and cargo
# - Rust 1.90+ (required for edition 2024 and let chains)
# - Incremental compilation cache

FROM rust:1.99-slim

# Install system dependencies with BuildKit cache
# X11 deps needed by mcp-desktop-control (x11rb crate)
# ffmpeg and a font: mcp-video-editor skips its render tests without them
RUN --mount=type=cache,target=/var/cache/apt,sharing=locked \
    --mount=type=cache,target=/var/lib/apt,sharing=locked \
    apt-get update && apt-get install -y --no-install-recommends \
    pkg-config \
    libssl-dev \
    libx11-dev \
    libxext-dev \
    libxrandr-dev \
    libxi-dev \
    libxcursor-dev \
    libxinerama-dev \
    clang \
    ffmpeg \
    fonts-dejavu-core \
    git \
    && rm -rf /var/lib/apt/lists/*

# Install rustfmt, clippy, and llvm-tools for coverage
RUN rustup component add rustfmt clippy llvm-tools-preview

# Install nightly toolchain for -Z threads parallel frontend compilation
RUN rustup toolchain install nightly --profile minimal \
    && rustup +nightly component add rustfmt clippy

# Install cargo tools for CI (pinned; a failed install fails the build so
# cargo-deny advisory checks can never silently go missing)
ARG CARGO_DENY_VERSION=0.20.2
ARG CARGO_LLVM_COV_VERSION=0.9.1
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    cargo install cargo-deny --version "${CARGO_DENY_VERSION}" --locked \
    && cargo install cargo-llvm-cov --version "${CARGO_LLVM_COV_VERSION}" --locked \
    && cargo deny --version && cargo llvm-cov --version

# Create working directory
WORKDIR /workspace

# Create a non-root user that will be overridden by docker-compose
# CARGO_HOME is set to /tmp/cargo at runtime for universal write access
RUN useradd -m -u 1000 ciuser \
    && mkdir -p /tmp/cargo && chmod 1777 /tmp/cargo

# Default CARGO_HOME for write access (matches docker-compose runtime override)
ENV CARGO_HOME=/tmp/cargo
ENV RUSTUP_HOME=/usr/local/rustup

# Configure cargo for CI (faster linking, better output)
ENV CARGO_INCREMENTAL=1 \
    CARGO_NET_RETRY=10 \
    RUST_BACKTRACE=short

# Default command
CMD ["bash"]
