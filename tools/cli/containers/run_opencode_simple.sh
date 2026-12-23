#!/bin/bash
# run_opencode_simple.sh - OpenCode in a small standalone container
#
# Needs only Docker: no compose stack and no image from this repo. The current
# directory is mounted at /workspace, and is all of the host it can see.

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source-path=SCRIPTDIR source=../lib/common.sh
source "$SCRIPT_DIR/../lib/common.sh"

# npm package @opencode/cli (2.x); the old opencode-ai package only has 1.x.
# The image tag carries the version, so a bump here rebuilds the image.
OPENCODE_VERSION="2.2.1"
IMAGE_NAME="opencode-simple:${OPENCODE_VERSION}"

usage() {
    cat <<USAGE
Usage: $(basename "$0") [options]

Starts an interactive OpenCode session in the current directory, or answers one
prompt with -q.

Options:
  -q, --query <prompt>   Run a single prompt and exit
  -h, --help             Show this help

Environment (also read from .env):
  OPENROUTER_API_KEY     Asked for if missing and running on a terminal
  OPENCODE_MODEL         OpenRouter model id (default: $DEFAULT_OPENROUTER_MODEL)
USAGE
}

QUERY=""
while [ $# -gt 0 ]; do
    case "$1" in
        -q | --query)
            need_value "$1" $#
            [ -n "$2" ] || die "The prompt is empty"
            QUERY="$2" && shift 2
            ;;
        -h | --help) usage && exit 0 ;;
        *) die "Unknown option: $1 (see --help)" ;;
    esac
done

load_env_var OPENROUTER_API_KEY
if [ -z "${OPENROUTER_API_KEY:-}" ] && [ -t 0 ]; then
    read -r -s -p "OpenRouter API key (https://openrouter.ai/keys): " OPENROUTER_API_KEY
    echo >&2
fi
require_openrouter_key
set_opencode_env

if ! docker image inspect "$IMAGE_NAME" >/dev/null 2>&1; then
    info "Building $IMAGE_NAME (first run only)"
    docker build --build-arg OPENCODE_VERSION="$OPENCODE_VERSION" -t "$IMAGE_NAME" - >&2 <<'DOCKERFILE'
FROM node:26-slim
ARG OPENCODE_VERSION
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates git curl \
    && rm -rf /var/lib/apt/lists/*
RUN npm install -g "@opencode/cli@${OPENCODE_VERSION}" && opencode --version
WORKDIR /workspace
ENTRYPOINT ["opencode"]
DOCKERFILE
fi

# Run as the calling user, so files written to the mount are not owned by root.
RUN=(docker run --rm -i --user "$(id -u):$(id -g)" -e HOME=/tmp
    -e OPENROUTER_API_KEY -e OPENCODE_CONFIG_CONTENT -v "$PWD:/workspace")

if [ -n "$QUERY" ]; then
    printf '%s\n' "$QUERY" | "${RUN[@]}" "$IMAGE_NAME" run --standalone -m "openrouter/$OPENCODE_MODEL"
else
    "${RUN[@]}" -t "$IMAGE_NAME" --standalone
fi
