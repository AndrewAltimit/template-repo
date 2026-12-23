#!/bin/bash
# run_opencode_container.sh - run_opencode.sh in the openrouter-agents container

exec "$(dirname "${BASH_SOURCE[0]}")/../agents/run_opencode.sh" --container "$@"
