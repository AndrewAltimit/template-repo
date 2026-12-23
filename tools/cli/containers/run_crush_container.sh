#!/bin/bash
# run_crush_container.sh - run_crush.sh in the openrouter-agents container

exec "$(dirname "${BASH_SOURCE[0]}")/../agents/run_crush.sh" --container "$@"
