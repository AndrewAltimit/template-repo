#!/bin/bash
# Decide which CI jobs a change needs. Used by pr-validation.yml and main-ci.yml.
#
# Usage: detect-changes.sh [base]
#
#   base  git ref or commit to compare HEAD with. Without one, or if git cannot
#         compare them, everything counts as changed.
#
# Prints name=true|false lines, and appends them to $GITHUB_OUTPUT when set.
#
# Rust crates are selected more finely by the Rust stages themselves: see
# CI_CHANGED_SINCE in tools/rust/automation-cli/README.md.

set -euo pipefail

BASE="${1:-}"
FILES=""
ALL=true
# No rename detection: a moved file counts at its old and its new path.
if [ -z "$BASE" ]; then
    echo "No base given: everything counts as changed" >&2
elif FILES=$(git diff --name-only --no-renames "$BASE...HEAD"); then
    ALL=false
    echo "Changed since $BASE: $(grep -c . <<<"$FILES" || true) files" >&2
else
    echo "Cannot compare with $BASE: everything counts as changed" >&2
fi

emit() {
    echo "$1=$2"
    if [ -n "${GITHUB_OUTPUT:-}" ]; then
        echo "$1=$2" >>"$GITHUB_OUTPUT"
    fi
}

# matches <regex> [<regex of files to ignore>]
matches() {
    # Not grep -q: with pipefail, its early exit could fail the pipeline
    [ "$ALL" = true ] || grep -E -- "$1" <<<"$FILES" | grep -vE -- "${2:-^$}" >/dev/null
}

# flag <name> <regex> [<regex of files to ignore>]
flag() {
    if matches "$2" "${3:-}"; then emit "$1" true; else emit "$1" false; fi
}

DOCS='\.(md|tex)$'

# A different Rust version can break any crate. Other changes to the image only set
# docker_rust_ci_changed, which builds it and tests the crates that need its packages.
RUST_VERSION=false
if [ "$ALL" = false ] && ! git diff --quiet "$BASE...HEAD" -G '^FROM ' -- docker/rust-ci.Dockerfile; then
    RUST_VERSION=true
fi

# rust_flag <name> <regex>: like flag, ignoring docs, and true for a new Rust version
rust_flag() {
    if [ "$RUST_VERSION" = true ]; then emit "$1" true; else flag "$1" "$2" "$DOCS"; fi
}

# File types
flag python_changed '\.py$|^pyproject\.toml$|^\.flake8$|^config/python/'
flag yaml_changed '\.(ya?ml|json)$'
flag docs_changed '\.(md|rst|txt)$'
flag docker_changed 'Dockerfile|docker-compose.*\.ya?ml$|\.dockerignore$'
flag tex_changed '\.tex$|^automation/ci-cd/build-(latex-doc|all-docs)\.sh$|^docker/texlive\.Dockerfile$|^\.github/workflows/build-docs\.yml$'

# CI itself
flag workflow_files_changed '^\.github/workflows/'
flag ci_changed '^automation/ci-cd/|^\.github/(workflows|actions)/|^docker/'
flag site_changed '^site/'

# The `test` stage: tests/ and automation/corporate-proxy/
flag python_tests_changed '^tests/|^tools/cli/|^automation/corporate-proxy/|^packages/sleeper_agents/src/|^pyproject\.toml$|^config/python/|^docker/python-ci\.Dockerfile$' '\.md$'

# Rust
rust_flag rust_tools_changed '^tools/(rust|mcp)/'
rust_flag economic_agents_changed '^packages/economic_agents/'
rust_flag tamper_briefcase_changed '^packages/tamper_briefcase/'
rust_flag bioforge_changed '^packages/bioforge/|^tools/mcp/(mcp_bioforge|mcp_core_rust)/'
SLEEPER_RUST='^packages/sleeper_agents/(crates/|Cargo\.|deny\.toml)'
rust_flag sleeper_rust_changed "$SLEEPER_RUST"
rust_flag rust_changed "^tools/(rust|mcp)/|^packages/(economic_agents|tamper_briefcase|bioforge)/|$SLEEPER_RUST"

# Sleeper agents: the Python tests take over 40 minutes, so only for what they use
flag sleeper_changed '^packages/sleeper_agents/|^docker/sleeper-evaluation|^\.github/workflows/sleeper-agents-tests\.yml$' "$DOCS|^packages/sleeper_agents/docs/|$SLEEPER_RUST"
flag dashboard_changed '^packages/sleeper_agents/dashboard/|^\.github/workflows/dashboard-tests\.yml$' '\.md$'

flag github_board_changed '^tools/rust/(board-manager|trust-common)/|^tools/mcp/mcp_github_board/|^docker/mcp-github-board\.Dockerfile$' '\.md$'

# Docker images: the Dockerfile and what it builds from. The servers are also started
# from docker-compose.yml, so a change there tests them too. A change to the smoke test
# itself runs it against one server.
COMPOSE='^docker-compose\.yml$'
MCP_CORE='^tools/mcp/mcp_core_rust/'
flag docker_code_quality_changed "^automation/testing/test_all_servers\.py$|^docker/mcp-code-quality\.Dockerfile$|$COMPOSE|$MCP_CORE|^tools/mcp/mcp_code_quality/|^tools/rust/markdown-link-checker/" '\.md$'
flag docker_content_changed "^docker/mcp-content\.Dockerfile$|$COMPOSE|$MCP_CORE|^tools/mcp/mcp_content_creation/" '\.md$'
flag docker_gaea2_changed "^docker/mcp-gaea2\.Dockerfile$|$COMPOSE|$MCP_CORE|^tools/mcp/mcp_gaea2/|^docker/entrypoints/gaea2-entrypoint\.sh$" '\.md$'
flag docker_python_ci_changed '^docker/python-ci\.Dockerfile$|^config/python/requirements\.txt$|^pyproject\.toml$|^\.flake8$|^packages/sleeper_agents/(src/|pyproject\.toml$)|^tools/rust/(gh-validator|wrapper-common)/' '\.md$'
flag docker_rust_ci_changed '^docker/rust-ci\.Dockerfile$'

if [ "$ALL" = true ]; then emit files_changed all; else emit files_changed "$(grep -c . <<<"$FILES" || true)"; fi
