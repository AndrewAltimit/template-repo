# GitHub Secrets and Variables for AI Agents

What to configure in GitHub before the agent workflows can run, and how to turn them off.

The agent workflows read **repository** secrets and variables. They do not declare a GitHub Environment, so secrets or variables stored in an environment are not visible to them. Only the deployment job in `main-ci.yml` uses the `production` environment.

## The Kill Switch: `ENABLE_AGENTS`

`ENABLE_AGENTS` is a repository variable. Jobs that run an agent start only when its value is exactly `true`. If it is missing or has any other value, they are skipped.

| Workflow | Jobs gated |
|----------|------------|
| `scheduled-agent-work.yml`, `board-agent-worker.yml` | Board queries, stale-claim cleanup, and agent work |
| `pr-validation.yml` | AI reviews, automatic review response, automatic failure repair |
| `pr-review-monitor.yml`, `auto-review.yml` | All agent jobs |
| `backlog-refinement.yml`, `codebase-analysis.yml` | All agent jobs |

Formatting, linting, tests, and builds do not depend on it.

```bash
gh variable set ENABLE_AGENTS --body "true"    # allow agents
gh variable set ENABLE_AGENTS --body "false"   # stop new agent jobs
```

**It does not stop a job that is already running.** Cancel those separately:

```bash
gh run list --status in_progress
gh run cancel RUN_ID
```

It must be a repository (or organization) variable. GitHub evaluates the condition before the job enters an environment, so an environment variable of the same name has no effect.

The switch is a condition in the workflow files. Anyone who can change those files on a branch that runs can remove it. If you suspect a compromised token, revoke the token as well.

## Repository Secrets

Add these under **Settings > Secrets and variables > Actions**.

| Secret | Used for | Required |
|--------|----------|----------|
| `AGENT_TOKEN` | Pushing branches, opening pull requests, posting comments | Yes |
| `GH_PROJECTS_TOKEN` | Reading and updating the project board (classic token, `project` scope) | For board work |
| `OPENROUTER_API_KEY` | OpenRouter reviews, OpenCode, and Crush | For those agents |

Claude Code uses the subscription login stored on the self-hosted runner, not a repository secret.

### Creating `AGENT_TOKEN`

Prefer a separate GitHub account for agents. If the token belongs to an approver, GitHub cannot distinguish the agent from that person.

1. Go to **Settings > Developer settings > Personal access tokens > Fine-grained tokens** and choose **Generate new token**.
2. Limit it to this one repository and set an expiry, for example 90 days.
3. Grant these repository permissions and nothing else:

   | Permission | Access |
   |------------|--------|
   | Actions | Read |
   | Commit statuses | Read |
   | Contents | Read and write |
   | Issues | Read and write |
   | Pull requests | Read and write |

4. Leave all account permissions unset.

## Protecting `main`

Add a branch ruleset for the default branch that requires a pull request, at least one approval, and your status checks, and that blocks force pushes. This is what keeps an agent from merging its own work.

For a public repository, also require approval for workflow runs from all external contributors, under **Settings > Actions > General**.

## Checking the Setup

```bash
gh variable list
gh secret list
gh workflow run scheduled-agent-work.yml -f agent=claude -f dry-run=true
```

The dry run syncs approved issues to the board, releases stale claims, and lists ready work, but does not run an agent. With `ENABLE_AGENTS` off, its job shows as skipped.

## Troubleshooting

| Symptom | Likely cause |
|---------|--------------|
| Agent jobs are skipped | `ENABLE_AGENTS` is not exactly `true`, or it was set as an environment variable |
| Secret is empty in the job | It was stored in an environment, not in the repository |
| Board query fails | `GH_PROJECTS_TOKEN` is missing or lacks the `project` scope |
| Push or comment is refused | `AGENT_TOKEN` expired or lacks a permission above |

See [AI Agents Security](../agents/security.md) for the approval model and its limits.
