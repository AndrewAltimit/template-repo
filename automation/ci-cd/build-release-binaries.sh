#!/bin/bash
# Build the Rust binaries attached to releases, for Linux x64.
#
# Runs inside the rust-release container, which cross-compiles when the host is
# not x86_64:
#   docker compose --profile ci run --rm rust-release \
#     automation/ci-cd/build-release-binaries.sh [name...]
#
# Without names, builds all of them. Results go to rust-binaries/<name>-linux-x64.
#
# Environment:
#   RELEASE_JOBS         crates built at the same time (default 4)
#   RELEASE_TARGET_ROOT  keep build files here, not in each crate's target/

set -uo pipefail
cd "$(dirname "$0")/../.." || exit 1

TARGET=x86_64-unknown-linux-gnu
OUT_DIR=rust-binaries
MAX_JOBS=${RELEASE_JOBS:-4}
((MAX_JOBS >= 1)) || MAX_JOBS=1

# <crate directory> <cargo binary> <release name>
# mcp-codex and mcp-gemini are legacy (not allowed in this lab): not released
BINARIES="
tools/rust/pr-monitor              pr-monitor             pr-monitor
tools/rust/gh-validator            gh                     gh
tools/rust/board-manager           board-manager          board-manager
tools/rust/github-agents-cli       github-agents          github-agents
tools/rust/git-guard               git                    git-guard
tools/rust/markdown-link-checker   md-link-checker        markdown-link-checker
tools/rust/code-review-processor   code-review-processor  code-review-processor
tools/rust/automation-cli          automation-cli         automation-cli
packages/economic_agents           economic-agents        economic-agents
packages/sleeper_agents            sleeper-cli            sleeper-cli
tools/mcp/mcp_reaction_search      mcp-reaction-search    mcp-reaction-search
tools/mcp/mcp_crush                mcp-crush              mcp-crush
tools/mcp/mcp_opencode             mcp-opencode           mcp-opencode
tools/mcp/mcp_meme_generator       mcp-meme-generator     mcp-meme-generator
tools/mcp/mcp_content_creation     mcp-content-creation   mcp-content-creation
tools/mcp/mcp_code_quality         mcp-code-quality       mcp-code-quality
tools/mcp/mcp_github_board         mcp-github-board       mcp-github-board
tools/mcp/mcp_elevenlabs_speech    mcp-elevenlabs-speech  mcp-elevenlabs-speech
tools/mcp/mcp_agentcore_memory     mcp-agentcore-memory   mcp-agentcore-memory
tools/mcp/mcp_desktop_control      mcp-desktop-control    mcp-desktop-control
tools/mcp/mcp_blender              mcp-blender            mcp-blender
tools/mcp/mcp_comfyui              mcp-comfyui            mcp-comfyui
tools/mcp/mcp_video_editor         mcp-video-editor       mcp-video-editor
tools/mcp/mcp_ai_toolkit           mcp-ai-toolkit         mcp-ai-toolkit
tools/mcp/mcp_virtual_character    mcp-virtual-character  mcp-virtual-character
tools/mcp/mcp_gaea2                mcp-gaea2              mcp-gaea2
tools/mcp/mcp_memory_explorer      mcp-memory-explorer    mcp-memory-explorer
"

# build <dir> <binary> <name>: compile, check the architecture, copy
build() {
    local dir=$1 binary=$2 name=$3 target_dir machine log
    target_dir="${RELEASE_TARGET_ROOT:-$PWD/$dir/target}"
    [[ -n "${RELEASE_TARGET_ROOT:-}" ]] && target_dir+="/$name"
    log=$(mktemp)
    if ! (cd "$dir" && CARGO_TARGET_DIR="$target_dir" cargo build --release --locked --target "$TARGET" --bin "$binary") >"$log" 2>&1; then
        echo "[FAIL] $name"
        tail -n 40 "$log"
        return 1
    fi
    machine=$(readelf -h "$target_dir/$TARGET/release/$binary" | sed -n 's/^ *Machine: *//p')
    if [[ "$machine" != *X86-64 ]]; then
        echo "[FAIL] $name: expected an x86-64 binary, got '$machine'"
        return 1
    fi
    cp "$target_dir/$TARGET/release/$binary" "$OUT_DIR/$name-linux-x64" || return 1
    echo "[DONE] $name"
}

mkdir -p "$OUT_DIR"
wanted=" $* "
# A name given twice is built once
requested=$(printf '%s\n' "$@" | sort -u | wc -l)
started=0
failed=0
while read -r dir binary name; do
    [[ -z "$dir" ]] && continue
    [[ $# -gt 0 && "$wanted" != *" $name "* ]] && continue
    while (($(jobs -rp | wc -l) >= MAX_JOBS)); do
        wait -n || failed=1
    done
    build "$dir" "$binary" "$name" </dev/null &
    started=$((started + 1))
done <<<"$BINARIES"
while [[ -n "$(jobs -p)" ]]; do
    wait -n || failed=1
done

if ((failed || started == 0 || ($# > 0 && started != requested))); then
    echo "Release build failed ($started started)" >&2
    exit 1
fi
echo "$started x86-64 binaries in $OUT_DIR/"
