# Agentic Codebase Analysis & Issue Creation Pipeline

## Overview

Two optional workflows use agents to find and discuss work:

1. **Codebase analysis** (`.github/workflows/codebase-analysis.yml`): agents read the code and create issues
2. **Backlog refinement** (`.github/workflows/backlog-refinement.yml`): agents comment on open issues

Both run the Rust `github-agents` CLI (`tools/rust/github-agents-cli/`). Both are **manual only** (their schedules are commented out), default to a dry run, and require the repository variable `ENABLE_AGENTS` to be `true`.

Neither starts any implementation. An issue they create needs an `[Approved][Agent]` comment from an approver, after which the [board worker](board-workflow.md) picks it up.

Gemini and Codex are [legacy / not allowed](agent-matrix.md#legacy-agents-gemini-and-codex-not-allowed); the CLI skips them.

---

## Part 1: Codebase Analysis

### How It Works

1. Files are selected by glob pattern
2. Each selected agent gets the same prompt and returns findings
3. Findings below the minimum priority are dropped
4. Findings that match a recent issue are dropped (see below)
5. The rest become issues, up to the limit, and are added to the project board if `board-manager` is available

### Workflow Inputs

| Input | Default |
|-------|---------|
| `agents` | `claude` |
| `max-issues` | `3` |
| `min-priority` | `P2` (P0 is highest, P3 lowest) |
| `dry-run` | `true` |
| `include-paths` | `packages/**/*.py,tools/**/*.py` |

### Issue Format

Each issue has a category, priority, effort estimate, summary, details, affected files, and a suggested fix. It is labelled `automated`, `needs-review`, and `agentic-analysis`, plus its category and priority.

The issue footer says to reply with `[Approved]`. The board worker needs the agent's name as well: `[Approved][Claude]`.

### Deduplication

Each issue carries a hidden fingerprint: a hash of its category, priority, first affected file and line, and the first words of its title. A finding is skipped if an issue from the last 30 days has the same fingerprint. The same problem described in different words is not recognized.

---

## Part 2: Backlog Refinement

### How It Works

1. The workflow selects open issues between the minimum age and 365 days, without the labels `blocked`, `wontfix`, or `in-progress`
2. Each agent reads the issue and its comments from its own perspective: Claude (architecture), OpenCode (maintainability), Crush (implementation)
3. An agent is told to answer only if it has something new to add. Answers under 50 characters are dropped
4. The rest are posted as comments

The issues have not been approved by anyone, so Claude can read files here but not run commands. OpenCode and Crush are not restricted.

A hidden marker in each comment keeps the same agent from commenting on that issue again for 14 days. Whether a comment repeats an earlier one is left to the model; the tool does not compare them.

### Workflow Inputs

| Input | Default |
|-------|---------|
| `agents` | `claude` |
| `max-issues` | `5` |
| `max-comments` | `2` per issue |
| `min-age-days` | `3` |
| `dry-run` | `true` |
| `enable-issue-management` | No effect at present |

---

## Implementation

| Component | Location |
|-----------|----------|
| Analyzer and finding format | `tools/rust/github-agents-cli/src/analyzers/` |
| Issue creation and deduplication | `tools/rust/github-agents-cli/src/creators/issue.rs` |
| Backlog refinement | `tools/rust/github-agents-cli/src/monitor/refinement.rs` |

Run them locally with `github-agents analyze --dry-run` and `github-agents refinement-monitor --dry-run`.

## Security Considerations

- Trigger keywords in the agents' text are neutralized, so a generated issue or comment cannot approve itself
- Issue text and comments are given to refinement agents as untrusted input. That is an instruction to the model, not a barrier
- Claude runs on the runner host with permission prompts off, also in a dry run. A dry run stops the tool from posting; it does not restrict the agent
