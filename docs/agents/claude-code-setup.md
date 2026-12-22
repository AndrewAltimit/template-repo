# Claude Code Setup and Configuration

This guide covers the setup and usage of Claude Code as the primary AI development assistant in this repository.

## Overview

Claude Code is Anthropic's official CLI tool for AI-assisted development. It serves as the primary development partner for complex tasks including architecture design, implementation, debugging, and documentation.

## Installation

### Prerequisites

- **Node.js 26.13.0** (current LTS; the version the runner and workflows use)
- **nvm** (Node Version Manager) - recommended for managing Node.js versions

### Step 1: Install nvm and Node.js

```bash
# Install nvm (if not already installed)
curl -o- https://raw.githubusercontent.com/nvm-sh/nvm/v0.39.0/install.sh | bash

# Reload shell configuration
source ~/.bashrc  # or ~/.zshrc

# Install and use Node.js 26.13.0
nvm install 26.13.0
nvm use 26.13.0
```

### Step 2: Install Claude CLI

```bash
# Ensure correct Node.js version
nvm use 26.13.0

# Install Claude Code globally
npm install -g @anthropic-ai/claude-code
```

### Step 3: Authenticate

```bash
# Run the login command
claude login
```

This opens a browser for authentication. After successful login, credentials are stored in one of these locations:
- `~/.claude.json` (most common)
- `~/.config/claude/claude.json`
- `~/.claude/claude.json`

## Authentication Methods

### Subscription Authentication (Default)

Claude CLI uses subscription-based authentication tied to your Anthropic account:

```bash
claude login
```

**Important**: Subscription authentication is machine-specific. The tokens cannot be transferred to containers or other machines.

### API Key Authentication (Alternative)

For CI/CD environments or when subscription auth is unavailable:

```bash
export ANTHROPIC_API_KEY="your-api-key-here"
```

The agent workflows do not pass this variable; they use the login on the runner.

## Usage

### Interactive Mode

```bash
# Start an interactive Claude Code session
./tools/cli/agents/run_claude.sh

# Or directly
claude
```

### In This Repository

Claude Code is configured via `CLAUDE.md` which provides:
- Project context and philosophy
- Available commands and tools
- Container-first guidelines
- MCP server configurations
- Security considerations

## Key Features

| Feature | Description |
|---------|-------------|
| **Multi-file Editing** | Can read and modify multiple files in a single session |
| **Command Execution** | Runs shell commands. It asks for permission first in interactive use; workflow agents run with prompts off |
| **MCP Integration** | Connects to the MCP servers configured in `.mcp.json` (19 active servers available; see [MCP docs](../mcp/README.md)) |
| **Context Awareness** | Understands entire codebase through CLAUDE.md |
| **Tool Use** | Full tool use capabilities for development tasks |

## MCP Server Access

The default `.mcp.json` runs servers over STDIO: code-quality, content-creation, blender, opencode, crush, github-board, agentcore-memory, reaction-search, and sprite-sheet. `.mcp.json.full` adds the specialized and remote servers. Ports listed in the MCP docs apply only when a server runs in HTTP/standalone mode.

See [MCP Documentation](../mcp/README.md) for the complete list of available servers.

## Container Considerations

Claude Code runs on the host machine rather than in containers due to authentication constraints:

1. **Session-based Auth**: Subscription tokens are machine-specific
2. **Container Isolation**: Credentials don't transfer to container environments
3. **Security Design**: Prevents credential sharing across environments

For detailed technical explanation, see [Claude Authentication](claude-auth.md).

## Best Practices

### Effective Prompting

1. **Be Specific**: Clear, detailed requests yield better results
2. **Provide Context**: Reference specific files or code sections
3. **Use CLAUDE.md**: The configuration file provides project-specific guidance
4. **Follow Conventions**: Request adherence to project patterns

### Security Considerations

1. **Review Generated Code**: Always review AI-generated code before committing
2. **No Secrets in Prompts**: Never include API keys or credentials
3. **Container-First**: Use containerized commands for CI/CD operations
4. **Validate Changes**: Run tests after significant modifications

### Integration with Other Agents

Claude Code works alongside OpenRouter (general PR review), OpenCode and Crush (code generation via OpenRouter), and GitHub Copilot (PR suggestions). Claude itself runs the security and quality PR reviews. See the [Agent Availability Matrix](agent-matrix.md) for the full roster; Gemini and Codex are legacy / not allowed.

## Troubleshooting

### Common Issues

| Issue | Solution |
|-------|----------|
| `claude: command not found` | Run `nvm use 26.13.0` then reinstall |
| `Invalid API key` | Run `claude login` or set `ANTHROPIC_API_KEY` |
| Wrong Node.js version | Use `nvm use 26.13.0` before running claude |
| Auth not persisting | Check `~/.claude.json` exists and has correct permissions |

### Verify Installation

```bash
# Check Node.js version
node --version  # Should be v26.13.0

# Check Claude CLI
claude --version

# Check authentication
ls -la ~/.claude.json
```

### Re-authenticate

If authentication issues persist:

```bash
# Remove existing auth
rm ~/.claude.json

# Re-login
nvm use 26.13.0
claude login
```

## Quick Setup Script

A setup script is provided to automate host configuration:

```bash
./automation/setup/agents/setup-host-for-agents.sh
```

This script:
- Checks for required tools (Python, pip, Claude CLI, GitHub CLI)
- Verifies authentication status
- Installs Python dependencies
- Provides guidance for missing components

## Environment Variables

| Variable | Purpose | Required |
|----------|---------|----------|
| `ANTHROPIC_API_KEY` | API key authentication (alternative to login) | No |
| `GITHUB_TOKEN` | GitHub API access for agent operations | Yes (for agents) |
| `GITHUB_REPOSITORY` | Repository context | Yes (for agents) |

## Related Documentation

- [CLAUDE.md](../../CLAUDE.md) - Project-specific Claude configuration
- [Claude Authentication](claude-auth.md) - Why agents run on host
- [Claude Expression](claude-expression.md) - Communication style guide
- [AI Agents Overview](README.md) - Complete agent ecosystem
- [AI Code Agents](../integrations/ai-services/ai-code-agents.md) - Code generation agents
