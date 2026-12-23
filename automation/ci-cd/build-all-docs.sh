#!/bin/bash
# Build every LaTeX document into docs_output/, several at a time.
#
# Usage: ./automation/ci-cd/build-all-docs.sh
#
# Environment:
#   DOCS_JOBS  documents built at the same time (default 4)

set -uo pipefail
cd "$(dirname "$0")/../.." || exit 1

OUT_DIR=docs_output
MAX_JOBS=${DOCS_JOBS:-4}
((MAX_JOBS >= 1)) || MAX_JOBS=1

# <tex file> <source directory> <PDF name>
DOCS="
Sleeper_Agents_Framework_Guide.tex       packages/sleeper_agents/docs    sleeper-agents-framework-guide
AgentCore_Memory_Integration_Guide.tex   docs/integrations/ai-services   agentcore-memory-integration-guide
Virtual_Character_System_Guide.tex       docs/integrations/ai-services   virtual-character-system-guide
ai-agents-political-targeting.tex        docs/projections/latex          ai-agents-political-targeting-report
ai-agents-wmd-proliferation.tex          docs/projections/latex          ai-agents-wmd-proliferation-report
ai-agents-espionage-operations.tex       docs/projections/latex          ai-agents-espionage-operations-report
ai-agents-economic-actors.tex            docs/projections/latex          ai-agents-economic-actors-report
ai-agents-financial-integrity.tex        docs/projections/latex          ai-agents-financial-integrity-report
ai-agents-institutional-erosion.tex      docs/projections/latex          ai-agents-institutional-erosion-report
architectural-qualia.tex                 docs/philosophy/latex           architectural-qualia
ai-agent-containment-infrastructure-security-framework.tex docs/hardware/latex ai-agent-containment-infrastructure-security-framework
agent-swarm-honeypot-guide.tex           docs/hardware/latex             agent-swarm-honeypot-guide
recurrent-depth-signatures.tex           docs/hardware/latex             recurrent-depth-signatures
bioforge-crispr-automation.tex           docs/hardware/latex             bioforge-crispr-automation
secure-terminal-briefcase.tex            docs/hardware/latex             secure-terminal-briefcase
Agentic_Workflow_Handout.tex             docs/agents                     agentic-workflow-handout
"

# Installing TeX Live takes about 10 minutes, so the image is kept between runs.
# Its tag is the hash of the Dockerfile: a changed Dockerfile gives a new image.
hash=$(git hash-object docker/texlive.Dockerfile) || exit 1
export TEXLIVE_IMAGE="texlive-local:${hash:0:12}"
if ! docker image inspect "$TEXLIVE_IMAGE" >/dev/null 2>&1; then
    docker build -t "$TEXLIVE_IMAGE" -f docker/texlive.Dockerfile docker || exit 1
fi

build() {
    local log
    log=$(mktemp)
    if ./automation/ci-cd/build-latex-doc.sh "$1" "$2" "$OUT_DIR" "$3" >"$log" 2>&1; then
        echo "[DONE] $3"
        rm -f "$log"
    else
        echo "[FAIL] $3"
        tail -n 60 "$log"
        rm -f "$log"
        return 1
    fi
}

mkdir -p "$OUT_DIR"
failed=0
while read -r tex dir name; do
    [[ -z "$tex" ]] && continue
    while (($(jobs -rp | wc -l) >= MAX_JOBS)); do
        wait -n || failed=1
    done
    build "$tex" "$dir" "$name" </dev/null &
done <<<"$DOCS"
while [[ -n "$(jobs -p)" ]]; do
    wait -n || failed=1
done
exit "$failed"
