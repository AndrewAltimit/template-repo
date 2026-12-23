# Automation

Infrastructure scripts for CI/CD, agent management, security hardening, and service orchestration. All Python and Rust operations follow the container-first philosophy: everything runs in Docker unless there is a documented exception (e.g., Claude CLI requires host-level authentication).

Most shell scripts in this directory are thin wrappers that delegate to the `automation-cli` Rust binary. Build it once and use it everywhere:

```bash
cargo build --release --manifest-path tools/rust/automation-cli/Cargo.toml
```

## Directory Overview

| Directory | Purpose |
|-----------|---------|
| `ci-cd/` | CI/CD pipeline scripts and agent decision framework |
| `hooks/` | Git hook helpers (pre-commit formatting) |
| `monitoring/` | Issue monitor launchers for GitHub agent workflows |
| `review/` | Gemini CLI setup script ([legacy, not allowed](../docs/agents/agent-matrix.md#legacy-agents-gemini-and-codex-not-allowed)) |
| `scripts/` | Service management wrappers (start, wait, remote) |
| `setup/` | One-time host and runner provisioning |
| `testing/` | MCP server integration tests and video editor test suite |
| `analysis/` | Gaea2 project analysis and schema generation |
| `corporate-proxy/` | Translation proxies for corporate AI services |
| `launchers/` | Cross-platform service launcher scripts |

## ci-cd/

Pipeline scripts invoked by GitHub Actions workflows and local development.

| Script | Description |
|--------|-------------|
| `run-ci.sh` | Thin wrapper; delegates to `automation-cli ci run <stage>` |
| `detect-changes.sh [base]` | Decides which PR and main pipeline jobs a change needs; add new paths here. Try it locally with `detect-changes.sh origin/main` |
| `run-lint-stage.sh` | Thin wrapper; delegates to `automation-cli lint` |
| `build-docker-images.sh` | Build all Docker images in dependency order |
| `build-latex-doc.sh` | Compile LaTeX documents via containerized TeXLive |
| `agent-failure-handler.sh` | Handle agent review failures (`automation-cli review failure`) |
| `agent-review-response.sh` | Process agent review responses (`automation-cli review respond`) |
| `test-auto-review.sh` | Local test harness for auto-review functionality |
| `install-actionlint.sh` | Install actionlint for GitHub Actions workflow validation |
| `cleanup-workspace.sh` | Emergency cleanup of Python cache files with permission issues |
| `cleanup-outputs.sh` | Docker-based cleanup of output directories |
| `fix-outputs-permissions.sh` | Fix permission issues on outputs directory |
| `AGENT_DECISION_RUBRIC.md` | Decision framework for automated review responses |

Common CI commands:

```bash
automation-cli ci run full           # All Python checks
automation-cli ci run format         # Check formatting
automation-cli ci run lint-full      # Full linting (ruff + ty)
automation-cli ci run rust-full      # All Rust checks
automation-cli ci run econ-full      # Economic agents (fmt + clippy + test)
automation-cli ci list               # Show all available stages
```

### Releases

Pushing a `v*` tag, or publishing a GitHub release with a new one, runs
`.github/workflows/release.yml`. It writes the release notes, then builds and
attaches the Rust binaries, the Python wheel and the PDFs. It runs no tests: tag a
commit that has passed Main CI. The run warns if it has not.

- **One build failed:** rerun that job. The other files are already attached.
- **Rebuild a release:** run the workflow by hand with its tag. The build scripts and
  release notes come from the tagged commit, so tags older than them (`v1.26.0` and
  earlier) cannot be rebuilt.
- **Try the builds without releasing:** run it by hand with `dry_run`.

| Script | Builds |
|--------|--------|
| `ci-cd/build-release-binaries.sh` | Linux x64 binaries (cross-compiled on other hosts) |
| `ci-cd/build-all-docs.sh` | Every PDF, into `docs_output/` |

Release notes come from `.github/release-notes.md`. Add new binaries and documents
to the script and to that file.

## hooks/

Git hook helpers installed via `automation/setup/git/`.

| Script | Description |
|--------|-------------|
| `fmt-mcp-servers.sh` | Pre-commit hook that runs `cargo fmt` on all standalone MCP servers (skips `mcp_core_rust`, `mcp_bioforge`, `mcp_code_quality`) |

## monitoring/

Launchers for the GitHub issue monitor agent system. The actual monitor binary lives at `tools/rust/github-agents-cli/`.

| Script | Description |
|--------|-------------|
| `issues/run-issue-monitor-hybrid.sh` | Hybrid mode: Claude on host, OpenCode and Crush in Docker (the script's Gemini CLI check is legacy) |
| `issues/run-containerized-issue-monitor.sh` | Fully containerized mode via `docker compose --profile agents` |

## review/

Legacy PR review setup. Active PR reviews (Claude, OpenRouter) need no setup script here.

| Script | Description |
|--------|-------------|
| `setup-gemini-cli.sh` | Gemini CLI setup ([legacy, not allowed](../docs/agents/agent-matrix.md#legacy-agents-gemini-and-codex-not-allowed); do not run) |

## scripts/

Service management wrappers that delegate to `automation-cli`.

| Script | Description |
|--------|-------------|
| `start-ai-services.sh` | Start AI services (`automation-cli service start`) |
| `remote-ai-services.sh` | Manage remote AI services (`automation-cli service`) |
| `wait-for-it.sh` | Wait for service readiness (`automation-cli wait`) |

## setup/

One-time provisioning scripts organized by concern.

| Subdirectory | Contents |
|-------------|----------|
| `agents/` | `setup-host-for-agents.sh`: prepare host for AI agent execution (Node.js, CLIs, credentials) |
| `docker/` | `init-output-dirs.sh`: pre-create output directories with correct ownership; `set-docker-user.sh`: configure Docker user mapping |
| `git/` | `setup-pre-commit.sh`: deprecated, points to `automation-cli`; `hooks/pre-push`: pre-push hook with PR monitoring reminders |
| `runner/` | GitHub Actions self-hosted runner setup: `setup-runner.sh` (simple), `setup-runner-full.sh` (complete with Docker and MCP), `fix-runner-permissions.sh`, `setup-github-actions-permissions.sh` |
| `security/` | Wrapper guard hardening: `setup-wrapper-guard.sh`, `verify-wrapper-guard.sh`, `uninstall-wrapper-guard.sh` (setgid chain for git-guard and gh-validator) |

## testing/

Integration tests for MCP servers and the video editor.

| File | Description |
|------|-------------|
| `test_all_servers.py` | Smoke test running MCP servers over HTTP |
| `test_mcp_servers_tools.py` | Tool-level integration tests for MCP servers |
| `video_editor/` | Video editor test suite: creation, validation, and example scripts (has its own README) |

## analysis/

Gaea2 terrain engine analysis utilities.

| File | Description |
|------|-------------|
| `analyze_gaea_projects.py` | Analyze real Gaea2 projects to learn patterns and best practices |
| `generate_gaea2_schema.py` | Generate deterministic validation schema from documentation and project analysis |

## corporate-proxy/

Translation proxies that let AI development tools (OpenCode, Crush) work with corporate AI services behind firewalls. Supports mock mode for development and corporate mode for production. Each tool has its own subdirectory with Dockerfiles, configs, and build/run scripts. The `gemini/` proxy is [legacy, not allowed](../docs/agents/agent-matrix.md#legacy-agents-gemini-and-codex-not-allowed).

See [`corporate-proxy/README.md`](corporate-proxy/README.md) for full documentation.

## launchers/

Cross-platform launcher scripts for remote services (AI Toolkit, ComfyUI, Gaea2 MCP). Organized by platform with `unix/` and `windows/` subdirectories.

See [`launchers/README.md`](launchers/README.md) for full documentation.

## Related Documentation

- [CLAUDE.md](../CLAUDE.md): CI/CD command reference and project conventions
- [docs/infrastructure/containerization.md](../docs/infrastructure/containerization.md): Container-first philosophy
- [docs/infrastructure/self-hosted-runner.md](../docs/infrastructure/self-hosted-runner.md): Runner setup guide
- [docs/infrastructure/wrapper-guard.md](../docs/infrastructure/wrapper-guard.md): CLI binary hardening
- [docs/developer/claude-code-hooks.md](../docs/developer/claude-code-hooks.md): Hook system documentation
- [docs/agents/README.md](../docs/agents/README.md): Agent system overview
