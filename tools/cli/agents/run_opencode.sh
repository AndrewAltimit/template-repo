#!/bin/bash
# run_opencode.sh - Run OpenCode through OpenRouter, on the host or in a container

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source-path=SCRIPTDIR source=../lib/common.sh
source "$SCRIPT_DIR/../lib/common.sh"

usage() {
    cat <<USAGE
Usage: $(basename "$0") [options]

Starts an interactive OpenCode session, or answers one prompt with -q.

Options:
  -q, --query <prompt>   Run a single prompt and exit
  -c, --context <file>   Send this file along with the prompt (needs -q)
  -p, --plan             Use OpenCode's read-only planning agent (needs -q)
      --container        Run in the openrouter-agents container
  -h, --help             Show this help

Environment (also read from .env):
  OPENROUTER_API_KEY     Required
  OPENCODE_MODEL         OpenRouter model id (default: $DEFAULT_OPENROUTER_MODEL)

Examples:
  $(basename "$0") -q 'Write a Python function to calculate fibonacci'
  $(basename "$0") -q 'Refactor this code' -c existing_code.py
USAGE
}

QUERY=""
CONTEXT=""
PLAN=false
CONTAINER=false

while [ $# -gt 0 ]; do
    case "$1" in
        -q | --query)
            need_value "$1" $#
            [ -n "$2" ] || die "The prompt is empty"
            QUERY="$2" && shift 2
            ;;
        -c | --context) need_value "$1" $# && CONTEXT="$2" && shift 2 ;;
        -p | --plan) PLAN=true && shift ;;
        --container) CONTAINER=true && shift ;;
        -h | --help) usage && exit 0 ;;
        *) die "Unknown option: $1 (see --help)" ;;
    esac
done

if [ -z "$QUERY" ] && { [ -n "$CONTEXT" ] || [ "$PLAN" = true ]; }; then
    die "--context and --plan need a prompt (-q)"
fi
[ -z "$CONTEXT" ] || [ -f "$CONTEXT" ] || die "File not found: $CONTEXT"

require_openrouter_key
set_opencode_env

if [ "$CONTAINER" = true ]; then
    build_agents_image
    # `-e NAME` without a value forwards it from this environment, which keeps
    # the key off the command line and out of `ps`.
    RUN=(compose_run -e OPENROUTER_API_KEY -e OPENCODE_MODEL -e OPENCODE_CONFIG_CONTENT)
else
    command -v opencode >/dev/null || die "opencode not found. Install it with: npm install -g @opencode/cli"
    RUN=()
fi

# --standalone: a private server per run instead of the shared background
# service, so the environment set above applies.
if [ -z "$QUERY" ]; then
    [ "$CONTAINER" = false ] || RUN+=(openrouter-agents)
    "${RUN[@]}" opencode --standalone
    exit
fi

[ "$CONTAINER" = false ] || RUN+=(-T openrouter-agents)
CMD=(opencode run --standalone -m "openrouter/$OPENCODE_MODEL")
[ "$PLAN" = false ] || CMD+=(--agent plan)

# The prompt goes through stdin: no quoting problems, no argument length limit,
# and the context file does not have to be visible inside the container.
{
    printf '%s\n' "$QUERY"
    if [ -n "$CONTEXT" ]; then
        printf '\nContents of %s:\n\n' "$(basename "$CONTEXT")"
        cat "$CONTEXT"
    fi
} | "${RUN[@]}" "${CMD[@]}"
