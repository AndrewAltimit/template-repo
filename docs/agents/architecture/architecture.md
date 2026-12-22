# GitHub AI Agents Architecture

## Overview

The GitHub AI Agents system is implemented in Rust for performance and reliability. The CLI tool is located at `tools/rust/github-agents-cli/` and supports multiple AI agents for GitHub automation.

## Core Components

### 1. Agents Module

The agents module contains implementations of various AI agents:

- **Agent Implementations** (`src/agents/`):
  - `CliAgent`: CLI-backed agents (Claude, OpenCode, Crush)
  - `OpenRouterApiAgent`: OpenRouter API agent
  - Gemini and Codex are rejected by policy (`disabled_reason` in `src/agents/mod.rs`); see [Legacy agents](../agent-matrix.md#legacy-agents-gemini-and-codex-not-allowed)

Each agent implements:
- `is_available()`: Check if agent is available
- `generate_code()`: Generate code/responses
- `get_trigger_keyword()`: Get keyword for triggering
- `get_capabilities()`: List agent capabilities
- `get_priority()`: Agent selection priority

### 2. Monitors

Monitors watch GitHub events and trigger agents:

- **IssueMonitor**:
  - Monitors GitHub issues
  - Detects trigger keywords
  - Posts the agent's answer as a comment. It creates no branch or PR; the [board worker](../board-workflow.md#stage-4-pr-creation) does that

- **PRMonitor**:
  - Monitors pull requests
  - Detects trigger keywords
  - Pins `[Approved]` requests to the head commit
  - Posts the agent's answer as a comment. It does not commit or push

### 3. Security

Security components ensure safe operation:

- **SecurityManager**:
  - User authorization (allowlist)
  - Rate limiting
  - Repository validation
  - Trigger validation

### 4. Utils

Utility functions for common operations:

- **GitHub utilities**:
  - Token management
  - GitHub CLI wrapper

## Data Flow

```
Workflow or local run
    |
Monitor lists open items updated in the last 24 hours
    |
Trigger from an approver, not yet answered
    |
Security checks (account, action, repository, rate limit)
    |
Agent runs
    |
Comment on the issue or PR
```

Automatic fixes on pull requests are not part of this CLI's monitors. They run in `automation-cli review respond` and `review failure`; see [Review Auto-Response](../auto-response.md).

## Agent Selection

1. **Named in the trigger**: `[Approved][OpenCode]` uses OpenCode. If it is not available, the request fails with a message
2. **Not named**: the available agent with the highest built-in priority is used

## Extensibility

### Adding New Agents

1. Create a new agent implementation in `tools/rust/github-agents-cli/src/agents/`
2. Implement required traits
3. Add to agent initialization in monitors

### Adding New Monitors

1. Create new monitor in `tools/rust/github-agents-cli/src/monitors/`
2. Implement event detection logic
3. Use SecurityManager for validation
4. Use agents for implementation

## Configuration

Configuration is managed through:

1. **Environment variables**:
   - `GITHUB_TOKEN`: GitHub authentication
   - `GITHUB_REPOSITORY`: Target repository
   - `OPENROUTER_API_KEY`: OpenRouter agents

2. **Config files**:
   - `.agents.yaml`: `security` and `pr_review` sections

## Deployment

The CLI can be deployed in multiple ways:

1. **Build from source**: `cd tools/rust/github-agents-cli && cargo build --release`
2. **GitHub Actions**: Pre-built binaries available in releases
3. **CLI usage**: `./github-agents issue-monitor` or `./github-agents pr-monitor`
