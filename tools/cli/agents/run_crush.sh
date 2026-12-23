#!/bin/bash
# run_crush.sh - Run Crush through OpenRouter, on the host or in a container

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source-path=SCRIPTDIR source=../lib/common.sh
source "$SCRIPT_DIR/../lib/common.sh"

usage() {
    cat <<USAGE
Usage: $(basename "$0") [options]

Starts an interactive Crush session, or runs one prompt.

Options:
  -q, --query <prompt>   Run a single prompt and exit
  -s, --style <style>    With -q: concise, detailed or explained (default: concise)
  -e, --explain <file>   Explain the code in a file
  -c, --convert <file>   Convert the code in a file (needs --to)
  -t, --to <language>    Target language for --convert
      --unattended       Interactive: approve every tool call (crush --yolo)
      --container        Run in the openrouter-agents container
  -h, --help             Show this help

Environment (also read from .env):
  OPENROUTER_API_KEY     Required
  CRUSH_MODEL            OpenRouter model id (default: $DEFAULT_OPENROUTER_MODEL)

Examples:
  $(basename "$0") -q 'Create a REST API' -s detailed
  $(basename "$0") -e complex_algorithm.py
  $(basename "$0") -c script.py -t javascript
USAGE
}

MODE="interactive"
QUERY=""
STYLE=""
TARGET=""
CODE_FILE=""
UNATTENDED=false
CONTAINER=false

while [ $# -gt 0 ]; do
    case "$1" in
        -q | --query) need_value "$1" $# && MODE="single" && QUERY="$2" && shift 2 ;;
        -s | --style) need_value "$1" $# && STYLE="$2" && shift 2 ;;
        -e | --explain) need_value "$1" $# && MODE="explain" && CODE_FILE="$2" && shift 2 ;;
        -c | --convert) need_value "$1" $# && MODE="convert" && CODE_FILE="$2" && shift 2 ;;
        -t | --to) need_value "$1" $# && TARGET="$2" && shift 2 ;;
        --unattended) UNATTENDED=true && shift ;;
        --container) CONTAINER=true && shift ;;
        -h | --help) usage && exit 0 ;;
        *) die "Unknown option: $1 (see --help)" ;;
    esac
done

case "$MODE" in
    single)
        [ -n "$QUERY" ] || die "The prompt is empty"
        case "${STYLE:-concise}" in
            concise) PROMPT="$QUERY" ;;
            detailed) PROMPT="Generate complete, production-ready code with error handling: $QUERY" ;;
            explained) PROMPT="Generate code with detailed inline comments explaining each part: $QUERY" ;;
            *) die "Unknown style: $STYLE (use concise, detailed or explained)" ;;
        esac
        ;;
    explain) PROMPT="Explain this code in detail:" ;;
    convert)
        [ -n "$TARGET" ] || die "--convert needs a target language (-t)"
        PROMPT="Convert this code to $TARGET, preserving all functionality:"
        ;;
esac
[ -z "$STYLE" ] || [ "$MODE" = single ] || die "--style needs a prompt (-q)"
[ -z "$TARGET" ] || [ "$MODE" = convert ] || die "--to needs a file to convert (-c)"
[ -z "$CODE_FILE" ] || [ -f "$CODE_FILE" ] || die "File not found: $CODE_FILE"
if [ "$UNATTENDED" = true ] && [ "$MODE" != interactive ]; then
    die "--unattended applies to interactive sessions only"
fi

require_openrouter_key
load_env_var CRUSH_MODEL
MODEL="$(openrouter_model "${CRUSH_MODEL:-$DEFAULT_OPENROUTER_MODEL}")"
info "Model: $MODEL"

if [ "$CONTAINER" = true ]; then
    build_agents_image
    # `-e NAME` without a value forwards it from this environment, which keeps
    # the key off the command line and out of `ps`.
    RUN=(compose_run -e OPENROUTER_API_KEY)
else
    command -v crush >/dev/null || die "crush not found. See https://github.com/charmbracelet/crush#installation"
    RUN=()
fi

if [ "$MODE" = interactive ]; then
    # Only `crush run` has --model. The TUI takes its model from the user's own
    # Crush config, or from the model picker.
    warn "Interactive Crush uses the model from your Crush config; pick openrouter/$MODEL in the TUI if needed"
    CMD=(crush)
    if [ "$UNATTENDED" = true ]; then
        warn "Unattended mode: Crush runs commands without asking"
        CMD+=(--yolo)
    fi
    [ "$CONTAINER" = false ] || RUN+=(openrouter-agents)
    "${RUN[@]}" "${CMD[@]}"
    exit
fi

[ "$CONTAINER" = false ] || RUN+=(-T openrouter-agents)

# The prompt goes through stdin: file contents never reach a shell command line,
# and the file does not have to be visible inside the container.
{
    printf '%s\n' "$PROMPT"
    if [ -n "$CODE_FILE" ]; then
        printf '\n'
        cat "$CODE_FILE"
    fi
} | "${RUN[@]}" crush run --quiet -m "openrouter/$MODEL" --small-model "openrouter/$MODEL"
