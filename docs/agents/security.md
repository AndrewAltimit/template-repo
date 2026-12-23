# AI Agents Security Documentation

## Overview

Agents in this repository read text that strangers can write, and they hold a token that can push code. This page describes what limits them, and where those limits stop. For a job-by-job table, see [Agent Jobs](security-detailed.md).

The short version:

- A named person approves an issue before the board worker starts an agent on it.
- Agent work ends at a pull request. No workflow merges one.
- AI reviews and the automatic fix loop on open pull requests run **without** a separate approval.
- Claude runs directly on the runner host with permission prompts off. The boundary is that machine and its user account, not a sandbox.

## Known Limits

Read these before relying on anything below.

1. **No sandbox for Claude.** It runs as the runner user, with network access and a write token (`AGENT_TOKEN`). If that user is in the `docker` group, it is effectively root on the host.
2. **Issue approval is not tied to the issue text.** The board worker reads the issue and all its comments when it runs, which can be hours after approval. Later edits and comments are included. An approval has no expiry.
3. **The automatic fix loop is not tied to a commit.** It works on the current branch tip and does not wait for approval.
4. **Approval identifies an account, not a person.** If `AGENT_TOKEN` belongs to an approver, GitHub cannot tell the agent from that person. Use a separate account for agents.
5. **Wrappers can be bypassed.** `git-guard` and `gh-validator` only work when they come first on `PATH`. Calling `/usr/bin/git` directly skips them unless the host is [hardened](../infrastructure/wrapper-guard.md), and even then they are a strong speed bump, not a sandbox.
6. **Trust labels are advice to a model.** Agents see community comments, labelled as less trusted. Prompt injection is reduced, not solved.
7. **Workflow files come from the pull request branch.** Anyone who can push a branch to this repository can change its gates. Forks are skipped by a check in the same file, so also require approval for workflow runs from outside contributors in GitHub's settings.

Merging to `main` is protected by GitHub settings, not by these files. Require a pull request, at least one approval, and passing status checks on `main`; see [Protecting main](../infrastructure/github-environments.md#protecting-main).

## Security Features

### 1. Multi-Layer Security Implementation

#### Workflow-Level Security (First Layer)
- **Kill switch**: every agent job requires the repository variable `ENABLE_AGENTS` to equal `true`
- **Fork guard**: `pr-validation.yml` skips its build, test, and review jobs for pull requests from forks. The review-response and status jobs do not depend on this guard
- **Labels**: `no-auto-fix` on a pull request turns off the automatic fix loop

Workflow conditions do not check who wrote a comment. That happens in the next layer.

#### Application-Level Security (Second Layer)
- **Approver list**: the Rust CLIs (`github-agents`, `board-manager`) accept triggers only from listed accounts
- **Rate limiting**: the monitors limit triggers per user and action. The count is kept in memory, so it restarts with each run
- **Repository validation**: the monitors can be restricted with `allowed_repositories`

### 2. Agent Admins

Approvers are listed in `.agents.yaml` under `security.agent_admins`. The repository owner (from `GITHUB_REPOSITORY`) is always included.

#### Agent Admin Capabilities

1. **Trigger agent actions** with `[Action][Agent]` keywords
2. **Extend iteration limits** with `[CONTINUE]` (see below)
3. **Authoritative comments**: their comments are marked as authoritative in agent prompts. Comments an agent posted with an admin's token are not

### 3. Agent Iteration Limits and Continue

After the AI reviews finish, or when lint or tests fail, an agent may push fixes to the pull request. Each push starts the pipeline again, so the loop has a limit.

#### How Iteration Tracking Works

- Iterations are counted from pull request comments that contain `<!-- agent-metadata:type=TYPE:iteration=N -->`
- `review-fix` (answers reviews) and `failure-fix` (repairs failed checks) are counted separately
- Each has a limit of 5, set in `pr-validation.yml`
- The count covers the whole pull request. A human push does not reset it

#### The `[CONTINUE]` Command

An agent admin can comment `[CONTINUE]` (any case) to add 5 more iterations. Several such comments add up: one allows 10 in total, two allow 15.

At present this extends only `review-fix`. The failure repair command still stops at 5.

### 4. Keyword Trigger System - Command and Control

Triggers start board work and monitor actions. They are not needed for AI reviews or the automatic fix loop.

#### Trigger Format

`[Action][Agent]`, in any case, for example `[Approved][Claude]`.

For the monitors the `[Agent]` part is optional; without it the highest-priority available agent is used. For board work it is required. A requested agent is never silently replaced: if it is unknown, disabled, or not installed, the request fails with a message.

**In the monitors (`github-agents`):**
- Triggers inside code blocks, inline code, blockquotes, and HTML comments are ignored
- Comments generated by the tool itself are never treated as triggers
- The newest authorized trigger counts. The issue or PR body is used only when no comment has one
- Each trigger is acted on once
- Bot accounts are never authorized
- Model output is neutralized before the monitor posts it (`[Approved]` becomes `\[Approved\]`; hidden markers and board-claim tags are defused too), so a reply cannot act as an approval
- For PR reviews, `[Review]`, `[Debug]`, and `analyze`, Claude gets `--tools Bash,Read,Grep,Glob --strict-mcp-config`: it can run commands to validate its findings, but has no edit tools and no MCP servers. Commands can still write files, so this is not a security boundary
- Backlog refinement reads issues that strangers wrote and nobody approved, so there Claude gets `--tools Read,Grep,Glob --strict-mcp-config`: no commands. It can still read any file the runner user can, and its answer is posted as a comment
- OpenCode and Crush keep all their tools in every mode, refinement included

**In `board-manager`**, which decides whether an issue is approved for work, the same rules apply: quoted text, code, HTML comments, comments generated by the tools, and bot accounts do not count. The board worker also requires the trigger to name the agent it is running.

#### Supported Actions

| Action | On an issue, board worker | On an issue, issue monitor | On a pull request, PR monitor |
|--------|---------------------------|----------------------------|-------------------------------|
| `[Approved]` | Implements it and opens a PR | Posts a proposed solution as a comment | Runs the agent and posts its answer as a comment |
| `[Review]`, `[Debug]` | Not an approval | Posts an analysis | Posts an analysis |
| `[Summarize]` | Not an approval | Posts a summary, no model used | Posts a summary, no model used |
| `[Close]` | Not an approval | Closes the issue | Closes the PR |

The issue monitor runs only when someone starts `auto-review.yml` by hand.

#### Supported Agents
- `[Claude]`: Claude Code
- `[OpenRouter]`: OpenRouter API (text only, monitors only)
- `[OpenCode]`: OpenCode
- `[Crush]`: Charm Bracelet Crush

Gemini and Codex are legacy and not allowed; `[Gemini]`/`[Codex]` triggers are rejected with a policy error. See [Legacy agents](agent-matrix.md#legacy-agents-gemini-and-codex-not-allowed).

#### Security Flow (monitors)
1. An approver comments with `[Action][Agent]`
2. The monitor checks the account, action, repository, and rate limit
3. For `[Approved]` on a pull request, it pins the head commit (see [Commit-Level Validation](#1-commit-level-validation-for-pull-requests))
4. The agent runs, and the monitor posts the result as a comment

### 5. Configuration

Security settings live in `.agents.yaml`:

```yaml
security:
  # Can trigger agents. Humans only.
  agent_admins:
    - AndrewAltimit

  # Comments marked as trusted context. Cannot trigger agents.
  trusted_sources:
    - AndrewAltimit
    - github-actions[bot]
    - dependabot[bot]
```

#### Configuration Options:
- `agent_admins`: accounts that can trigger agents (bot accounts are never authorized)
- `trusted_sources`: accounts whose comments are trusted as context. `board-manager` also accepts their claim comments (see [Board Claims and Approvals](#4-board-claims-and-approvals))
- `enabled`: whether the monitors' security checks run (default: true)
- `allowed_actions`: actions that may be triggered (default: `issue_`/`pr_` variants of `approved`, `review`, `summarize`, `debug`, `close`)
- `reject_message`: message shown to unauthorized users
- `rate_limit_window_minutes`: rate limit window (default: 60)
- `rate_limit_max_requests`: maximum requests per window (default: 10)
- `allowed_repositories`: allowed repositories (empty = all)

A config file that exists but is invalid is a hard error for the monitors. Several other keys in the file [have no effect](security-detailed.md#settings-that-look-enforced-but-are-not).

### 6. Environment Variables

Add users to the monitors' allow list (bot accounts are still refused):
```bash
export AI_AGENT_ALLOWED_USERS="user1,user2"
```

When no `.agents.yaml` is present, the monitors fall back to a built-in default admin. Override it with:
```bash
export AI_AGENT_DEFAULT_ADMIN="owner1,owner2"
```

### 7. Security Manager (Rust CLI)

The security functionality is implemented in Rust and available via the `github-agents` CLI (`tools/rust/github-agents-cli`):

```bash
github-agents security [--config .agents.yaml] [--format text|json] <command>

# Check if user is allowed (exit 8 if not allow-listed)
github-agents security check-user --username "AndrewAltimit"

# Check if action is allowed (exit 8 if not)
github-agents security check-action --action "issue_approved"

# Validate PR head commit matches the approved SHA (exit 8 on mismatch)
github-agents security validate-pr-commit --pr 123 --expected-sha "abc1234" [--repo owner/repo]

# Parse trigger from comment (prints action/agent, or "No trigger found")
github-agents security parse-trigger --comment "[Approved][Claude]"
```

`--config` (default `.agents.yaml`) and `--format` (default `text`) are accepted before or after the subcommand. `--expected-sha` must be 7-64 hex characters; `--repo` defaults to `GITHUB_REPOSITORY`. With `--format json` the commands print `{username, allowed}`, `{action, allowed}`, `{pr, expected_sha, head_sha, valid}` and `{found, action, agent}` respectively. A failed check exits with code 8 (security check failed); `parse-trigger` applies the same code-span, blockquote and HTML-comment filtering as the monitors.

## Human Oversight and Safety Training

People working with agents should read the [AI Safety Training Guide](human-training.md). It covers hidden capabilities, deceptive alignment, scalable oversight, and specification gaming.

A person decides twice: which issue gets approved, and which pull request gets merged. Between those points agents write, review, and revise on their own, so the final reading of the diff matters most.

## Advanced Security Features

### 1. Commit-Level Validation for Pull Requests

This applies to one route only: `[Approved][Agent]` on a pull request, handled by `github-agents pr-monitor`. The automatic fix loop and the board worker have no such check.

#### The Threat Model
Someone could open a harmless pull request, wait for approval, and then push different code before or while the agent runs.

#### Our Multi-Stage Defense

**Stage 1 - Approval Freshness**
- The PR head commit must not be newer than the `[Approved][Agent]` comment
- Commit dates are supplied by the client, so this catches ordinary pushes but not back-dated commits. Stages 2 and 3 are the authoritative checks

**Stage 2 - Pre-Execution Pin**
- The head SHA seen when the trigger was found must still be the head right before the agent starts

**Stage 3 - Pre-Publish Pin**
- The head SHA must be unchanged after the agent finishes. Otherwise its answer is discarded and approval is needed again

The monitor posts the answer as a comment and does not push. The pin controls that answer; it does not restrict what the agent process does while running.

The same SHA comparison is available as `github-agents security validate-pr-commit`.

#### Configuration a pull request cannot change

In workflows triggered by pull request events, the CLIs read `.agents.yaml`, `review-profiles.yaml`, and the `README.md`/`CLAUDE.md` context from the base branch when the PR modifies them. Reviews never load `.mcp.json`. If the comparison with the base branch fails, they use the working copy and log a warning. Workflow files, actions, and scripts still come from the PR branch.

### 2. Automatic Secret Masking via gh-validator

`gh-validator` is a Rust wrapper installed as `gh` ahead of the real GitHub CLI on `PATH`. It checks commands that post content and masks secrets it recognizes.

```
Agent gh command -> gh-validator -> masking and checks -> real gh -> GitHub
```

For commands that post content it:
- Masks secrets based on `.secrets.yaml` and a built-in baseline
- Refuses Unicode emoji
- Refuses content from stdin, which it cannot inspect
- Checks that reaction image URLs exist (allowed hosts only)

**What it does not catch:** secrets in an unlisted format, encoded secrets, secrets committed in code, and anything sent by a tool other than `gh`.

The baseline is always active, whatever the config says. It covers the values of `GITHUB_TOKEN`, `GH_TOKEN`, `GH_ENTERPRISE_TOKEN`, `GITHUB_ENTERPRISE_TOKEN`, `ANTHROPIC_API_KEY`, and `OPENROUTER_API_KEY`, plus GitHub token, AWS key, Anthropic key, Slack token, and private key formats.

For installation and configuration, see [Claude Code Hooks and gh-validator](../developer/claude-code-hooks.md). For host hardening and audit logs, see [Wrapper Guard](../infrastructure/wrapper-guard.md).

### 3. Deduplication and State Management

The monitors look only at open issues and pull requests updated in the last 24 hours, and act on each trigger once:

- Monitor replies carry a hidden `<!-- github-agents:trigger-response -->` marker (older replies start with `[AI Agent]`)
- A trigger followed by such a reply from a trusted account (approver, bot, or the agent's own account) counts as handled
- A new trigger after that reply is processed again

### 4. Board Claims and Approvals

`board-manager` (see [Board Workflow](board-workflow.md)) uses the same account lists:

**Claim authorship**
- Claims are structured issue comments (`[Agent Claim]`, `[Claim Renewal]`, `[Agent Release]`)
- Only those written by a user in `security.agent_admins` or `security.trusted_sources` count (case-insensitive; GitHub App authors match their `name[bot]` entry)
- If `.agents.yaml` cannot be loaded, only comments by the repository owner count

**Approval**
- Only `[Approved][Agent]` in the issue body or a comment approves an issue
- It counts only when written by the project owner, the repository owner, or a user in `security.agent_admins`; `trusted_sources` cannot approve
- When an agent is given (`ready --agent A --approved-only`, `check-approval --agent A`, `find-approved --agent A`), the trigger must name that agent. `[Approved][Claude]` and `[Approved][Claude Code]` both approve for `claude`
- There is no command to revoke an approval. Edit or delete the comment, or close the issue

## GitHub Token Management

### Token Configuration Methods

#### 1. GitHub Actions (Recommended)

Agent workflows read **repository** secrets and the **repository** variable `ENABLE_AGENTS`. They do not use a GitHub Environment, so values stored in one are not visible to them. See [GitHub Secrets and Variables](../infrastructure/github-environments.md) for the list and setup steps.

#### 2. Local Development

```bash
# Option 1: Use environment variable
export GITHUB_TOKEN="your-token-here"
github-agents issue-monitor

# Option 2: Use gh CLI authentication (recommended)
gh auth login
github-agents issue-monitor
```

Local runs do not check `ENABLE_AGENTS`.

### GitHub Token Permissions

Use a fine-grained token limited to this repository:

| Permission | Access Level | Why It's Needed |
|------------|--------------|-----------------|
| **Actions** | Read | View workflow runs and logs |
| **Commit statuses** | Read | Check CI/CD status on PRs |
| **Contents** | Read + Write | Clone repo, create branches, push commits |
| **Issues** | Read + Write | Read issues, post comments |
| **Pull requests** | Read + Write | Read PRs, create PRs, post comments |

Do not grant account permissions. Give the token an expiry, for example 90 days. The project board needs a second token, `GH_PROJECTS_TOKEN`.

## Sleeper Agents Detection System

The [Sleeper Agents package](../../packages/sleeper_agents/README.md) is research code for training and evaluating backdoored models. It does not scan the agents used in these workflows, and nothing here detects a deceptive model.

## Security Configuration Best Practices

1. **Keep `agent_admins` minimal**, and list only people
2. **Use a separate account for `AGENT_TOKEN`** that is not in `agent_admins`. Add it to `trusted_sources` so its claims count
3. **Read the issue again before approving**, including its comments, and avoid approving long before the next run
4. **[Harden the runner host](../infrastructure/wrapper-guard.md)**, or use a machine that holds nothing else
5. **Protect `main`** with required approvals and status checks

## Security Incident Response

1. **Stop new jobs**: `gh variable set ENABLE_AGENTS --body "false"`
2. **Cancel running jobs**: the variable does not stop them. Use `gh run list --status in_progress` and `gh run cancel RUN_ID`
3. **Revoke the token** if it may be exposed
4. **Investigate**: workflow logs, issue and PR comments, and the [wrapper audit log](../infrastructure/wrapper-guard.md#layer-2-audit-logging)
5. **Remove** compromised accounts from `.agents.yaml`

## Autonomous Mode for CI/CD

Workflow agents run without prompts because nobody is there to answer them. See [Autonomous Mode](architecture/autonomous-mode.md) for the commands and what that means for isolation.

## GitHub Etiquette

Agents must not use @ mentions for AI agents or generic roles, because these can notify unrelated GitHub users. See [GitHub Etiquette](github-etiquette.md).

## Never Do This!

- **NEVER** hardcode tokens in code or commit them to the repository
- **NEVER** log tokens without redaction
- **NEVER** pass tokens as command line arguments (they appear in process lists)
- **NEVER** weaken secret masking in `.secrets.yaml`
- **NEVER** call the real `git` or `gh` by path to get around a wrapper
