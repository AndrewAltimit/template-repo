# Board-Centric Agent Workflow

How an issue becomes a merged pull request: what a person decides, what agents do, and what each step checks.

> **PDF Version**: Build from [Agentic_Workflow_Handout.tex](Agentic_Workflow_Handout.tex) using `pdflatex` for a printable two-page handout. Where it differs from this page, this page is current.

## Overview

A person decides twice: which issue an agent may work on, and which pull request gets merged. Agents do the work in between.

```
Issue written
     |
Approved by a person        [Approved][Claude] on the issue
     |
Added to the board          automatically, if it is not there yet
     |
Claimed by a worker         twice a day; status: In Progress
     |
Agent writes the change     branch agent/claude/issue-42
     |
Pull request opened
     |
AI reviews  <-----------+   advisory
     |                  |
Agent answers reviews --+   pushes fixes: back to AI reviews, up to 5 rounds
     |                  |
Lint, tests, builds ----+   on failure, an agent pushes a repair: back to AI reviews, up to 5 rounds
     |
Merged by a person
```

Every push restarts the whole pipeline, reviews included. A repair for a failed check is therefore reviewed like any other change.

Every agent job requires the repository variable `ENABLE_AGENTS` to equal `true`. Setting it to anything else stops new jobs, including the scheduled board worker, but not jobs already running. See [GitHub Secrets and Variables](../infrastructure/github-environments.md).

The rules and their limits are in the [Security Model](security.md).

### Where Agents Run

The workflow does not depend on where the agent process runs. There are two common choices:

| | On the pipeline runner | On separate infrastructure |
|---|---|---|
| **How** | The agent is a process on the machine that runs the pipeline | The pipeline calls a hosted agent, such as Amazon Bedrock AgentCore from a GitHub Action |
| **What it can reach** | Whatever the runner can: files, network, and any credentials left there | Only what its own role and network grant. Runner credentials stay out of reach unless passed in |
| **Cost** | Nothing extra to set up or pay for | Another service to deploy, secure, and pay for |
| **Suits** | A solo developer who accepts the risk | Organizations, and any runner that holds deploy rights or secrets |

This repository runs Claude on the self-hosted runner. Organizations adopting the workflow should consider the second option: it limits the damage if an agent is misled or is given access by accident. It helps only if the agent's role is narrow, so do not hand it the runner's tokens or a broad cloud role.

The optional review in `agentcore-code-review.yml` is an example of a pipeline job calling an AgentCore endpoint.

## Stage 1: Issue Refinement

**Workflow**: `backlog-refinement.yml`
**Schedule**: Manual only (the schedule is commented out)

This optional step asks agents to comment on open issues:

- **Claude**: architecture
- **OpenCode**: maintainability
- **Crush**: implementation

### How It Works

1. The workflow selects issues between the minimum age (default 3 days) and 365 days
2. Each selected agent reads the issue and its comments
3. An agent comments only if it has something to add
4. The same agent does not comment on the same issue again for 14 days

### Configuration

```yaml
# .github/workflows/backlog-refinement.yml inputs
agents: 'claude'             # Which agents to use
max-issues: 5                # Issues per run
max-comments: 2              # Comments per issue
min-age-days: 3              # Minimum issue age
dry-run: true                # Preview without posting
```

The `enable-issue-management` input has no effect. Agents only comment; they do not close, retitle, or label issues.

---

## Stage 2: Add to Board

Adding an issue by hand is optional. Before each run, the board worker finds open issues with a valid `[Approved][Agent]` trigger and adds any that are missing from the board. **Approval alone is therefore enough to start work.**

Add an issue yourself when you want to set its priority or dependencies first.

### Board Configuration

The board is configured in `ai-agents-board.yml`: project number and owner, field names, enabled agents, excluded labels, and claim timeouts.

| Field | Values |
|-------|--------|
| Status | Todo, In Progress, Blocked, Done, Abandoned |
| Priority | Critical, High, Medium, Low |
| Agent | The agent assigned to the issue |
| Type, Estimated Size | Descriptive |
| Blocked By, Discovered From | Issue relationships |

### What Makes an Issue "Ready"

An issue is considered ready for agent work when:

- Issue is open and status is "Todo"
- Unassigned, or assigned to the requesting agent
- Has no excluded label (`work_queue.exclude_labels`)
- Every blocker is closed or `Done`/`Abandoned` (blockers not on the board count as unresolved)
- Not currently claimed by another agent
- Has an `[Approved][Agent]` trigger naming the requesting agent from an allowed approver (the workflows query with `board-manager ready --agent <agent> --approved-only`; see [Who Can Approve](#who-can-approve))

### Dependencies

Blocking relationships live in the board's `Blocked By` field and are managed with `board-manager`:

```bash
board-manager block 123 --blocker 120     # #120 blocks #123
board-manager unblock 123 --blocker 120   # remove it again (clears the field when empty)
board-manager deps 123                    # alias: graph
```

`deps` shows the dependency graph of an issue: its blockers (and any that are missing from the board), the issues it blocks, its parent and children (`discover-from ISSUE --parent PARENT`), and whether it is ready.

---

## Stage 3: Approval

**Action**: Comment with trigger keyword
**Who**: Users in `agent_admins` list (`.agents.yaml`)

To authorize an agent to work on an issue:

```
[Approved][Claude]
```

The trigger must name the agent. A bare `[Approved]` does not approve an issue for board work, because the workflows only pick up issues whose trigger names the agent they run as.

Other keywords (`[Review]`, `[Summarize]`, `[Debug]`, `[Close]`) do not approve board work. What they do elsewhere is listed under [Supported Actions](security.md#supported-actions).

### Agent Selection Priority

A worker runs as one agent, chosen by the workflow input (`claude` by default, and always on the schedule). It picks up issues whose trigger names that agent. If the board's Agent field is set, it must match as well.

An issue approved for OpenCode or Crush waits until someone starts the worker with that agent.

### Who Can Approve

Only an `[Approved][Agent]` trigger (case-insensitive) in the issue body or a comment approves an issue, and only when written by the project owner, the repository owner, or a user in `.agents.yaml` `security.agent_admins`:

```yaml
security:
  agent_admins:
    - AndrewAltimit  # Only humans who can trigger agent actions
```

- `trusted_sources` cannot approve
- Other keywords (`[Review]`, `[Close]`, `[Summarize]`, `[Debug]`) are not approvals
- When an agent is given (`ready --agent A --approved-only`, `check-approval --agent A`, `find-approved --agent A`), the trigger must name that agent. Workflow and board names are equivalent: `[Approved][Claude]` and `[Approved][Claude Code]` both approve for `claude`
- `find-approved` verifies each search hit against these rules and drops unverified ones (`--unverified` returns raw hits)

An approval covers the issue as it is **when the agent runs**. Later edits to the issue, and new comments by anyone, reach the agent too. Approvals do not expire.

```bash
board-manager --format json check-approval 123 --agent claude   # {approved, issue, approver}
```

---

## Stage 4: PR Creation

**Workflow**: `scheduled-agent-work.yml` → `board-agent-worker.yml`
**Schedule**: Every 12 hours (6 AM / 6 PM UTC)

### How It Works

1. Cleanup: stale claims are released (see below)
2. Approved issues missing from the board are added
3. The workflow picks ready work: one issue per scheduled run
4. The approval is checked again
5. The worker claims the issue and sets its status to `In Progress`
6. It creates the branch `agent/<agent>/issue-<number>` from the latest `main`
7. The agent works on the issue, with a time limit of 30 minutes on the schedule
8. The workflow commits, pushes, opens the pull request, and releases the claim

The agent receives the issue and all its comments, grouped by how much each author is trusted. Claude runs directly on the runner host with permission prompts off.

The workflow does not run lint or tests before opening the pull request. The prompt asks the agent to, and the pull request pipeline checks it afterwards.

### Claim Management

Claims prevent multiple agents from working on the same issue. They are structured issue comments (`[Agent Claim]`, `[Claim Renewal]`, `[Agent Release]`), and the active claim is rebuilt by replaying the newest 2000 comments in order:

- When two agents claim concurrently, the first comment wins; `claim` re-reads after posting and reports `lost_race` instead of proceeding
- Claims expire after `work_claims.timeout` seconds without renewal (`ai-agents-board.yml`, default 86400)
- Agents can renew claims for long-running work (`renew ISSUE --agent A --session S`)
- `release ISSUE --agent A --reason R`: `completed` (default) and `pr_created` keep the status, `blocked` sets `Blocked`, `abandoned`/`error` set `Abandoned`
- A failed run therefore ends as `Abandoned` and is **not retried**. Set the status back to `Todo` to try again

**Who can claim**: only claim, renewal and release comments written by a user in `security.agent_admins` or `security.trusted_sources` of `.agents.yaml` count (case-insensitive; GitHub App authors such as the Actions bot match their `name[bot]` entry, e.g. `github-actions[bot]`). Look-alike comments from anyone else are ignored, so they cannot squat on, renew or release a claim. If `.agents.yaml` cannot be loaded, only comments by the repository owner count (fail closed). This applies to `claim`, `renew`, `janitor` and every other command that reads claims.

#### Stale Claim Cleanup (`janitor`)

```bash
board-manager --format json janitor [--agent AGENT] [--threshold HOURS] [--reset-status STATUS] [--dry-run]
```

For open `In Progress` issues, `janitor` releases claims with no activity for `HOURS` (default: `work_claims.timeout`) and resets the status (default `Todo`). Issues in progress without any claim comment are reported, not touched. `--dry-run` reports what would be cleaned without changing anything. JSON output: `{dry_run, threshold_hours, reset_status, inspected, cleaned_count, stale[], unclaimed_in_progress[], failed[]}`.

`board-agent-worker.yml` and the `board-agent-work` action run `janitor --agent <agent> --threshold <stale-claim-threshold>` (default 2 hours) before querying for ready work and report `cleaned_count` as the `stale-claims-cleaned` output. A janitor failure is logged as a warning and never blocks picking up new work.

### PR Format

The agent writes the title and description. The workflow adds `Closes #<number>` and opens the pull request against `main`, ready for review. If the agent writes no description, a short default is used.

---

## Stage 5: AI + Human Feedback Loop

`pr-validation.yml` runs reviews and checks on the pull request, and may push fixes to it. This loop starts by itself and needs no further approval.

### Automated Reviewers

Three reviews run in parallel on every non-draft PR, and on drafts labelled `help wanted`:

| Reviewer | Profile (`review-profiles.yaml`) | Focus |
|----------|----------------------------------|-------|
| Claude | `security` | Security vulnerabilities, trust boundaries |
| Claude | `quality` | Correctness, code quality, project standards |
| OpenRouter (`particle-ai/particle-1`) | `openrouter-general` | General second opinion |

An optional AgentCore review runs when the `agentcore-review` label is applied. GitHub Copilot may add suggestions in the PR UI. Reviews are advisory: they do not fail the pipeline. Gemini and Codex are [legacy / not allowed](agent-matrix.md#legacy-agents-gemini-and-codex-not-allowed) and take no part in review.

### 5a. Inline Agent Review Response

**Job**: `agent-review-response` in `pr-validation.yml`
**Runs**: after the three reviews, on non-draft PRs without the `no-auto-fix` label

1. Claude receives the reviews and the PR comments, grouped by trust. Maintainer comments are marked as authoritative
2. It edits files on the branch, on the runner host with permission prompts off
3. The formatter and basic lint run
4. Changes to tracked files are committed. New files are not included
5. A comment lists what was fixed, ignored, or left to a person
6. The commit is pushed, which starts the pipeline again

The job works on the current branch tip, not on a pinned commit. If the branch moves in the meantime, it rebases and pushes on top.

### 5b. CI Failure Handler

**Job**: `agent-failure-handler` in `pr-validation.yml`
**Runs**: when the format check, basic or full lint, Python tests, sleeper-agents tests, or dashboard tests fail, under the same label and draft conditions

It runs the formatters first, then asks Claude to fix what remains, commits, and pushes. The push starts the pipeline again from the AI reviews, so the repair is reviewed too.

The pattern suits any failure an agent can read a log for. In this repository only the jobs listed above start it. Failures elsewhere, such as Rust tests, Docker builds, config validation, or documentation builds, wait for a person.

This includes **failing tests**. An agent can make a test pass by changing the test, so read test changes in the final diff carefully.

### 5c. Human Comments

Comments on an open pull request reach the agent in two ways:

- **With the next review round**: the review-response job reads PR comments whenever it runs. A comment alone does not start it
- **With a trigger**: an approver writes `[Approved][Claude]` or `[Review][Claude]` on the PR. `pr-review-monitor.yml` runs the agent and posts its answer **as a comment**. It does not commit or push

The monitor runs hourly, on inline review comments, and on "changes requested" reviews. It ignores comments and reviews without a trigger. An `[Approved]` answer is discarded if the branch changes while the agent works.

### Loop Prevention

| Mechanism | Description |
|-----------|-------------|
| **Iteration limit** | 5 for review response and 5 for failure repair, counted from markers in PR comments. A human push does not reset the count |
| **`[CONTINUE]`** | A comment by an agent admin allows 5 more review-response rounds. It does not currently extend failure repair |
| **`no-auto-fix` label** | Turns off both jobs for the PR |
| **No changes, no push** | If the agent changes nothing, nothing is pushed and the loop ends |

---

## Stage 6: Merge

**Action**: Manual
**Who**: Repository maintainer

No workflow merges a pull request.

1. Read the diff, the reviews, the agent's account of what it skipped, and the check results
2. Merge (squash recommended for a clean history)
3. The issue closes through the `Closes #N` reference

Whether a failed check or a missing approval blocks the merge is a GitHub setting. Require both on `main`; see [Protecting main](../infrastructure/github-environments.md#protecting-main).

No workflow sets the board status to `Done`. Use GitHub Projects' built-in automation for closed issues, or set it by hand.

---

## Workflow Files Reference

| Workflow | Purpose | Trigger |
|----------|---------|---------|
| `backlog-refinement.yml` | AI insights on issues | Manual |
| `scheduled-agent-work.yml` | Process board work | Every 12 hours |
| `board-agent-worker.yml` | Reusable agent executor | Called by above, or manual |
| `pr-validation.yml` | AI reviews, checks, automatic fixes | PR events |
| `pr-review-monitor.yml` | Answer triggers on PRs with comments | Hourly + review events |

---

## Configuration Files

| File | Purpose |
|------|---------|
| `.agents.yaml` | Approver and trusted-source lists |
| `ai-agents-board.yml` | Board fields, enabled agents, claim timeouts |
| `CLAUDE.md` | Instructions for Claude |
| `review-profiles.yaml` | Review profiles (security, quality, openrouter-general) |

---

## Security Model

What holds in this workflow:

1. **Approval first**: the board worker starts an agent only on an issue with a valid `[Approved][Agent]` trigger
2. **Trusted claims**: only claim comments from `agent_admins`/`trusted_sources` count
3. **No automatic merge**: work stops at a pull request

What does not:

- Approval is not tied to the issue text
- The fix loop on pull requests needs no approval and is not tied to a commit
- Claude is not sandboxed

See [Known Limits](security.md#known-limits) for the full list.

---

## Example: Full Lifecycle

```text
Issue #42: "Add rate limiting to API"

The maintainer reads the issue and comments: [Approved][Claude]

6 PM UTC, scheduled-agent-work.yml:
  adds #42 to the board, checks the approval, claims the issue
  Claude works on branch agent/claude/issue-42
  the workflow opens PR #43 with "Closes #42"

pr-validation.yml on PR #43:
  Claude and OpenRouter review; one asks for a health check bypass
  the review-response job adds it and pushes
  the reviews run again, and the tests pass

The maintainer reads the diff and merges. Issue #42 closes.
```

---

## Troubleshooting

### Issue Not Being Picked Up

1. Check that `ENABLE_AGENTS` is exactly `true` as a repository variable (`gh variable list`). Otherwise the jobs show as skipped
2. Check the approval (`board-manager check-approval ISSUE --agent AGENT`). The trigger must name the agent the worker runs as
3. Check that the status is `Todo`. A failed run leaves the issue as `Abandoned`
4. Check for blocking issues (`board-manager deps ISSUE`)
5. Check for a stale claim by another agent (`board-manager janitor --dry-run`)
6. On a retry, delete the old remote branch `agent/<agent>/issue-<number>` first, or the push can fail
7. Review the `scheduled-agent-work.yml` logs

### Agent Not Responding to Feedback

- **Automatic response**: check that the PR is not a draft, has no `no-auto-fix` label, and has not reached 5 rounds
- **Trigger on a PR**: check that an approver wrote `[Action][Agent]` outside quotes and code, and look at the `pr-review-monitor.yml` runs
- Check Claude's login on the runner, or `OPENROUTER_API_KEY` for the other agents

### PR Stuck in Draft

No workflow changes the draft state. Mark the PR as ready for review yourself. That starts the pipeline, including the AI reviews.

---

## Related Documentation

- [Security Model](security.md) - Detailed security documentation
- [Agent Matrix](agent-matrix.md) - Agent capabilities comparison
- [PR Monitoring](pr-monitoring.md) - PR feedback handling
- [Human Training](human-training.md) - AI safety guide
