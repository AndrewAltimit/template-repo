# AI Agents Documentation

Which agents this repository uses, what each one does, and how they fit together.

> **New to the agent system?** Start with the [Board-Centric Workflow Guide](board-workflow.md) for the flow from issue to merged PR, and the [Security Model](security.md) for what limits the agents.

## The AI Agent Ecosystem

### 1. Claude Code (Primary Development Assistant)

**Role**: Main development partner for complex tasks

**Responsibilities**:
- Architecture design and implementation
- Complex refactoring and debugging
- Writing comprehensive documentation
- Creating and modifying CI/CD pipelines
- Test development and coverage improvement
- Following project-specific guidelines in AGENTS.md and CLAUDE.md

**Access**: claude.ai/code

**Key Features**:
- Deep understanding of entire codebase
- Can execute commands and modify multiple files
- Follows container-first philosophy
- Optimized for single-maintainer workflow

### 2. Automated PR Reviewers (Claude + OpenRouter)

**Role**: Advisory review of code changes

`.github/workflows/pr-validation.yml` runs three reviews in parallel on every non-draft PR, and on drafts labelled `help wanted`:
- **Claude security review** (`security` profile in `review-profiles.yaml`)
- **Claude quality review** (`quality` profile)
- **OpenRouter general review** (`openrouter-general` profile, `particle-ai/particle-1`)

An optional AgentCore review runs when the `agentcore-review` label is applied. Reviews are non-blocking. The review prompt includes excerpts of `README.md`, `CONTRIBUTING.md`, and `CLAUDE.md` (read from the base branch so a PR cannot rewrite reviewer guidance).

### 3. GitHub Copilot (Code Review)

**Role**: Additional code review perspective

**Responsibilities**:
- Reviews code changes in pull requests
- Suggests improvements and optimizations
- Identifies potential issues
- Provides alternative implementations

**Access**: GitHub pull request interface

**Key Features**:
- Complements the Claude and OpenRouter automated reviews
- Provides inline suggestions
- Focuses on code quality and best practices

### 4. Board Agent Worker

**Role**: Implements approved issues

- Runs every 12 hours, or manually
- Takes issues with an `[Approved][Agent]` trigger from an approver, and adds them to the board if needed
- Claims the issue so that two agents do not work on it
- Works on the branch `agent/<agent>/issue-<number>` and opens a pull request

**Location**: `.github/workflows/board-agent-worker.yml`, `.github/actions/board-agent-work/`, and `tools/rust/board-manager/`

### 5. Automatic Fixes on Pull Requests

**Role**: Answers AI reviews and repairs failed checks

- Two jobs in `pr-validation.yml`: `agent-review-response` and `agent-failure-handler`
- Commit and push to the PR branch without a separate approval, up to 5 times each
- Turned off for a PR by the `no-auto-fix` label

See [Review Auto-Response](auto-response.md).

### 6. PR Review Monitor

**Role**: Answers `[Action][Agent]` triggers on pull requests

- Runs hourly, on inline review comments, and on "changes requested" reviews
- Acts only on triggers from an approver, such as `[Review][Claude]`
- Posts a comment. It does not commit, push, or change the draft state

**Location**: `.github/workflows/pr-review-monitor.yml` and `tools/rust/github-agents-cli/`

This is not the same as [`pr-monitor`](pr-monitoring.md), a local tool that waits for new PR comments during development.

## AI Safety Training

**Important**: Working with advanced AI systems requires understanding potential risks and safety measures. Before deploying AI agents in production, review the [AI Safety Training Guide](human-training.md) which covers:

- Understanding AI deception and hidden behaviors
- Scalable oversight techniques for managing smarter systems
- Capability escalation scenarios and mitigation strategies
- Specification gaming and reward hacking prevention
- Trust and control frameworks
- Emergency procedures for suspected misalignment

This training is based on educational content from AI safety researcher Robert Miles and provides practical knowledge for safe human-AI collaboration.

### sleeper agents Integration

The repository includes a research package for training and evaluating models with backdoors. It does not scan the agents described on this page:

- **Automated Testing**: The package's tests run in CI when its code changes
- **Multiple Detection Methods**: Residual stream analysis, attention patterns, and behavioral testing
- **CPU and GPU Support**: Can run on both CPU (for CI) and GPU (for comprehensive analysis)
- **Rust Orchestration CLI**: The `sleeper-cli` binary provides fast host-side orchestration without requiring Python locally; it manages Docker containers, submits jobs, and generates reports

See the [sleeper agents Package](../../packages/sleeper_agents/README.md) for detailed documentation.

### Economic Agents Integration

The repository includes an **Economic Agents Simulation Framework** that demonstrates autonomous AI economic capability for governance research:

- **Autonomous Operation (simulated)**: Agents complete tasks, earn mock cryptocurrency, form companies, and seek investment against mock backends; real-world unbound agency has not been demonstrated (see [ETRA-2025-AEA-001](../projections/latex/ai-agents-economic-actors.tex))
- **Mock-to-Real Architecture**: Identical REST API interfaces allow switching between simulation and production backends
- **Governance Research**: Raises questions about AI legal personhood, fiduciary duty, liability, and competitive dynamics
- **Simulation Realism**: Latency, competition, market cycles, reputation systems, and investor behavior modeling
- **Integration Points**:
  - Uses Claude Code as the execution engine for task completion
  - Sub-agent hierarchy (board members, executives, ICs) for organizational simulation
  - Decision engine with LLM-powered strategic resource allocation
  - Dashboard for real-time observation of agent economic behavior

See the [Economic Agents Package](../../packages/economic_agents/README.md) for detailed documentation.

### OASIS_OS (External Repository)

**OASIS_OS** has been moved to its own dedicated repository: [github.com/AndrewAltimit/oasis-os](https://github.com/AndrewAltimit/oasis-os)

An embeddable operating system framework in Rust with pluggable rendering backends (PSP hardware, SDL2, UE5), window manager, virtual filesystem, and command interpreter. Includes its own CI/CD pipeline, containerized PPSSPP emulator testing, and AI code review.

### rust-psp SDK (External Repository)

The **rust-psp SDK** lives at [github.com/AndrewAltimit/rust-psp](https://github.com/AndrewAltimit/rust-psp), a modernized edition 2024 fork with safety fixes, kernel mode support, and containerized CI. Used by the OASIS_OS PSP backend as a git dependency.

## How They Work Together

### Complete Automation Flow

```
Issue -> [Approved][Agent] -> Claim -> Branch and PR -> AI reviews and fixes -> Checks -> Merge
           (a person)                                      (up to 5 rounds)          (a person)
```

> **Detailed walkthrough**: See [Board-Centric Workflow Guide](board-workflow.md)

### Development Flow

1. **Refinement (optional)**: agents comment on open issues when someone starts `backlog-refinement.yml`
2. **Approval**: an agent admin comments `[Approved][Claude]` on the issue
3. **Work**: the board worker claims the issue, and the agent writes the change on a new branch
4. **Pull request**: the workflow opens it, linked to the issue
5. **Review**: Claude (security and quality) and OpenRouter review it. An agent answers the reviews and repairs failed checks
6. **Merge**: a person reads the diff and merges

### Division of Labor

| Task | Claude Code | OpenRouter | Copilot | OpenCode | Crush |
|------|------------|------------|---------|----------|--------|
| Architecture Design | Primary | No | No | Secondary | Secondary |
| Implementation | Primary | No | No | Secondary | Secondary |
| Documentation | Primary | No | No | Secondary | Secondary |
| Code Review | Primary | Primary | Secondary | Secondary | Secondary |
| Issue Triage | Secondary | No | No | Secondary | Secondary |
| Review Response | Primary | No | No | Secondary | Secondary |

Gemini and Codex are **legacy / not allowed**; see [Legacy agents](agent-matrix.md#legacy-agents-gemini-and-codex-not-allowed). The full roster by environment is in the [Agent Availability Matrix](agent-matrix.md).

## Configuration

### Agent Configuration

| File | Purpose |
|------|---------|
| `.agents.yaml` | Approvers and trusted sources (some other keys [have no effect](security-detailed.md#settings-that-look-enforced-but-are-not)) |
| `ai-agents-board.yml` | Project board, enabled agents, claim timeouts |
| `review-profiles.yaml` | What each reviewer looks for |

The repository variable `ENABLE_AGENTS` must be `true` for any agent workflow to run. See [GitHub Secrets and Variables](../infrastructure/github-environments.md).

### Running Agents Locally

```bash
# Build the Rust CLI tools
cd tools/rust/github-agents-cli && cargo build --release
cd tools/rust/board-manager && cargo build --release
cd tools/rust/pr-monitor && cargo build --release
cd tools/rust/markdown-link-checker && cargo build --release
cd tools/rust/code-parser && cargo test   # library, no binary
cd tools/rust/automation-cli && cargo build --release

# Local runs ignore ENABLE_AGENTS and use your own credentials

# Run issue monitor
github-agents issue-monitor

# Run PR monitor
github-agents pr-monitor

# Run refinement monitor
github-agents refinement-monitor

# Run codebase analysis (creates issues from findings)
github-agents analyze --agents claude --dry-run

# Board operations
board-manager ready                        # Get ready work
board-manager claim 123 --agent claude     # Claim an issue
board-manager release 123 --agent claude   # Release a claim

# PR feedback monitoring (used during development)
pr-monitor 123               # Monitor PR #123 for admin/review comments
pr-monitor 123 --timeout 600 # With custom timeout

# Markdown link checking (used in CI)
md-link-checker docs/        # Check all links in docs/

# Board work is typically triggered via GitHub Actions
# but can be tested locally via the workflow_dispatch trigger
```

**Rust CLI Tools:**

| Tool | Location | Purpose |
|------|----------|---------|
| `github-agents` | `tools/rust/github-agents-cli/` | Issue/PR monitoring, refinement, analysis |
| `board-manager` | `tools/rust/board-manager/` | GitHub Projects v2 board operations |
| `pr-monitor` | `tools/rust/pr-monitor/` | PR feedback monitoring during development |
| `gh-validator` | `tools/rust/gh-validator/` | GitHub CLI wrapper for secret masking |
| `md-link-checker` | `tools/rust/markdown-link-checker/` | Fast concurrent link validation |
| `code-parser` | `tools/rust/code-parser/` | Parse code blocks from AI responses |
| `automation-cli` | `tools/rust/automation-cli/` | Unified CI/CD orchestration, service launching, automation |
| `mcp-code-quality` | `tools/mcp/mcp_code_quality/` | Rust MCP server for code quality |

### GitHub Actions Automation

| Workflow | Purpose | Schedule |
|----------|---------|----------|
| `scheduled-agent-work.yml` | Process board work | Every 12 hours |
| `board-agent-worker.yml` | Reusable agent executor | Called by above |
| `backlog-refinement.yml` | AI insights on issues | Manual |
| `codebase-analysis.yml` | Create issues from findings | Manual |
| `pr-review-monitor.yml` | Answer triggers on PRs with comments | Hourly + events |
| `pr-validation.yml` | AI reviews, automatic fixes, checks | PR events |

## Best Practices

### For Issue Creation
- Use issue templates
- Apply appropriate labels (bug, feature, etc.)
- Provide detailed descriptions
- Include code examples when relevant

### For Claude Code
- Provide clear AGENTS.md and CLAUDE.md guidelines
- Use for complex, multi-file changes
- Leverage for documentation and tests
- Ask to follow container-first approach

### For Automated Reviews
- Keep `README.md`, `CONTRIBUTING.md`, and `CLAUDE.md` accurate; reviewers read them as context
- Tune review focus in `review-profiles.yaml`
- Don't block PR on review failures

### For Agent Monitoring
- Check agent logs regularly
- Monitor for failed runs
- Review agent comments for accuracy
- Manually override when necessary

## Security Considerations

- Claude runs on the runner host with permission prompts off, not in a container
- A person approves each issue and merges each pull request. Reviews and automatic fixes in between need no approval
- `ENABLE_AGENTS` stops new agent jobs. Cancel running ones separately

See the [Security Model](security.md) for the rules and their limits.

## Troubleshooting

See [Troubleshooting](board-workflow.md#troubleshooting) in the workflow guide.

## Future Enhancements

- Integration with more AI models
- Custom training on project patterns
- Automated testing improvements
- Performance metrics dashboard
- Multi-repository support
- Slack/Discord notifications

