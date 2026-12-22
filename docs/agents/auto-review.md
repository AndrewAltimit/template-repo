# Auto Review Pipeline

`.github/workflows/auto-review.yml` runs the issue monitor, the PR monitor, or both, on demand. It answers `[Action][Agent]` triggers that approvers have already written.

It does **not** review every open item. An issue or pull request without a trigger is skipped, and so is one not updated in the last 24 hours. For automatic reviews of pull requests, see [Automated Reviewers](board-workflow.md#automated-reviewers).

## Usage

Start it from the Actions tab. The repository variable `ENABLE_AGENTS` must be `true`.

| Input | Effect |
|-------|--------|
| `target` | `issues`, `pull-requests`, or `both` |
| `issue_numbers`, `pr_numbers` | Limit the run to these items |
| `agents` | Only decides which agents are set up. The trigger decides which agent answers |
| `review_depth`, `comment_style` | No effect at present |

### Local Testing

```bash
./automation/ci-cd/test-auto-review.sh                 # issues and pull requests
./automation/ci-cd/test-auto-review.sh pull-requests   # pull requests only
```

The script takes the target as its only argument.

## What It Can Do

The monitors post comments, and `[Close]` closes the item. They do not commit or push. See [Supported Actions](security.md#supported-actions).

The run is not technically read-only: Claude runs on the host with permission prompts off and a write token. Setting `REVIEW_ONLY_MODE=true` makes the monitors refuse `[Approved]` requests, but this workflow does not set it.
