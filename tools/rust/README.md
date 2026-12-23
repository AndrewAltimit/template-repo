# Rust Tools

| Crate | Binary | Purpose |
|-------|--------|---------|
| [`automation-cli`](automation-cli/README.md) | `automation-cli` | CI stages, PR review steps, service launching, runner setup |
| [`board-manager`](board-manager/README.md) | `board-manager` | GitHub Projects v2 board: claims, dependencies, approvals |
| [`code-review-processor`](code-review-processor/README.md) | `code-review-processor` | Turns AgentCore `/code-review` JSON into comments and file changes |
| [`gh-validator`](gh-validator/README.md) | `gh` | Guard in front of the GitHub CLI: masks secrets, checks posted content |
| [`git-guard`](git-guard/README.md) | `git` | Guard in front of git: blocks force pushes, skipped hooks and pushes to protected branches |
| [`github-agents-cli`](github-agents-cli/README.md) | `github-agents` | Issue and PR monitors, AI PR reviews, backlog refinement |
| [`markdown-link-checker`](markdown-link-checker/README.md) | `md-link-checker` | Checks links in Markdown files |
| [`pr-monitor`](pr-monitor/README.md) | `pr-monitor` | Waits for relevant PR comments and reviews, then reports them |
| [`code-parser`](code-parser/README.md) | library | Parses code blocks, edits and patches in AI responses. No crate in this repository uses it yet |
| [`trust-common`](trust-common/README.md) | library | Comment-author trust levels and PR-safe loading of `.agents.yaml` |
| [`wrapper-common`](wrapper-common/README.md) | library | Shared parts of the two guards: finding the real binary, audit log, integrity |

## Install

```bash
./install-all.sh              # build all binaries and install them to ~/.local/bin
./install-all.sh --list
./install-all.sh pr-monitor   # only some
./uninstall-all.sh
```

`gh-validator` and `git-guard` replace `gh` and `git` for everything that finds
them on `PATH`. Read [Wrapper Guard](../../docs/infrastructure/wrapper-guard.md)
before installing them, and for the hardened setup.
