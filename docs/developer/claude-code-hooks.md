# Claude Code Hooks and gh-validator

**This repository configures no Claude Code hooks.** The project-level `.claude/settings.json` is intentionally `{}` (see `.claude/README.md`). Any hooks you use live in your user-level Claude Code config (`~/.claude/settings.json`) and are not part of the repo.

The guardrails that would otherwise be hooks are wrapper binaries on `PATH`. They apply to any program that finds `git` or `gh` through `PATH`, not just Claude Code. Calling the real binary by its full path skips them unless the host is [hardened](../infrastructure/wrapper-guard.md):

- **gh-validator** (documented below): shadows `gh` and validates content-posting commands.
- **git-guard**: shadows `git`; see [wrapper-guard.md](../infrastructure/wrapper-guard.md).
- **Git hooks** (pre-push PR monitoring reminder): see [git-hooks.md](../infrastructure/git-hooks.md).

## gh-validator

The `gh-validator` is a Rust binary that shadows the `gh` CLI. It intercepts all `gh` commands and validates content-posting commands before execution.

### Installation

#### Quick Install

From a checkout, on any platform:

```bash
./tools/rust/gh-validator/install.sh
```

Without a checkout, on Linux x64 with a release newer than v1.26.0 (earlier `gh-linux-x64` files were ARM64 binaries):

```bash
curl -sSL https://raw.githubusercontent.com/AndrewAltimit/template-repo/main/tools/rust/gh-validator/install.sh | bash
```

#### Manual Install

1. Download `gh-linux-x64` from [Releases](https://github.com/AndrewAltimit/template-repo/releases)
2. Place it in `~/.local/bin/gh`
3. Ensure `~/.local/bin` comes before `/usr/bin` in your PATH:
   ```bash
   export PATH="$HOME/.local/bin:$PATH"
   ```

### How It Works

1. Agent executes `gh` command
2. The gh-validator binary intercepts it (via PATH shadowing)
3. For non-content commands (e.g., `gh pr list`), passes through immediately
4. For content commands (e.g., `gh pr comment`):
   - Masks secrets based on `.secrets.yaml` config
   - Blocks Unicode emojis
   - Validates reaction image URLs
   - Checks for stdin usage (blocked)
5. Executes the real `gh` binary with validated/masked arguments

### What It Validates

- **Secret Masking**: Detects and masks secrets from environment variables and regex patterns
- **Unicode Emoji Detection**: Blocks emojis that may display as corrupted characters
- **URL Validation**: Verifies reaction image URLs exist (with SSRF protection)
- **Stdin Blocking**: Prevents `--body-file -` for security

### Configuration

Secrets to mask are configured in `.secrets.yaml` in repository root:

```yaml
environment_variables:
  - GITHUB_TOKEN
  - OPENROUTER_API_KEY
  - DB_PASSWORD

patterns:
  - name: GITHUB_TOKEN
    pattern: "ghp_[A-Za-z0-9_]{36,}"

auto_detection:
  enabled: true
  include_patterns: ["*_TOKEN", "*_SECRET", "*_KEY"]
  exclude_patterns: ["PUBLIC_*"]
```

The validator uses the first file it finds:
1. `/etc/wrapper-guard/.secrets.yaml`
2. Current directory (up to git root)
3. Binary directory (up to git root)
4. `~/.secrets.yaml`
5. `~/.config/gh-validator/.secrets.yaml`

### Correct GitHub Comment Method

When posting GitHub comments with reaction images, always use this pattern:

```python
# Step 1: Use Write tool to create markdown file
Write("/tmp/comment.md", """
Your comment text here.

![Reaction](https://raw.githubusercontent.com/AndrewAltimit/Media/refs/heads/main/reaction/miku_typing.webp)
""")

# Step 2: Use gh with --body-file flag
Bash("gh pr comment 50 --body-file /tmp/comment.md")
```

This preserves markdown formatting and allows URL validation.

### Testing

#### Verify installation
```bash
which gh
# Should show: ~/.local/bin/gh

gh --version
# Should show the real gh version (validator passes through)
```

#### Test secret masking
```bash
export TEST_SECRET="super-secret-value"   # matches the *_SECRET auto-detection pattern
gh pr comment PR_NUMBER --body "Secret is super-secret-value"
# Posts a real comment, with the value masked
```

### Benefits

- **No Python Runtime**: Single binary with no dependencies
- **Cross-Platform**: Builds for Linux, macOS, and Windows
- **Fast**: Rust implementation with minimal overhead
- **Fail-Closed**: Blocks content commands if config is missing or URLs cannot be verified
- **SSRF Protection**: Only allows whitelisted hostnames for reaction images

### Limits

It masks only values and formats it knows, and only in `gh` commands. It does not see secrets committed in code, encoded secrets, or anything sent with another tool.

### Troubleshooting

If validation isn't working:

1. **Check PATH order**:
   ```bash
   echo $PATH | tr ':' '\n' | head -5
   # ~/.local/bin should be before /usr/bin
   ```

2. **Verify binary is executable**:
   ```bash
   ls -la ~/.local/bin/gh
   ```

3. **Check config is found**:
   The validator will error if no `.secrets.yaml` is found (fail-closed).

### Source Code

The gh-validator source is at `tools/rust/gh-validator/`. See the [README](../../tools/rust/gh-validator/README.md) for development details.
