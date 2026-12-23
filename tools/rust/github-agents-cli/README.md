# github-agents-cli

> Rust CLI (`github-agents`) for the GitHub AI Agents system: trigger-based
> issue/PR automation, AI PR reviews, backlog refinement, codebase analysis,
> iteration limits and the security primitives behind them.

## Installation

```bash
cd tools/rust/github-agents-cli
cargo build --release          # binary: target/release/github-agents
./install.sh                   # optional: copy to ~/.local/bin
```

Requirements: GitHub CLI (`gh`) installed and authenticated (`GITHUB_TOKEN`
/`GH_TOKEN` or `gh auth login`), `git`, and the agent CLIs you intend to use.
`board-manager` is optional: `pr-review` uses it to add comment context,
`analyze` to add new issues to the project board.

## Agents

| Agent | Backend | Notes |
|-------|---------|-------|
| `claude` | Claude Code CLI (`claude --print`, prompt on stdin) | Default/highest priority. Path override: `CLAUDE_PATH`, model: `CLAUDE_MODEL` |
| `opencode` | OpenCode CLI (`opencode run -m openrouter/<model>`) | Needs `OPENROUTER_API_KEY`; model: `OPENCODE_MODEL` (default `particle-ai/particle-1`) |
| `crush` | Crush CLI (`crush run --model openrouter/<model> --small-model openrouter/<model>`) | Needs `OPENROUTER_API_KEY`; model: `CRUSH_MODEL` (default `particle-ai/particle-1`). Crush's own config is not used, because Crush silently replaces a configured model it does not know. Prompts over 120 KiB are refused |
| `openrouter` | OpenRouter API (text only) | Needs `OPENROUTER_API_KEY`; model: `OPENROUTER_MODEL`; optional `OPENROUTER_MAX_TOKENS` (131072) and `OPENROUTER_REASONING_EFFORT` (`minimal`/`low`/`medium`/`high`, default `medium`; `none`, `off` or `disabled` to omit) |
| `gemini`, `codex` | none | **Disabled by project policy.** Requests fail with exit code 5; in agent lists (`--agents claude,gemini`) they are skipped with a warning |

The model variables apply to the monitors, `refinement-monitor` and
`analyze`. `pr-review` takes its model from the profile (built-in defaults:
`claude-opus-5-6`, `particle-ai/particle-1`).

**There is no sandbox.** Agents run as the calling user with permission
prompts off. What Claude may use depends on the command:

| Work | Claude's tools |
|------|----------------|
| `[Approved]` | all of them |
| `pr-review`, `[Review]`, `[Debug]`, `analyze` | `--tools Bash,Read,Grep,Glob --strict-mcp-config`: commands and file reads to validate findings, no edit tools, no MCP servers. `Bash` can still write files, so this is not a security boundary |
| `refinement-monitor` | `--tools Read,Grep,Glob --strict-mcp-config`: no commands, because it reads issues by strangers that nobody approved. It can still read any file the user can, and its answer is posted |

OpenCode and Crush are never restricted, whatever the command. See
[`docs/agents/security.md`](../../../docs/agents/security.md).

An explicitly requested agent (`[Approved][Crush]`, `--agent crush`) is never
silently replaced by another one: if it is unknown, disabled or not installed
the request fails with a clear message.

## Commands

Global flag: `-v, --verbose` (debug logging). Logs always go to stderr, so
`--format json` output on stdout is machine-readable.

### `issue-monitor` / `pr-monitor`

```bash
github-agents issue-monitor [--continuous] [--interval 300]
github-agents pr-monitor    [--continuous] [--interval 300]
```

Scans open issues/PRs updated in the last 24 hours for trigger comments from
allow-listed users and acts on them once. Triggers are read from the issue or
PR body and its conversation comments, not from review bodies or inline review
comments. Results are posted as comments; the monitors never push, though an
`[Approved]` agent has the tools and the token to do so itself.

| Trigger | Issue | PR |
|---------|-------|----|
| `[Approved][Agent]` | Agent proposes an implementation | Agent proposes fixes for review feedback (commit-pinned, see below) |
| `[Review][Agent]` | Agent reviews the issue | Agent reviews the diff |
| `[Debug][Agent]` | Root-cause analysis | Defect analysis of the diff |
| `[Summarize]` | Deterministic summary | Deterministic summary |
| `[Close]` | Closes the issue | Closes the PR |

`[Agent]` is optional; without it the highest-priority available agent is used.

Environment: `GITHUB_REPOSITORY` (required), `AGENTS_CONFIG_PATH` (default
`.agents.yaml`), `TARGET_ISSUE_NUMBERS` / `TARGET_PR_NUMBERS` (comma-separated
filters, empty = all; anything that is not a number is an error),
`REVIEW_ONLY_MODE=true` (refuse `[Approved]`), `AGENT_TIMEOUT_SECS` (default
600, also used by `refinement-monitor` and `analyze`). A run in which some
items could not be processed handles the rest, then exits with code 1.

### `refinement-monitor`

```bash
github-agents refinement-monitor [--agents claude] [--max-issues 5] [--max-comments 2] \
    [--min-age-days 3] [--dry-run] [--format text|json]
```

Each agent reviews open issues aged `min-age-days`..365 days from its own
perspective (architecture, maintainability, implementation, quality/security)
and posts only novel insights, with a 14-day per-agent cooldown. Issues labeled
`blocked`, `wontfix` or `in-progress` are skipped. JSON output is an array of
`{issue_number, issue_title, insights_added, insights_skipped, agents_reviewed,
actions_taken, error}`; `error` lists agents that failed. If errors left every
issue unreviewed the command exits with code 1. Needs `GITHUB_REPOSITORY`.

### `pr-review`

```bash
github-agents pr-review <PR> [--agent claude|openrouter|opencode|crush] [--profile NAME] \
    [--full] [--dry-run] [--format text|json] [--output-file PATH] \
    [--editor] [--editor-agent claude]
```

Reviews the PR diff (`origin/<base>...HEAD`, so run it from a checkout of the
PR head). A `--profile` from `review-profiles.yaml` selects agent, model and
focus (and overrides `--agent`). Incremental reviews resume from the last
review marker of the same agent and profile posted by a trusted account (bots,
`agent_admins`, `trusted_sources`); `--full` ignores it. Text mode prints
`Review posted to PR #N`; dry runs print a preview; JSON prints `{pr_number,
review, dry_run}`. Other settings come from `pr_review` in `.agents.yaml`.

The log does not contain the review. `--output-file` saves the comment as
posted (in a dry run, as it would be), including the
`<!-- NAME-review-marker:commit:SHA -->` marker, for tools such as
`automation-cli review respond`. Secrets are masked as `gh-validator` does it:
by `.secrets.yaml` if there is one, else by the built-in patterns only. The file
is emptied at the start, so after a failed run it is empty, not out of date.

What keeps a partial or failed review from looking clean:

- An empty diff, an empty answer or a failed agent call is an error, and
  nothing is posted.
- Only the first 400 KB of a diff are reviewed, and an answer can hit the
  output limit. The posted comment says so in both cases, and later
  incremental reviews do not resume from it.
- Reviews over the word threshold are condensed, and `--editor` tidies the
  format. If either pass drops a severity level, the original is posted.
- References to files or lines that do not exist are marked `[UNVERIFIED]`.

Transient agent/API outages surface as `service unavailable (transient)` in
the error message so workflows can skip gracefully. The final `Error: ` line of
the log always holds the whole message.

Timeouts per call: Claude and OpenRouter 15 minutes, OpenCode 10, Crush 5.

### `iteration-check`

```bash
github-agents iteration-check --pr N --agent-type review-fix|failure-fix \
    [--max-iterations 5] [--format text|json|github-actions] [--config .agents.yaml]
```

Counts `<!-- agent-metadata:type=TYPE:iteration=N -->` markers (limit-reached
notices excluded). Each `[CONTINUE]` from an agent admin extends the limit by
`--max-iterations`. `github-actions` format appends the results to
`$GITHUB_OUTPUT`. Requires `GITHUB_REPOSITORY`.

### `analyze`

```bash
github-agents analyze [--agents claude] [--include-paths "**/*.py,**/*.rs,..."] \
    [--exclude-paths "**/tests/**,..."] [--categories security,performance,quality,tech_debt] \
    [--min-priority P2] [--max-issues 5] [--dry-run] [--format text|json]
```

Agents are given the first 20 matching files in path order (up to 3 KB each,
50 KB in total), so narrow `--include-paths` to the area you want examined.
Findings are deduplicated by fingerprint against the last 30 days of
`agentic-analysis` issues and filed (with labels and a project-board entry via
`board-manager`). JSON output: `{findings, count, created, skipped, dry_run,
results}`. If no agent returns a usable answer the command fails; it does not
report zero findings.

### `security`

```bash
github-agents security [--config .agents.yaml] [--format text|json] <command>
  check-user --username NAME             # exit 8 if not allow-listed
  check-action --action issue_approved   # exit 8 if not allowed
  validate-pr-commit --pr N --expected-sha SHA [--repo owner/repo]   # exit 8 on mismatch
  parse-trigger --comment "TEXT"         # prints action/agent (or "No trigger found")
```

## Security Model

- **Allow-list**: `security.agent_admins` in `.agents.yaml`, plus
  `AI_AGENT_ALLOWED_USERS` (comma-separated) and the repository owner.
  `AI_AGENT_DEFAULT_ADMIN` overrides the built-in default admin when no config
  exists. Bot accounts are never authorized. A config file that exists but is
  invalid is a hard error for the monitors (fail secure).
- **Trigger parsing**: triggers inside code spans/blocks, blockquotes and HTML
  comments are ignored, as is anything in comments generated by this tool.
  Only the latest authorized trigger counts, and each is acted on once (a
  monitor reply marks it handled).
- **Prompt-injection hardening**: model output and quoted titles are
  neutralized before posting (`[Approved]` becomes `\[Approved\]`, `<!--`
  becomes `<\!--`), so an agent cannot approve its own work or forge a hidden
  marker, even when it posts with a maintainer token. Prompts label PR/issue
  content as untrusted. This lowers the risk; it does not remove it.
- **Commit pinning for PR approvals**: the head commit must not be newer than
  the approval, must be unchanged when the agent starts, and must be unchanged
  when it finishes, otherwise the output is discarded and re-approval is
  requested. (Commit dates are client-supplied; the before/after SHA checks are
  authoritative.)
- **No leftover processes**: on timeout, Ctrl+C or SIGTERM an agent's whole
  process group is killed (Unix). A second signal exits at once.
- **Kill switch**: `ENABLE_AGENTS` is checked by the workflows, not by this
  binary. Local runs ignore it.
- **Trusted configuration in PR runs**: in workflows triggered by pull request
  events, `.agents.yaml`, `review-profiles.yaml` and `README.md`/`CLAUDE.md`
  context are taken from the base branch when the PR modifies them. No review
  loads `.mcp.json`.

## Exit Codes

| Code | Meaning |
|------|---------|
| 0 | Success |
| 1 | General error (configuration, I/O, API, `pr-review` agent failure or timeout, monitor run with failed items) |
| 2 | GitHub CLI not found or not authenticated |
| 5 | Agent not available (unknown, disabled by policy, or not installed) |
| 6 | Agent execution failed (includes transient outages) |
| 7 | Agent timed out |
| 8 | Security check failed / denied |
| 130 | Interrupted (Ctrl+C) |

## Development

```bash
# From the repository root (container-first)
MSYS_NO_PATHCONV=1 docker compose --profile ci run --rm -w /app/tools/rust/github-agents-cli \
  rust-ci bash -c "cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test"
```

`tests/fakes.rs` runs the binary against fake `gh`, `claude` and `crush` scripts (Linux
only); no test needs a network, a token or a real agent.

For simple PR comment watching without automation, use the separate
`pr-monitor` tool (`tools/rust/pr-monitor`).

## License

Part of the template-repo project. See repository LICENSE file.
