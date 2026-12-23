# trust-common

> Decides how much an agent may trust a GitHub login, from the `security`
> section of `.agents.yaml`, and reads such config files without letting a
> pull request change its own rules.

Library crate used by [automation-cli](../automation-cli/README.md),
[board-manager](../board-manager/README.md) and
[github-agents-cli](../github-agents-cli/README.md).

## Trust levels

```yaml
security:
  agent_admins: [AndrewAltimit]             # may direct agents
  trusted_sources: ["github-actions[bot]"]  # vetted automation
```

| Level | Who |
|-------|-----|
| `Admin` | listed in `agent_admins` (wins if listed in both) |
| `Trusted` | listed in `trusted_sources` |
| `Community` | everyone else, including empty and unknown logins |

- Logins match exactly after trimming and ASCII lowercasing. There are no
  wildcards, `github-actions` is not `github-actions[bot]`, and Unicode
  look-alikes are not folded into ASCII.
- Each list must be a YAML sequence of strings. A scalar, a mapping or a
  non-string item is a parse error; a missing or `null` list is empty.
- Use `TrustPolicy::comment_level(login, body)` for comments. Agents post with
  a maintainer's token, so a comment carrying an agent marker
  (`<!-- agent-metadata:`, `<!-- github-agents:`), a Claude Code footer
  (`Written by Claude Code`, `Generated with [Claude Code]`) or starting with
  `[AI Agent]` is `Trusted` at most. `level(login)` classifies the login alone.
- The crate classifies the login string it is given. Callers must take it
  from the GitHub API, never from comment text.

## Loading

```rust
use trust_common::{Fallback, TrustConfig, TrustLevel, find_config_file};

let path = find_config_file(&std::env::current_dir()?).ok_or("no .agents.yaml")?;
let config = TrustConfig::load(&path, Fallback::Error, &mut |m| eprintln!("{m}"))?;
if config.policy().level(author) == TrustLevel::Admin {
    // may direct the agent
}
```

`Fallback` makes the behaviour for an unusable file explicit:

| Variant | File missing | Unreadable or invalid | No admins listed |
|---------|--------------|-----------------------|------------------|
| `Error` | error | error | accepted, nobody is admin |
| `EmptyIfMissing` | empty lists | error | accepted, nobody is admin |
| `BuiltinDefaults` | built-in lists | built-in lists, with a warning | built-in lists, with a warning |

The built-in lists are `AndrewAltimit` (admin) and `github-actions[bot]`
(trusted). A fork that uses `BuiltinDefaults` should change them in
`src/config.rs`.

## PR-safe reads (`source`)

A pull request workflow checks out the PR's files, so the PR could add its
author to `agent_admins`. `source::read_trusted_file` (used by
`TrustConfig::load`) therefore compares the file with `origin/<base>`:

| Situation | Content used |
|-----------|--------------|
| Not a PR run, or the PR does not change the file | working tree |
| The PR changes the file | base branch |
| The PR adds the file | none (`NotFound`, so the `Fallback` applies) |
| No merge base (shallow clone) | base branch |
| `origin/<base>` or the file on it is not readable, and no comparison is possible | **working tree, with a warning** |

The base branch comes from `GITHUB_BASE_REF`, or from
`pull_request.base.ref` in the file at `GITHUB_EVENT_PATH`. Consequences:

- Fetch the base branch in PR workflows; otherwise the last row applies.
- `issue_comment` events carry no base branch, so they count as non-PR runs.
  A workflow that checks out PR code on such an event must set
  `GITHUB_BASE_REF` itself.
- A base branch name with characters outside the accepted set (see
  `is_safe_ref`) is ignored, which also means a non-PR run.

## Development

```bash
docker compose --profile ci run --rm -w /app/tools/rust/trust-common rust-ci \
  bash -c "cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test"
```

## License

Part of the template-repo project. See repository LICENSE file.
