#!/bin/bash
# run_claude.sh - Start Claude Code, loading Node.js through nvm if needed

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source-path=SCRIPTDIR source=../lib/common.sh
source "$SCRIPT_DIR/../lib/common.sh"

# Keep in step with docs/agents/claude-code-setup.md and the workflows.
NODE_VERSION="26.13.0"

case "${1:-}" in
    -h | --help)
        cat <<USAGE
Usage: $(basename "$0") [--unattended | claude arguments...]

With no arguments on a terminal, asks whether to skip permission prompts, then
starts Claude Code. Any other arguments are passed to claude unchanged.

  --unattended   Start with --dangerously-skip-permissions, without asking
USAGE
        exit 0
        ;;
esac

# An npm install of claude belongs to one nvm Node version and is not on PATH
# until that version is active. A native install needs neither.
if ! command -v claude >/dev/null; then
    for nvm_sh in "${NVM_DIR:-$HOME/.nvm}/nvm.sh" /usr/local/share/nvm/nvm.sh; do
        [ -s "$nvm_sh" ] || continue
        set +eu # nvm is not written for strict mode
        # shellcheck source=/dev/null
        source "$nvm_sh"
        nvm use "$NODE_VERSION" >&2
        set -eu
        break
    done
fi
command -v claude >/dev/null || die "claude not found. See docs/agents/claude-code-setup.md"

if [ "${1:-}" = "--unattended" ]; then
    shift
    set -- --dangerously-skip-permissions "$@"
elif [ $# -eq 0 ] && [ -t 0 ]; then
    read -p "Skip permission prompts? Claude will run commands without asking. (y/N): " -n 1 -r
    echo
    [[ ! $REPLY =~ ^[Yy]$ ]] || set -- --dangerously-skip-permissions
fi

exec claude "$@"
