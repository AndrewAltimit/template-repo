# Claude Authentication in AI Agents

## Why AI Agents Run on Host Machine

The workflow agents (board worker, reviews, automatic fixes, and monitors) run directly on the host machine instead of in Docker containers. This is a deliberate design choice due to Claude CLI authentication limitations.

### The Authentication Problem

Claude CLI subscription authentication (obtained via `claude login`) is tied to the specific machine and user session where the login was performed. The authentication tokens are stored in various possible locations:
- `~/.claude.json` (most common)
- `~/.config/claude/claude.json`
- `~/.claude/claude.json`
- `/home/runner/.claude.json` (on GitHub runners)

These tokens are not portable to other environments, particularly containers.

When you try to use these credentials in a container, you'll see:
```
Invalid API key · Please run /login
```

### Why This Happens

1. **Session-based Auth**: Claude subscription authentication creates session tokens that are machine-specific
2. **Container Isolation**: Containers run in isolated environments with different system characteristics
3. **Security Design**: This is likely by design to prevent credential sharing across different environments

### Our Solution: Host Execution

We've modified the GitHub Actions workflows to run the AI agents directly on the self-hosted runner machine instead of in containers. This allows the agents to:

1. Access the host's Claude authentication files (automatically searched in multiple locations)
2. Use the same environment where `claude login` was performed
3. Maintain the security context that Claude CLI expects

### Implications of Host Execution

Running on the host machine means:

1. **Python Dependencies**: Must be installed on the host with `pip3 install --user`
2. **Claude CLI Required**: Must be installed on the host machine
3. **No Isolation**: Claude runs with the same permissions as the runner user, with permission prompts off. See [Autonomous Mode](architecture/autonomous-mode.md)
4. **Environment Consistency**: The host must maintain consistent Python and tool versions

### Setup Requirements

For the AI agents to work on your self-hosted runner:

1. **Install nvm and Node.js 26.13.0**:
   - Claude CLI runs on the Node.js version the runner and workflows use (26.13.0, the current LTS)
   - Install nvm, then run `nvm install 26.13.0`
2. **Install Claude CLI**:
   - First run `nvm use 26.13.0`
   - Then `npm install -g @anthropic-ai/claude-code`
3. **Authenticate Claude**:
   - Run `nvm use 26.13.0` first
   - Then `claude login` on the host machine
4. **Install Python Dependencies**: The workflows will attempt to install required packages
5. **GitHub CLI**: Must be available on the host (usually pre-installed on runners)

### Quick Setup

We provide a setup script to help prepare your host machine:

```bash
# Run from the project root directory
./automation/setup/agents/setup-host-for-agents.sh
```

This script will:
- Check for required tools (Python, pip, Claude CLI, GitHub CLI)
- Verify authentication status
- Install Python dependencies with `pip3 install --user`
- Provide guidance for any missing components

## Potential Solutions

### 1. Use API Keys Instead

Claude Code itself accepts `ANTHROPIC_API_KEY`, which also works in containers. The workflows here do not pass this variable, so using it means changing them or setting it in the runner's environment.

### 2. Run on Self-Hosted Runners

This is the current setup: the workflows call `claude` on the runner, using the runner user's login.

### 3. Wait for CI/CD Authentication Support

Claude CLI mentions a `setup-token` command that might support long-lived tokens for CI/CD, but this feature may not be fully available yet.

## Future Improvements

We should monitor Claude CLI updates for:
- Long-lived token support for CI/CD
- Portable authentication methods
- Official guidance for containerized environments
