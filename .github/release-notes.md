## Release @TAG@

### Python Packages

This release includes wheels for the following Python packages:

| Package | Description |
|---------|-------------|
| `sleeper-agents` | Framework for creating and studying sleeper agents |

### Documentation

PDF documentation included in this release:

- **Sleeper Agents Framework Guide** - Comprehensive guide to the sleeper agents detection framework
- **AgentCore Memory Integration Guide** - Self-hosted agent memory on ChromaDB: setup, tools, and security
- **Virtual Character System Guide** - Driving a VRChat avatar and speech from an AI agent
- **AI Agents Political Targeting Report** - Risk assessment for AI agents in political targeting
- **AI Agents WMD Proliferation Report** - Risk assessment for AI agents in WMD proliferation
- **AI Agents Economic Actors Report** - Risk assessment for AI agents as autonomous economic actors
- **AI Agents Espionage Operations Report** - Risk assessment for AI agents in espionage operations
- **AI Agents Financial Integrity Report** - Risk assessment for AI agents in financial system integrity
- **AI Agents Institutional Erosion Report** - Risk assessment for AI agents eroding intelligence community monopolies
- **Secure Terminal Briefcase** - Tamper-responsive briefcase system with PQC recovery
- **AI Agent Containment & Infrastructure Security** - Isolation, trust-tiered execution, and physical security framework
- **Agent Swarm Honeypot Guide** - Deception program design for detecting, attributing, and reporting autonomous agent swarms
- **Recurrent Depth Signatures** - Detecting looped (recurrent-depth) language models from configs, weights, or API access, and why architecture matters for AI safety
- **BioForge CRISPR Automation** - Agent-driven biological automation platform documentation
- **Agentic Workflow Handout** - Overview of the agentic workflow used in this repository
- **Architectural Qualia Paper** - Philosophical exploration of LLM phenomenology

### Rust Binaries

Pre-built binaries for Rust tools, for 64-bit x86 Linux with glibc 2.39 or newer (Ubuntu 24.04, Debian 13). On other systems, build from source:

| Binary | Platform | Description |
|--------|----------|-------------|
| `mcp-reaction-search-linux-x64` | Linux x64 | MCP server for semantic reaction image search |
| `mcp-crush-linux-x64` | Linux x64 | MCP server for AI code generation via OpenRouter |
| `mcp-opencode-linux-x64` | Linux x64 | MCP server for AI code assistance via OpenRouter |
| `mcp-meme-generator-linux-x64` | Linux x64 | MCP server for meme generation with text overlays |
| `mcp-content-creation-linux-x64` | Linux x64 | MCP server for LaTeX, TikZ, PDF previews, and Manim |
| `mcp-github-board-linux-x64` | Linux x64 | MCP server for GitHub Projects v2 board operations |
| `mcp-elevenlabs-speech-linux-x64` | Linux x64 | MCP server for ElevenLabs text-to-speech synthesis |
| `mcp-agentcore-memory-linux-x64` | Linux x64 | MCP server for AI agent memory using ChromaDB |
| `mcp-desktop-control-linux-x64` | Linux x64 | MCP server for cross-platform desktop automation |
| `mcp-blender-linux-x64` | Linux x64 | MCP server for headless Blender 3D content creation |
| `mcp-comfyui-linux-x64` | Linux x64 | MCP server for ComfyUI image generation |
| `mcp-video-editor-linux-x64` | Linux x64 | MCP server for intelligent automated video editing |
| `mcp-ai-toolkit-linux-x64` | Linux x64 | MCP server for AI Toolkit LoRA training |
| `mcp-virtual-character-linux-x64` | Linux x64 | MCP server for virtual character control via VRChat OSC |
| `mcp-gaea2-linux-x64` | Linux x64 | MCP server for Gaea2 terrain generation |
| `mcp-memory-explorer-linux-x64` | Linux x64 | MCP server for game memory exploration and reverse engineering |
| `sleeper-cli-linux-x64` | Linux x64 | Rust CLI for orchestrating sleeper agent detection |
| `economic-agents-linux-x64` | Linux x64 | Autonomous economic agent simulation CLI |
| `pr-monitor-linux-x64` | Linux x64 | PR monitoring tool for admin/AI review feedback |
| `git-guard-linux-x64` | Linux x64 | Git wrapper that blocks force pushes and skipped hooks (install as `git`) |
| `automation-cli-linux-x64` | Linux x64 | CI/CD orchestration, PR reviews, and service launching |
| `board-manager-linux-x64` | Linux x64 | GitHub Projects v2 board manager for AI agents |
| `github-agents-linux-x64` | Linux x64 | Issue and PR monitors, AI PR reviews, backlog refinement |
| `markdown-link-checker-linux-x64` | Linux x64 | Concurrent markdown link validator |
| `mcp-code-quality-linux-x64` | Linux x64 | MCP server for formatting, linting, tests, and security scans |
| `gh-linux-x64` | Linux x64 | GitHub CLI validator and security checker |
| `code-review-processor-linux-x64` | Linux x64 | AgentCore code review JSON processor |

### Installation

```bash
# Install packages from wheels
pip install sleeper_agents-*.whl

# Make Rust binaries executable (Linux)
chmod +x *-linux-x64
```

### Commit Information

- **Commit**: @SHA@
