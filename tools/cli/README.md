# Agent launchers

Shell scripts that start the coding agents used in this repo.

| Script | What it does |
|--------|--------------|
| `agents/run_claude.sh`, `agents/run_claude.bat` | Start Claude Code, loading Node.js through nvm if `claude` is not on `PATH` |
| `agents/stop_claude.sh` | List your running Claude Code processes and stop them after confirmation (Linux) |
| `agents/run_opencode.sh` | OpenCode through OpenRouter |
| `agents/run_crush.sh` | Crush through OpenRouter |
| `containers/run_opencode_container.sh`, `containers/run_crush_container.sh` | The same two, in the `openrouter-agents` container (short for `--container`) |
| `containers/run_opencode_simple.sh` | OpenCode in a small standalone container; needs only Docker, so it can be copied out along with `lib/common.sh` |

`run_codex*.sh` and `run_gemini*.sh` are legacy, not allowed in this lab, and refuse to start.
See [Legacy agents](../../docs/agents/agent-matrix.md#legacy-agents-gemini-and-codex-not-allowed).

## Usage

Run any script with `--help` for its options. They work from any directory.

```bash
export OPENROUTER_API_KEY='...'     # or put it in .env

# One prompt. Only the reply goes to stdout, so it can be redirected
./tools/cli/agents/run_opencode.sh -q 'Write a Python fibonacci function' > fib.md
./tools/cli/agents/run_opencode.sh -q 'Refactor this' -c existing_code.py
./tools/cli/agents/run_opencode.sh -q 'Add authentication to the API' --plan
./tools/cli/agents/run_crush.sh -c script.py -t javascript

# Interactive
./tools/cli/agents/run_opencode.sh
./tools/cli/agents/run_claude.sh --unattended
```

## Configuration

| Variable | Used by | Default |
|----------|---------|---------|
| `OPENROUTER_API_KEY` | OpenCode, Crush | required |
| `OPENCODE_MODEL` | OpenCode | `particle-ai/particle-1` |
| `OPENCODE_CONFIG_CONTENT` | OpenCode | generated; set it to replace the generated config |
| `CRUSH_MODEL` | Crush, single prompts only | `particle-ai/particle-1` |

The first two and `CRUSH_MODEL` are also read from `.env` (current directory, then the repo root).
Only those names are read: the file is not sourced, so other secrets in it do not reach the agent.

## What the containers can see

- `openrouter-agents`: the whole repo, mounted read-write at `/workspace`. The first run builds
  three images, which takes several minutes.
- `opencode-simple`: the current directory, mounted read-write at `/workspace`.

A file passed with `--context`, `--explain` or `--convert` is sent as part of the prompt, so it
can live outside both mounts.

After changing a pinned CLI version, rebuild the first set yourself; the scripts only build images
that are missing:

```bash
docker compose build mcp-opencode mcp-crush
docker build -f docker/openrouter-agents.Dockerfile -t template-repo-openrouter-agents:latest .
```

See [opencode-maintenance.md](../../docs/integrations/ai-services/opencode-maintenance.md) for the
places a version is pinned.

## Tests

`tests/test_cli_launchers.py` runs the launchers against stub CLIs. It is part of
`automation-cli ci run test`.
