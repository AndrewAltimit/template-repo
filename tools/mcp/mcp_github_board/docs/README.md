# GitHub Board MCP Server: Usage Guide

How agents should use the board tools, and how to troubleshoot the server.
Installation, tools, parameters, flags and response format are in the crate
[README](../README.md).

## Agent workflow

1. **Find work**: `query_ready_work` with your `agent_name`. Add
   `approved_only: true` when you may only work on issues an admin approved
   with `[Approved][Agent]`.
2. **Claim**: `claim_work` with a `session_id` you keep for the whole task.
   If the result is an error with `claimed_by`, another session holds the issue:
   pick another one. Do not retry the same issue in a loop.
3. **Mark progress**: `claim_work` already sets `In Progress`. Use
   `update_status` for other transitions.
4. **Long tasks**: call `renew_claim` with the same `agent_name` and
   `session_id` well before the board's claim timeout (24h by default; see
   `get_board_config`). A renewal error means your claim is gone; claim again
   before continuing.
5. **Record findings**: file new issues, then `add_to_board`,
   `mark_discovered_from` (child -> parent) and `add_blocker` where needed.
   Use `get_dependency_graph` to see why an issue is not ready.
6. **Finish**: `release_work` with `pr_created` (PR opened, status unchanged),
   `completed`, `blocked` (sets Blocked), or `abandoned` / `error` (sets
   Abandoned).

Maintenance: `release_stale_claims` (dry run by default) lists claims with no
activity past the threshold; run it with `dry_run: false` to release them and
reset the status. An error with `result.failed` means those issues could not be
processed; the others were.

## Troubleshooting

Run `board_status` first. It does not call GitHub and reports whether
board-manager was found, its version, the timeout, and which token variables
are set.

| Symptom | Cause / fix |
|---------|-------------|
| `error_kind: board_manager_not_found` | Build and install board-manager, put it on PATH, or pass `--board-manager` / `BOARD_MANAGER_PATH`. The message lists every path searched. |
| `Authentication failed: GitHub token required` | Set `GITHUB_PROJECTS_TOKEN` (preferred) or `GITHUB_TOKEN` / `GH_TOKEN`. In Docker, make sure the variable is passed through by `docker-compose.yml` / `.mcp.json`. |
| `Configuration error: ...` | No board config found. Run from the repo root (where `ai-agents-board.yml` lives), pass `--board-config`, or set `BOARD_CONFIG_PATH`. |
| `Issue #N is not on the project board` | Add it with `add_to_board`. |
| `GraphQL error: ...` on a read | GitHub returned incomplete data. board-manager refuses to guess, because missing comments could hide a live claim. Try again later. |
| `error_kind: timeout` | GitHub rate limiting or network trouble. Raise `--timeout-secs`. A timed-out write may still have been applied; check with `get_issue_details` before retrying. |
| `Field '...' not found on project` | The board is missing a field named in `fields.*` of `ai-agents-board.yml`. |

Enable debug logs with `--log-level debug` (or `RUST_LOG=debug`); every
board-manager invocation is logged to stderr.

## Related documentation

- [Crate README (reference)](../README.md)
- [board-manager CLI](../../../rust/board-manager/README.md)
- [Board workflow](../../../../docs/agents/board-workflow.md)
- [MCP Core Rust](../../mcp_core_rust/README.md)
