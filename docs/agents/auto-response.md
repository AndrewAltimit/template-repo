# Review Auto-Response

This document describes how agents respond automatically to AI code review feedback on pull requests.

> Earlier versions of this page described a Gemini-specific auto-response mode (Gemini review detection, `DISABLE_GEMINI_AUTO_RESPONSE`, `ai-agent-gemini-response` markers). Gemini is legacy and not allowed in the lab; see [Legacy agents](agent-matrix.md#legacy-agents-gemini-and-codex-not-allowed). The current flow is below.

## Current Flow

The `agent-review-response` job in `.github/workflows/pr-validation.yml` runs after the three AI reviews finish:

1. **Claude security review** (`security` profile in `review-profiles.yaml`)
2. **Claude quality review** (`quality` profile)
3. **OpenRouter general review** (`openrouter-general` profile, `particle-ai/particle-1`)

The job calls `automation/ci-cd/agent-review-response.sh`, a thin wrapper around `automation-cli review respond`. That command:

- Feeds the posted reviews and the PR comments to Claude, the comments grouped by trust (admin, trusted, and the last few community comments). Agent-written comments never count as admin
- Names any review that is not available (outage, rate limit, failure, no changes) in the prompt and in its PR comment, instead of treating it as a review without findings
- Verifies Claude actually edited files
- Runs a lint-fix pass
- Commits changes to tracked files and pushes, rebasing if the branch moved

Claude runs on the runner host with permission prompts off. The job needs no approval and is not pinned to a commit. For approval tied to a commit, see [Commit-Level Validation](security.md#1-commit-level-validation-for-pull-requests); that route posts a comment and does not push.

A second job, `agent-failure-handler`, does the same for failed formatting, lint, and tests.

## When It Runs

The job is skipped unless all of these hold:

- The event is a `pull_request` and the PR is not a draft
- The repository variable `ENABLE_AGENTS` is `'true'`
- The PR does not carry the `no-auto-fix` label

Iterations are tracked per PR by `.github/actions/agent-iteration-check` (default limit 5). Agent admins can add 5 more with `[CONTINUE]` in a PR comment. This does not currently extend `agent-failure-handler`.

## Disabling Auto-Response

- **Per PR**: add the `no-auto-fix` label.
- **Globally**: set the repository variable `ENABLE_AGENTS` to anything other than `'true'`. This also stops the board worker and all other agent jobs, but not jobs already running.

## Related

- [PR Monitoring](pr-monitoring.md)
- [Auto Review](auto-review.md)
- [Security Model](security.md)
