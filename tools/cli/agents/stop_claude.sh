#!/bin/bash
# stop_claude.sh - Stop your running Claude Code processes, after confirmation

set -euo pipefail

case "${1:-}" in
    "") ;;
    -h | --help)
        echo "Usage: $(basename "$0")"
        echo "Lists your running Claude Code processes and stops them after confirmation."
        exit 0
        ;;
    *)
        echo "Error: unknown argument: $1 (see --help)" >&2
        exit 1
        ;;
esac

# Match the process name exactly and only your own processes. Matching the full
# command line (pgrep -f claude) also hits editors, `tail claude.log` and this
# script itself.
find_claude() { pgrep -u "$(id -u)" -x claude || true; }

mapfile -t PIDS < <(find_claude)
if [ ${#PIDS[@]} -eq 0 ]; then
    echo "No Claude Code processes found."
    exit 0
fi

echo "Claude Code processes:"
ps -fp "$(
    IFS=,
    echo "${PIDS[*]}"
)"

read -p "Stop these processes? (y/N): " -n 1 -r || true
echo
if [[ ! ${REPLY:-} =~ ^[Yy]$ ]]; then
    echo "Cancelled."
    exit 0
fi

# Only the processes shown above: one started since then was not confirmed.
kill "${PIDS[@]}" 2>/dev/null || true
for _ in 1 2 3 4 5; do
    LEFT=()
    for pid in "${PIDS[@]}"; do
        ! kill -0 "$pid" 2>/dev/null || LEFT+=("$pid")
    done
    if [ ${#LEFT[@]} -eq 0 ]; then
        echo "Stopped."
        exit 0
    fi
    sleep 1
done
echo "Still running: ${LEFT[*]}. To force: kill -9 ${LEFT[*]}" >&2
exit 1
