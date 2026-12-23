# Autonomous Mode for AI Agents in CI/CD

Workflow agents run without permission prompts, because nobody is there to answer them. This page lists the commands and what that means for safety.

## Commands

### Claude

```bash
claude --print --dangerously-skip-permissions < prompt.md
```

- `--print`: prints the response and exits
- `--dangerously-skip-permissions`: runs every tool call without asking
- The board worker adds `--output-format json`

### OpenCode

```bash
opencode run --standalone -m openrouter/particle-ai/particle-1 < prompt.md
```

- `run`: non-interactive; the prompt comes from the arguments or stdin
- `-m openrouter/<model>`: OpenRouter model (needs `OPENROUTER_API_KEY`)
- `--standalone`: a private server for this run, so nothing keeps running afterwards

### Crush

```bash
crush run -q --model openrouter/particle-ai/particle-1 \
  --small-model openrouter/particle-ai/particle-1 < prompt.md
```

Pass both model flags: Crush silently replaces a configured model it does not know, and a choice saved in its TUI overrides the config.

## Security Considerations

**Claude is not sandboxed.** It runs directly on the self-hosted runner, as the runner user, because its subscription login lives there. It can do whatever that account can: read its files, use the network, and use the write token in its environment. If the account is in the `docker` group, it is effectively root.

OpenCode and Crush can run in the `openrouter-agents` container when the board worker's `use-docker` input is true. It is false by default for scheduled and manual runs, and the container has no outbound network filter.

What limits an agent instead:

- **Approval** before board work starts
- **Time limits** set by the workflow
- **Wrappers** for `git` and `gh`, which refuse common shortcuts but can be bypassed unless the host is [hardened](../../infrastructure/wrapper-guard.md)
- **Your GitHub settings** on `main`
- **A person** who reads the pull request

No setting turns on a sandbox. `security.autonomous_mode` and `security.require_sandbox` in `.agents.yaml` are not read by any code.

### Recommendations

1. Run the runner on a dedicated machine or VM that holds no other credentials or data
2. Harden the wrappers on that machine
3. Give `AGENT_TOKEN` only the [listed permissions](../security.md#github-token-permissions), from an account that is not an approver
4. Do not use `--dangerously-skip-permissions` on your own workstation

## Troubleshooting

- **Agent hangs**: check that the command uses the non-interactive form above and has a time limit
- **Claude asks to log in**: run `claude login` as the runner user (see [Claude Authentication](../claude-auth.md))
- **OpenCode or Crush not found**: install the CLI on the host, or set `use-docker` to true
