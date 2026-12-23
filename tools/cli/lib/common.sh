#!/bin/bash
# Shared helpers for the agent launchers in tools/cli. Source it, do not run it.
#
# Status messages go to stderr so that `run_*.sh -q "..." > out.md` captures
# only the agent's reply.

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
export REPO_ROOT

# Same default as .agents.yaml and the MCP servers.
DEFAULT_OPENROUTER_MODEL="particle-ai/particle-1"

info() { echo "[INFO] $*" >&2; }
warn() { echo "[WARN] $*" >&2; }
die() {
    echo "[ERROR] $*" >&2
    exit 1
}

# need_value <flag> <argument count left>: fail clearly on a trailing flag.
need_value() {
    [ "$2" -ge 2 ] || die "$1 needs a value (see --help)"
}

# load_env_var <NAME>: export one variable from .env (current directory first,
# then the repo root) unless it is already set. The file is parsed, not sourced:
# sourcing would hand every secret in it (GitHub tokens and so on) to the agent.
load_env_var() {
    local name="$1" file line value
    [ -z "${!name:-}" ] || return 0
    for file in "$PWD/.env" "$REPO_ROOT/.env"; do
        [ -f "$file" ] || continue
        line="$(grep -E "^[[:space:]]*(export[[:space:]]+)?${name}=" "$file" | tail -n 1)" || continue
        value="${line#*=}"
        value="${value%$'\r'}"
        case "$value" in
            \"*) value="${value#\"}" && value="${value%%\"*}" ;;
            \'*) value="${value#\'}" && value="${value%%\'*}" ;;
            *) value="$(sed -E 's/[[:space:]]+#.*$//; s/[[:space:]]+$//' <<<"$value")" ;;
        esac
        [ -n "$value" ] || continue
        export "$name=$value"
        info "Loaded $name from $file"
        return 0
    done
}

require_openrouter_key() {
    load_env_var OPENROUTER_API_KEY
    [ -n "${OPENROUTER_API_KEY:-}" ] || die "OPENROUTER_API_KEY is not set. Export it or add it to .env (keys: https://openrouter.ai/keys)"
    export OPENROUTER_API_KEY
}

# openrouter_model <id>: the id without an `openrouter/` prefix, which the
# launchers add themselves. Both forms are accepted, as in the board agents.
openrouter_model() {
    echo "${1#openrouter/}"
}

# set_opencode_env: resolve OPENCODE_MODEL and pin it in OpenCode's inline config.
# "model" is what makes the choice apply to interactive sessions. "small_model"
# stops OpenCode from titling sessions with a second, separately billed model.
set_opencode_env() {
    load_env_var OPENCODE_MODEL
    OPENCODE_MODEL="$(openrouter_model "${OPENCODE_MODEL:-$DEFAULT_OPENROUTER_MODEL}")"
    export OPENCODE_MODEL
    if [ -z "${OPENCODE_CONFIG_CONTENT:-}" ]; then
        export OPENCODE_CONFIG_CONTENT="{\"model\":\"openrouter/${OPENCODE_MODEL}\",\"small_model\":\"openrouter/${OPENCODE_MODEL}\"}"
    fi
    info "Model: $OPENCODE_MODEL"
}

# build_agents_image: build the openrouter-agents image if it is missing.
build_agents_image() {
    docker image inspect template-repo-openrouter-agents:latest >/dev/null 2>&1 && return 0
    info "Building the openrouter-agents image (several minutes on first run)"
    # The agents image copies the CLIs out of these two, so they come first.
    docker compose -f "$REPO_ROOT/docker-compose.yml" build mcp-opencode mcp-crush >&2
    # Plain docker build: compose would try to pull the two local base images.
    docker build -f "$REPO_ROOT/docker/openrouter-agents.Dockerfile" \
        --build-arg OPENCODE_IMAGE=template-repo-mcp-opencode:latest \
        --build-arg CRUSH_IMAGE=template-repo-mcp-crush:latest \
        -t template-repo-openrouter-agents:latest "$REPO_ROOT" >&2
}

# compose_run <docker compose run args...>: run a one-off container from the
# repo's compose file, whatever the current directory is.
compose_run() {
    docker compose -f "$REPO_ROOT/docker-compose.yml" run --rm "$@"
}
