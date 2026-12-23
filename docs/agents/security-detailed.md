# Agent Jobs: Who Authorizes, Where They Run, What Is Pinned

A per-job reference for the agent workflows. The [security model](security.md) explains the rules; this page shows which of them apply to which job.

Every job below starts only when the repository variable `ENABLE_AGENTS` is exactly `true` (see [GitHub Secrets and Variables](../infrastructure/github-environments.md)).

| Job | Starts when | Human approval | Writes | Tied to a commit |
|-----|-------------|----------------|--------|------------------|
| Board worker (`scheduled-agent-work.yml`, `board-agent-worker.yml`) | Twice a day, or manual | `[Approved][Agent]` on the issue, checked before the agent starts | Branch, pull request, claim comments, board fields | No. The issue and its comments are read when the job runs |
| AI reviews (`pr-validation.yml`) | Every non-draft PR push, or a draft labelled `help wanted` | None | Review comments | Reviews the checked-out commit |
| Review response (`agent-review-response`) | After the reviews, on non-draft PRs without the `no-auto-fix` label | None | Commits to the PR branch, comments | No. It works on the branch tip and rebases if the branch moves |
| Failure repair (`agent-failure-handler`) | After a format, lint, or test job fails, under the same conditions | None | Commits to the PR branch, comments | No |
| PR monitor (`pr-review-monitor.yml`) | Hourly, review comments, "changes requested" reviews, or manual | `[Action][Agent]` on the PR | Comments. `[Close]` closes the PR. It never commits or pushes | `[Approved]`: yes, checked before and after the agent runs |
| Issue monitor (`auto-review.yml`) | Manual only | `[Action][Agent]` on the issue | Comments. `[Close]` closes the issue | No |
| Backlog refinement (`backlog-refinement.yml`) | Manual only | The person who starts it | Issue comments | No |
| Codebase analysis (`codebase-analysis.yml`) | Manual only | The person who starts it | New issues, board items | Analyzes the checkout |

"Writes" lists what the workflow does with the agent's result. It is not a permission boundary. Claude runs on the runner host with permission prompts off and a write token in its environment, so an agent that ignores its instructions could use that token directly, including in jobs that are only meant to comment.

## Where Agents Run

| Agent | Command | Location |
|-------|---------|----------|
| Claude | `claude --print --dangerously-skip-permissions` | Always the runner host, as the runner user |
| OpenCode | `opencode run --standalone -m openrouter/<model>` | Host, or the `openrouter-agents` container |
| Crush | `crush run --model openrouter/<model> --small-model openrouter/<model>` | Host, or the `openrouter-agents` container |
| OpenRouter | HTTP API call | Text only, no tools |

The board worker uses the container for OpenCode and Crush only when `use-docker` is true. It is false by default for scheduled and manual runs. The container has no outbound network filter, does not include `git-guard`, and still contains the real `gh` at `/usr/bin/gh`.

The [`hardened-agent`](../infrastructure/wrapper-guard.md#layer-5-hardened-container-ciautomated-agents) image exists, but no workflow runs agents in it.

## Settings That Look Enforced but Are Not

These keys in `.agents.yaml` are not read by any code, so changing them has no effect:

- `security.autonomous_mode`, `require_sandbox`, `max_prompt_length`, `subprocess_timeout`, `memory_limit_mb`
- `enabled_agents`, `agent_priorities`, `rate_limits`
- `automation.*`, including `max_auto_fix_iterations` (the limit of 5 is set in `pr-validation.yml`)

The keys that do take effect are listed under [Configuration](security.md#5-configuration).
