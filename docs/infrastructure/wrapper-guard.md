# Wrapper Guard: CLI Binary Hardening

## Overview

Wrapper Guard makes it harder for AI agents (and other automated tools) to bypass the `git-guard` and `gh-validator` wrappers. In hardened mode, the real `git` and `gh` binaries cannot be run directly by an ordinary user.

It is a strong speed bump, not a sandbox: a determined process can still get around it (see [Limitations](#limitations-and-known-gaps)). Without the hardening step, the wrappers depend on `PATH` order alone, and `/usr/bin/git` skips them. No workflow in this repository installs or hardens the wrappers; you set them up on the runner host.

The system consists of five layers:

1. **Shared hardening library** (`wrapper-common`) with common security primitives
2. **Structured audit logging** of wrapper invocations
3. **Compile-time integrity hashing** for tamper detection and version verification
4. **Binary relocation with group-restricted permissions** (host systems)
5. **Hardened container image** (available, but not used by any workflow here)

## Threat Model

### What we protect against

The wrappers (`git-guard`, `gh-validator`) shadow system binaries by being installed earlier in `$PATH`. Without hardening, an adversary can trivially bypass them:

| Bypass Method | Pre-Hardening | Post-Hardening |
|--------------|:---:|:---:|
| Call `/usr/bin/git` directly | Works | Runs the wrapper |
| Call the second git, `/usr/lib/git-core/git` | Works | Permission denied |
| Manipulate `$PATH` ordering | Works | Real binary still restricted |
| Install a second `git` binary | Works | Still works on a host; the container removes `apt`/`curl`/`wget` |
| Symlink/copy real binary | Works | Source is permission-restricted |
| Use `env -i git` to clear PATH | Works | Wrapper is at `/usr/bin/git` |
| Read real binary bytes and re-create | Works | Source requires group membership to read |

### Who is the adversary?

Primarily AI coding agents running in automated environments. These agents:
- Execute shell commands and can inspect the filesystem
- May attempt to force-push, skip hooks, or post unmasked secrets
- Run as unprivileged users (not root, not in the `wrapper-guard` group)

Human administrators keep emergency access through `sudo`.

## Architecture

```
                    User/Agent runs "git push --force"
                              |
                              v
                    /usr/bin/git (wrapper)
                              |
                    +--- git-guard logic ---+
                    |  1. Check --wrapper-integrity flag
                    |  2. Find real binary (hardened path first)
                    |  3. Detect dangerous operations
                    |  4. Log audit entry (JSON)
                    |  5. Block or exec real binary
                    +------------------------+
                              |
              +---------------+--------------+
              |                              |
         [BLOCKED]                     [ALLOWED]
         - Log to audit.log           - Log to audit.log
         - Print error to stderr      - exec() real binary
         - Exit 1                     - Process replaced
```

### Component Layout

| Component | Path | Purpose |
|-----------|------|---------|
| `wrapper-common` | `tools/rust/wrapper-common/` | Shared library crate |
| `git-guard` | `tools/rust/git-guard/` | Git wrapper (blocks force-push, hook skipping, pushes to `main`/`master`) |
| `gh-validator` | `tools/rust/gh-validator/` | GitHub CLI wrapper (masks secrets, rejects emoji, neutralizes @mentions, validates reaction URLs) |
| Setup script | `automation/setup/security/setup-wrapper-guard.sh` | Host hardening (requires sudo) |
| Uninstall script | `automation/setup/security/uninstall-wrapper-guard.sh` | Reverses setup |
| Verify script | `automation/setup/security/verify-wrapper-guard.sh` | Checks integrity |
| Container | `docker/hardened-agent.Dockerfile` | Hardened Docker image |

Each crate's README is the authoritative reference for its behaviour:
[git-guard](../../tools/rust/git-guard/README.md),
[gh-validator](../../tools/rust/gh-validator/README.md),
[wrapper-common](../../tools/rust/wrapper-common/README.md).

## Wrapper Policies

### git-guard: blocked operations

git-guard refuses the following with exit code 1 and hands everything else to the real git via `exec()`.

**Force pushes**

| Form | Example |
|------|---------|
| `--force`, `-f` (also inside short-flag clusters) | `git push -uf origin x` |
| `--force-with-lease[=...]`, `--force-if-includes` | `git push --force-with-lease` |
| `+` refspecs | `git push origin +feature`, `+HEAD:feature` |
| `--mirror` | `git push --mirror` |
| Configured forced refspec used by a bare push | `remote.origin.push = +refs/heads/*:refs/heads/*` |
| Configured mirror remote used by a push without refspecs | `remote.origin.mirror = true` |

**Skipping or redirecting hooks**

| Form | Example |
|------|---------|
| `--no-verify` on any command | `git commit --no-verify`, `git merge --no-verify` |
| `-n` on `git commit` and `git am` (also clustered) | `git commit -anm msg`, `git am -3n x.patch` |
| `core.hooksPath` or config includes via `-c` / `--config-env` | `git -c core.hooksPath=/dev/null commit` |
| ...via environment | `GIT_CONFIG_PARAMETERS`, `GIT_CONFIG_KEY_<n>` |
| ...written with `git config` | `git config core.hooksPath /dev/null`, `git config set ...`, `include.path`, `includeIf.<cond>.path`, `git config rename-section x core` |
| ...written while cloning | `git clone -c core.hooksPath=/x url` |
| Configured hooks (`hook.<name>.enabled` / `.command` / `.event`) by any of these routes | `git -c hook.lint.enabled=false commit` |

Reading or unsetting these keys (`git config --get core.hooksPath`, `git config --unset core.hooksPath`) is allowed.

**Exception: the `actions/checkout` credentials include.** Since v6, `actions/checkout` persists the job token in a separate file and links it from the repository config:

```
git config --local includeIf.gitdir:<runner>/_work/<repo>/<repo>/.git.path <runner>/_work/_temp/git-credentials-<uuid>.config
git config --local includeIf.gitdir:<runner>/_work/<repo>/<repo>/.git/worktrees/*.path <same file>
git config --local includeIf.gitdir:/github/workspace/.git.path /github/runner_temp/git-credentials-<uuid>.config
git config --local includeIf.gitdir:/github/workspace/.git/worktrees/*.path <same container file>
# with submodules: the same includeIf via --file .git/modules/<name>/config, and --global include.path <file>
```

git-guard allows exactly this shape and nothing broader:

| Requirement | Why |
|-------------|-----|
| Value is an absolute path with no `.`/`..` segments or backslashes; file name `git-credentials-<uuid>.config` (canonical UUID) | Matches checkout's generated name; the file that is checked is the file git will include |
| Condition is `gitdir:<absolute path>` (only checkout's trailing `/*` glob allowed); `onbranch:`, `gitdir/i:`, `hasconfig:` stay blocked | Matches checkout's conditions |
| Host form: the file is in a `_temp` directory whose parent (the runner `_work` root) contains the `gitdir:` path | Binds the include to the runner layout (`$RUNNER_TEMP` = `_work/_temp`) without trusting environment variables |
| Host form: the file **exists** and defines **only** `http.<url>.extraheader` (read with `git config --file <f> --no-includes --name-only --list`) | Checkout writes the token before the include; a file that sets `core.hooksPath` or nests another include is refused |
| Container form: `gitdir:/github/workspace/...` paired with `/github/runner_temp/...`; if the file exists it must pass the same content check | On the host `/github` does not exist and cannot be created without root |

`CI`, `GITHUB_ACTIONS`, `RUNNER_TEMP` and similar variables are deliberately **not** consulted: an agent on the same runner can set any of them. Injecting the same include with `-c`, `--config-env` or `GIT_CONFIG_*` is still blocked. The residual risk is that the credentials file could be rewritten after the include is added; that is an ordinary file write, which git-guard never prevented (see Limitations, item 6), so the exception adds no new route around the hook policy.

**Pushes that can update a protected branch** (`main`, `master`)

| Form | Example |
|------|---------|
| Explicit destination | `git push origin main`, `HEAD:main`, `x:refs/heads/main`, `heads/main`, `main:` |
| Deletion | `git push origin :main`, `git push origin --delete main` |
| Any refspec in the list | `git push origin feature main` |
| Wildcards matching a protected branch | `git push origin 'refs/heads/*:refs/heads/*'` |
| Remote `HEAD` as destination | `git push origin feature:HEAD` |
| `HEAD` / `@` while on a protected branch | `git push origin HEAD` on `main` |
| Bare `git push [remote]` on, or tracking, a protected branch | upstream resolved with `@{push}` |
| All / matching branches | `--all`, `--branches`, `:` refspec, `push.default=matching` |
| Pruning remote branches | `--prune` |
| Branch name that git maps to a protected branch | `git push origin x` where `x` is a symbolic ref to `main`, `push.default=upstream` with upstream `main`, or `remote.origin.push = x:main` |
| Low-level push commands | `git send-pack` (except with the exact arguments git's own HTTP helper uses), `git http-push` |
| `git subtree push` to a protected branch | `git subtree push -P lib origin main` |

**Parsing rules that close bypasses**

- **Global options** before the subcommand are parsed like `git.c` does: `git -C dir push -f`, `git -c k=v push -f`, `git --git-dir d push ...` and `git -- push -f` are all recognised as pushes.
- **Abbreviated long options** are matched the way git's parse-options does: `--forc`, `--force-w`, `--mirr`, `--no-verif` are blocked, and so is an ambiguous abbreviation.
- **Aliases** are expanded recursively (including `-c alias.x=...`, `alias.<name>.command`, and expansions that start with global options) by asking the real git whenever the subcommand is not a core builtin, then checked like the expanded command.
- **Commands started by git** (shell aliases, `submodule foreach`, `bisect run`, `rebase --exec`, `for-each-repo`) run the real git, because git puts its own exec path first on `PATH`. The git commands in that text are therefore checked by the wrapper, with the arguments that reach them (`"$@"`, `sh -c '...' name args`) and in the repository they run in (`git -C ../other push`, `cd ../other`, `GIT_DIR=`, each submodule). The scan is heuristic: a harmless `echo git push -f` in an alias is refused.
- **Remote config** (`remote.<name>.push`, `.mirror`) counts only for the remote that is pushed to, or for all remotes if a bare `git push` has no configured default. `git push --tags` pushes no branch and is allowed on `main`.
- **Autocorrect**: an unknown command is refused while `help.autocorrect` would run git's guess (`git pussh --force`).
- Option **values** are not mistaken for flags: `git commit -m -n`, `git commit -mn`, `git push -o f` are allowed.
- In **hardened mode** (setgid wrapper), shell aliases (`alias.x = !...`) are always blocked, because they would run with the `wrapper-guard` group.

Deliberately not blocked: `--force` on other commands (`checkout`, `clean`, `branch -f`, `tag -f`), `-n` where it does not skip hooks, local history rewriting (`reset --hard`, `rebase`), and forced fetches. git-guard protects the review workflow, not the local working tree.

### gh-validator: content validation

Commands without user content are passed straight to the real `gh`; only tokens in the built-in formats are masked in their arguments (not in commands and headers that take credentials). For content commands, arguments are parsed with pflag semantics (clustered short flags, `--flag=value`, `--` terminator) and short flags are interpreted per command (`-F` is `--body-file` for `pr`/`issue`, `--notes-file` for `release`, `--field` for `api`; `-b` is `--branch` for `run list`), with gh's own flag tables. Content comes from `--body`/`--notes`/`--message`, `--title` and similar short-text flags, `--body-file`/`--notes-file`/`pr create --template`, **`gh api` fields** (`-f/--raw-field k=v`, `-F/--field k=v`, `-F k=@file`, `--input file`), `gh gist create` files, and gh aliases, including nested and chained ones (expanded from gh's `config.yml` and checked as the expanded command). Close and reopen comments, `gh workflow run` fields and `gh gist edit` files are checked too. `gh secret set --body` is the secret value itself: it is passed through untouched and logged as `***`.

| Check | Result |
|-------|--------|
| Secrets (config env vars, auto-detected env vars, config patterns, built-in baseline) | masked (`[MASKED_NAME]`) |
| Unicode emoji (emoji blocks, `U+FE0F`, keycaps, tag characters) | rejected |
| Escaped emoji in `gh api` fields and files (JSON `\u` surrogate pairs, `\u{...}`) | rejected |
| Reaction image passed inline (`--body`, api `body=`) | rejected (use `--body-file`) |
| Reaction image URLs in markdown files | verified (HTTPS, GitHub hosts only, no credentials/ports, HEAD 200, redirects only within GitHub hosts) |
| @mentions other than the allow-list | wrapped in backticks or `<code>` tags (no notification) |

- **Built-in masking baseline**: always active, even with a weakened config. Covers the values of `GITHUB_TOKEN`, `GH_TOKEN`, `GH_ENTERPRISE_TOKEN`, `GITHUB_ENTERPRISE_TOKEN`, `ANTHROPIC_API_KEY`, `OPENROUTER_API_KEY`, plus GitHub token, AWS key, Anthropic key, Slack token and private-key-block formats.
- **@mention wrapping**: `@user` and `@org/team` outside code spans and fenced code blocks are wrapped in backticks unless the handle is in `allowed_mentions` (config; default `AndrewAltimit`). `<code>` tags are used where a backtick would not work: in raw HTML and next to an unpaired backtick. Fences are recognised by the CommonMark rules, including where a list item or quote ends them; in doubt the text does not count as code. E-mail addresses, URLs and paths are untouched. For `gh api`, only the text fields `body`, `title`, `description` and `message` are rewritten; `--input` JSON is never rewritten.
- **Sanitized body-file copies**: content files are never modified. Each file is read once, validated, sanitized and written to a private (`0600`) temporary copy that replaces the path in the arguments; the copy is deleted when gh exits, so gh posts exactly the bytes that were validated. Missing, non-regular, non-UTF-8 or oversized (> 25 MiB) files are errors. `gh gist create` files are uploaded verbatim, so a file containing a secret is rejected rather than rewritten.
- `--gh-validator-strip-invalid-images` removes invalid reaction images instead of failing (the flag is consumed, never passed to gh). If nothing but invalid images remains, the command is skipped with exit 0. Used by the automated reviewers.

**Refused commands**

| Blocked | Why |
|---------|-----|
| `gh alias set`, `gh alias import` | aliases hide commands from the wrapper |
| `gh extension install`, `gh extension upgrade` | extensions run unvalidated code |
| `--editor`/`-e` on `pr`/`issue` `create`/`comment` | editor content (or `$GH_EDITOR` output) is never seen |
| Content from stdin: `--body-file -`, `-F -`, `--notes-file -`, `api -F k=@-`, `api --input -`, `gist create` with `-` or no files | stdin cannot be validated |
| Any content check failure | fail-closed |
| No `.secrets.yaml` found (content commands only) | fail-closed |
| `gh gist edit <id>` without a local file or a metadata flag | the editor or stdin content is never seen |
| Unknown command while gh's `config.yml` is not valid YAML | it may be an alias |
| Hardened mode: shell aliases, unknown top-level commands (extensions), `gh extension exec` | they would run with the `wrapper-guard` group |

### gh-validator: secrets configuration

`.secrets.yaml` is searched in this order (first existing file wins):

1. `/etc/wrapper-guard/.secrets.yaml` (root-owned system config, e.g. the hardened container; an agent cannot shadow it with a weaker file in its working directory)
2. the current directory and its ancestors, up to the git root
3. the binary's directory and its ancestors, up to a git root
4. `~/.secrets.yaml`
5. `$XDG_CONFIG_HOME/gh-validator/.secrets.yaml` (default `~/.config/gh-validator/.secrets.yaml`)

The built-in masking baseline above applies on top of whichever file is loaded. Commands without content never read the config, so the fast path stays cheap.

## Layer 1: Shared Library (`wrapper-common`)

Both wrappers depend on `wrapper-common`, which provides:

### Binary Discovery (`binary_finder`)

Finds the real binary without ever resolving to itself or another wrapper:

1. **Hardened path**: checks `/usr/lib/wrapper-guard/{name}.real` first (only visible to the setgid wrapper)
2. **PATH scan fallback**: iterates only **absolute** `$PATH` entries (empty, `.` and relative entries are skipped so a repository cannot plant its own `git`), accepts regular executable files only, canonicalizes each candidate, and skips this wrapper and any wrapper already on the exec chain

### Wrapper Chain (`__WRAPPER_GUARD_RECURSION_<NAME>`)

The wrapper chain replaces the old recursion guard. It is carried in `__WRAPPER_GUARD_RECURSION_<NAME>` (per binary: `_GIT`, `_GH`, because `gh` runs `git` internally) as a PATH-style list of canonical wrapper paths. The variable is set **only on the child's environment**, never via `std::env::set_var`. Each wrapper appends itself, so two wrapper copies can never exec each other in a loop, while a wrapper started from inside the real binary (e.g. a git hook running `git status`) still resolves normally.

```
~/.local/bin/git (wrapper)                   chain: []
  -> exec /usr/bin/git (setgid wrapper)      chain: [~/.local/bin/git]
     -> exec /usr/lib/wrapper-guard/git.real chain: removed
```

The chain ends at the hardened binary. Shell scripts that git starts (hooks, `git submodule`) drop the setgid group, so a `git` inside them goes through the wrappers again and must find none of them marked as visited.

This design means the same compiled wrapper works in both hardened and non-hardened environments. If the setup script hasn't been run, it falls back to PATH scanning (the pre-hardening behavior).

### Process Execution (`exec`)

Platform-specific execution:
- **Unix**: Uses `exec()` syscall to replace the wrapper process entirely. The real binary inherits the wrapper's PID, file descriptors, and signal handlers.
- **Windows**: Spawns the real binary and exits with the child's exit code.
- **`run()`** (used by gh-validator, which must clean up temp copies afterwards): spawns and waits. While waiting, the wrapper ignores SIGINT/SIGQUIT (Ctrl-C on Windows) so the child decides how to react. Death by signal N maps to exit code `128 + N`.

Arguments are passed as `OsStr`, so non-UTF-8 arguments reach the real binary byte-for-byte.

### Error Handling (`error`)

A unified `CommonError` enum with `help_text()` methods that provide actionable guidance. Both wrappers wrap this with `#[from]` derive for transparent error propagation.

## Layer 2: Audit Logging

Each wrapper invocation, allowed or blocked, writes a structured JSON log entry. Logging is best-effort: if the log cannot be written, the command still runs. By default the log is in the user's home directory, so a process running as that user can also edit it.

### Log Format (JSONL)

Each line in the log file is a complete JSON object:

```json
{
  "timestamp": "2025-01-15T10:30:45.123456Z",
  "wrapper": "git-guard",
  "action": "blocked",
  "args_sanitized": ["push", "--force", "origin", "main"],
  "blocked_reason": "--force: Force push can overwrite remote history",
  "caller_pid": 12345,
  "caller_ppid": 12300,
  "caller_exe": "/usr/bin/python3",
  "caller_uid": 1000,
  "real_binary_path": "/usr/lib/wrapper-guard/git.real",
  "source_hash": "a1b2c3d4e5f6..."
}
```

### Fields

| Field | Description |
|-------|-------------|
| `timestamp` | RFC 3339 UTC timestamp |
| `wrapper` | Which wrapper generated this entry (`git-guard` or `gh-validator`) |
| `action` | `allowed`, `blocked`, or `error` |
| `args_sanitized` | Command arguments, with URL credentials and `Authorization:` header values redacted |
| `blocked_reason` | Why the operation was blocked (absent for allowed operations) |
| `caller_pid` | PID of the wrapper process |
| `caller_ppid` | Parent PID (the process that invoked the wrapper) |
| `caller_exe` | Executable path of the parent process (Linux only, via `/proc/<ppid>/exe`) |
| `caller_uid` | Real UID of the calling user (`getuid()`) |
| `real_binary_path` | Path to the real binary being invoked |
| `source_hash` | Compile-time SHA-256 hash identifying the wrapper version |

### Configuration

| Setting | Default | Override |
|---------|---------|----------|
| Log directory | `$HOME/.local/share/wrapper-guard/` (`USERPROFILE` if `HOME` is unset, else a per-user temp directory) | `WRAPPER_GUARD_LOG_DIR` env var |
| Log file | `audit.log` | N/A |
| Max file size | 10 MB | N/A |
| Rotation | Rename to `.log.1` on threshold | N/A |
| Permissions | Directory `0700`, file `0600` (Unix); whole-line `O_APPEND` writes | N/A |

### Design Principles

- **Best-effort**: Log failures produce one warning per process on stderr but never block the wrapper from executing. The wrapper's primary function (blocking dangerous operations) always takes priority.
- **No libc crate**: `getuid`/`getgid`/`getegid` are declared directly as `safe` extern functions, so `wrapper-common` keeps a single runtime dependency (`thiserror`).
- **Redaction**: URL userinfo (`https://***@host`) and `Authorization:` header values are stripped before anything is written.
- **Caller identification**: On Linux, `readlink(/proc/<ppid>/exe)` identifies exactly which program called the wrapper. This is useful for distinguishing between a human terminal session (`/bin/bash`) and an AI agent (`/usr/bin/python3`).

## Layer 3: Compile-Time Integrity Hashing

Each wrapper embeds a SHA-256 hash of its source files, computed at compile time by `build.rs`.

### How it works

1. `wrapper-common`'s own `build.rs` hashes its sources into `COMMON_SOURCE_HASH`
2. Each wrapper's `build.rs` calls `wrapper_common::emit_wrapper_source_hash()` (the `build` feature), which hashes the wrapper's `src/**/*.rs` and `Cargo.toml` **plus** `COMMON_SOURCE_HASH`, so a change to the shared security code changes every wrapper's hash. Paths are normalized to `/`, making hashes identical on Unix and Windows
3. Writes `const SOURCE_HASH: &str = "<64-char hex>";` to `$OUT_DIR/integrity.rs`
4. The wrapper includes this with `include!(concat!(env!("OUT_DIR"), "/integrity.rs"))`
5. `cargo:rerun-if-changed=src` ensures the hash updates on any source change

### The `--wrapper-integrity` flag

Both wrappers respond to a special flag:

```bash
git --wrapper-integrity
# wrapper=git-guard
# source_hash=a1b2c3d4e5f6...
# common_hash=0f1e2d3c4b5a...
# binary=/usr/bin/git

gh --wrapper-integrity
# wrapper=gh-validator
# source_hash=f6e5d4c3b2a1...
# common_hash=0f1e2d3c4b5a...
# binary=/usr/bin/gh
```

`common_hash` is the `wrapper-common` hash mixed into `source_hash`; wrappers built from the same shared library report the same value. The `automation/setup/security/*.sh` scripts parse this line-based format.

This is checked before any other logic runs (before binary discovery, before argument parsing). It enables:

- **Verification scripts** to confirm the installed wrapper matches expectations
- **Audit logs** to include the source hash for version tracking
- **Integrity file** (`/usr/lib/wrapper-guard/integrity.json`) to record hashes at setup time

### What it does NOT do

The source hash is not a runtime tamper-detection mechanism. A modified binary could simply return a fake hash. Its purpose is **version identification** and **known-good baseline comparison**: the setup script records the hash at install time, and the verify script compares against that baseline.

## Layer 4: Binary Relocation (Host Systems)

The `setup-wrapper-guard.sh` script hardens a Debian/Ubuntu host by physically relocating the real binaries to a permission-restricted directory.

### Prerequisites

- Debian or Ubuntu (requires `dpkg-divert`)
- `sudo` access
- Wrapper binaries already built and installed (via `tools/rust/install-all.sh`)

### What the setup script does

```
Step 1: Create system group "wrapper-guard"
         groupadd --system wrapper-guard

Step 2: Create restricted directory
         /usr/lib/wrapper-guard/  (root:wrapper-guard 0750)

Step 3: Relocate real binaries with dpkg-divert
         /usr/bin/git  -->  /usr/lib/wrapper-guard/git.real  (root:wrapper-guard 0750)
         /usr/bin/gh   -->  /usr/lib/wrapper-guard/gh.real   (root:wrapper-guard 0750)
         /usr/lib/git-core/git  -->  /usr/lib/wrapper-guard/git-core-git.real
         and /usr/lib/git-core/git becomes a link to git.real

Step 4: Install wrapper binaries in place of originals (setgid wrapper-guard)
         git-guard  -->  /usr/bin/git   (root:wrapper-guard 2755)
         gh-validator  -->  /usr/bin/gh (root:wrapper-guard 2755)

Step 5: Record integrity hashes to /usr/lib/wrapper-guard/integrity.json
```

### Why `dpkg-divert`?

`dpkg-divert` is the Debian package manager's mechanism for telling `apt` that a file has been intentionally moved. When the `git` or `gh` package is updated:
- Without `dpkg-divert`: `apt upgrade` would overwrite the wrapper at `/usr/bin/git` with the new real binary, undoing our setup.
- With `dpkg-divert`: `apt upgrade` places the new binary at `/usr/lib/wrapper-guard/git.real`, preserving the wrapper at `/usr/bin/git`.

A package update resets the owner and mode of the updated file. The restricted directory still keeps it out of reach, but `verify-wrapper-guard.sh` reports the difference: run the setup script again after updating `git` or `gh`.

### Why `/usr/lib/git-core/git` is a link

Debian and Ubuntu install a second, complete git there, and the `git-core/git-*` commands are links to it. Git also runs its own subcommands through that path, for example `git commit -n` during a rebase, which the wrapper would refuse. A link into the restricted directory covers both cases: the real git's children have the group and pass, everyone else gets "Permission denied". Shells such as bash drop the group, so `git` inside a bash hook skips the unreadable link and finds the wrapper at `/usr/bin/git`.

### Permission model

```
/usr/lib/wrapper-guard/           root:wrapper-guard  0750  (drwxr-x---)
/usr/lib/wrapper-guard/git.real   root:wrapper-guard  0750  (-rwxr-x---)
/usr/lib/wrapper-guard/gh.real    root:wrapper-guard  0750  (-rwxr-x---)
/usr/bin/git                      root:wrapper-guard  2755  (-rwxr-sr-x)  [wrapper, setgid]
/usr/bin/gh                       root:wrapper-guard  2755  (-rwxr-sr-x)  [wrapper, setgid]
```

- **Any user** can execute `/usr/bin/git` (the wrapper). The wrapper enforces policy.
- Wrappers are **setgid `wrapper-guard`**, so the wrapper process inherits group permission to execute the real binaries without granting the agent user direct access.
- **Only `root`** can execute the real binaries directly (no users are added to the group by default).
- An agent running as an ordinary user cannot directly read, execute, or copy the real binaries.
- Human administrators can bypass via `sudo`.

### Emergency bypass

After setup, administrators who need to bypass the wrapper (e.g., for a legitimate force-push) must use `sudo`:

```bash
sudo /usr/lib/wrapper-guard/git.real push --force origin main
```

No users are added to the `wrapper-guard` group by default. The setgid bit on the wrappers is what allows them to execute the real binaries. To grant a user direct bypass access without sudo (not recommended):

```bash
sudo usermod -aG wrapper-guard <username>
# Log out and back in for group membership to take effect
```

### Uninstalling

```bash
sudo bash automation/setup/security/uninstall-wrapper-guard.sh
```

This reverses the `dpkg-divert`, restores the original binaries to `/usr/bin/` and `/usr/lib/git-core/`, and removes the restricted directory. Pass `--remove-group` to also delete the system group.

### Verification

```bash
sudo bash automation/setup/security/verify-wrapper-guard.sh
```

Checks:
1. `wrapper-guard` group exists
2. `/usr/lib/wrapper-guard/` permissions are correct
3. Real binary permissions are correct
4. Wrapper integrity hashes match the recorded baseline
5. `dpkg-divert` entries are in place
6. `/usr/lib/git-core/git` is not an unguarded second git
7. Binary SHA-256 checksums match

## Layer 5: Hardened Container (CI/Automated Agents)

The Docker image provides the strongest isolation of these options. The agent workflows do not use it: Claude runs on the host, and OpenCode and Crush use the `openrouter-agents` image, which has neither `git-guard` nor restricted binaries.

### Container design

The `docker/hardened-agent.Dockerfile` uses multi-stage builds:

**Build stage**: Compiles `wrapper-common`, `git-guard`, and `gh-validator` from source.

**Runtime stage**:
1. Installs real `git` and `gh` binaries
2. Moves them to `/usr/lib/wrapper-guard/` with `root:wrapper-guard 0750` permissions, and links `/usr/lib/git-core/git` there
3. Installs wrapper binaries as `/usr/bin/git` and `/usr/bin/gh`
4. **Removes all bypass tools**: `apt`, `dpkg`, `curl`, `wget`, `gpg`
5. Creates a non-root `agent` user **not** in the `wrapper-guard` group
6. Verifies the setup at build time with `--wrapper-integrity`

### What the agent cannot do

| Attempted Action | Result |
|-----------------|--------|
| `/usr/lib/wrapper-guard/git.real --version` | Permission denied (not in group) |
| `apt install git` | Command not found (apt removed) |
| `curl -o /tmp/git https://...` | Command not found (curl removed) |
| `wget https://...` | Command not found (wget removed) |
| `cp /usr/lib/wrapper-guard/git.real /tmp/` | Permission denied (not in group) |
| `cat /usr/lib/wrapper-guard/git.real > /tmp/git` | Permission denied (not in group) |
| `PATH=/usr/lib/wrapper-guard:$PATH git` | Permission denied (not in group) |
| Compile a new git from source | No compiler, no package manager |

### Usage

```bash
# Build the container
docker compose --profile hardened build hardened-agent

# Run a command through the wrapper
docker compose --profile hardened run --rm hardened-agent git status

# Verify force-push is blocked
docker compose --profile hardened run --rm hardened-agent git push --force  # BLOCKED

# Verify direct access is denied
docker compose --profile hardened run --rm hardened-agent \
  /usr/lib/wrapper-guard/git.real --version  # Permission denied

# Interactive shell for inspection
docker compose --profile hardened run --rm hardened-agent bash
```

The container runs with a read-only root filesystem and tmpfs for `/tmp` (configured in `docker-compose.yml`).

## CI Integration

CI checks the wrapper code with these stages:

```bash
# Format check
automation-cli ci run wrapper-fmt

# Lint check (clippy -D warnings)
automation-cli ci run wrapper-clippy

# Unit tests
automation-cli ci run wrapper-test

# All three above in sequence
automation-cli ci run wrapper-full
```

These stages check `wrapper-common`, `git-guard`, and `gh-validator` together.

## Quick Reference

### Installation (non-hardened, PATH-based)

```bash
# Build and install all wrappers to ~/.local/bin
./tools/rust/install-all.sh

# Ensure ~/.local/bin is before /usr/bin in PATH
export PATH="$HOME/.local/bin:$PATH"
```

### Installation (hardened, host system)

```bash
# Build wrappers first
./tools/rust/install-all.sh

# Run the hardening setup (requires sudo)
sudo bash automation/setup/security/setup-wrapper-guard.sh

# Verify the installation
sudo bash automation/setup/security/verify-wrapper-guard.sh
```

The copies in `~/.local/bin` can stay. If they come first on `PATH`, they pass each command on to `/usr/bin`.

### Environment variables

| Variable | Purpose | Default |
|----------|---------|---------|
| `WRAPPER_GUARD_LOG_DIR` | Override audit log directory | `$HOME/.local/share/wrapper-guard/` |
| `__WRAPPER_GUARD_RECURSION_<NAME>` | Wrapper exec chain (`_GIT`, `_GH`); set by the wrappers on the child's environment only, never set it manually | unset |

### Key file locations

| File | Purpose |
|------|---------|
| `~/.local/share/wrapper-guard/audit.log` | Audit log (JSONL) |
| `/usr/lib/wrapper-guard/integrity.json` | Recorded hashes from setup |
| `/etc/wrapper-guard/.secrets.yaml` | System gh-validator config (searched first) |
| `/usr/lib/wrapper-guard/git.real` | Real git binary (hardened mode) |
| `/usr/lib/wrapper-guard/gh.real` | Real gh binary (hardened mode) |

## Self-Hosted Runner

The runner service resolves `git` from its `PATH`, so with the PATH-based install every action (including `actions/checkout`) and every agent step runs through `~/.local/bin/git`. That is intended: agent jobs run as the same user under the same runner. Options considered for letting pipeline git work without opening a bypass:

| Option | Verdict |
|--------|---------|
| Bypass variable (`GIT_GUARD_BYPASS`, `CI`, `GITHUB_ACTIONS`) | Rejected: any agent can set it |
| Runner `PATH` without the wrapper, agents opt in | Rejected: agent steps lose the guard unless every one re-adds it |
| Shape-exact allowlist for checkout's credentials include (implemented) | Adopted: no env trust, content-checked, no route beyond plain file writes |
| Hardened mode (`setup-wrapper-guard.sh`) | Recommended on top: removes the direct `/usr/bin/git` bypass; the allowlist still applies |
| Separate OS users (runner/actions vs. agents run via `sudo -u`) or agent jobs in `hardened-agent` | Strongest isolation, highest upkeep; the long-term option |

When the pinned `actions/checkout` is bumped, check `src/git-auth-helper.ts` for new `git config` include writes; `checkout_credentials_include_allowed` in `src/policy.rs` lists the commands the current pin issues.

## Limitations and Known Gaps

1. **Root can bypass everything**. If an agent has root access, no filesystem-based restriction will hold. The container layer mitigates this by not granting root to the agent user.

2. **Kernel-level bypass**. An adversary with kernel module loading capability or `ptrace` access could bypass file permissions. This is outside scope.

3. **Non-Debian systems**. The `setup-wrapper-guard.sh` script uses `dpkg-divert`, which is Debian/Ubuntu-specific. On other distributions, manual binary relocation is needed.

4. **Source hash is not runtime tamper detection**. A modified binary can return any hash. The hash is useful for version identification and baseline comparison, not for proving the binary hasn't been modified at rest.

5. **Child processes inherit the `wrapper-guard` group in hardened mode**. Anything the real `git` executes (hooks, `core.pager`, `core.sshCommand`, credential helpers, `rebase --exec`, external `git-<name>` commands), and any process the real `gh` starts, runs with the setgid group. A process that can write a hook or repository config can therefore reach `/usr/lib/wrapper-guard/git.real` directly. The setgid design cannot close this; treat hardened mode as a strong speed bump, not a sandbox. (This is why shell aliases and gh extensions are refused in hardened mode.)

6. **Hooks can be disabled outside git**. Editing `.git/config` or deleting `.git/hooks/*` with ordinary file tools is not prevented; only the git-command routes are blocked. Hook-framework switches such as pre-commit's `SKIP=` variable are not inspected.

7. **Audit logging is best-effort**. If the log directory is not writable, the wrapper still executes the command. This is intentional: the wrapper's primary function (policy enforcement) should never be blocked by a logging failure.

8. **Git's network helpers stay callable**. Hardened mode also closes the second full git at `/usr/lib/git-core/git`: it becomes a link to the restricted binary, so only the real git can run it. Helper programs such as `/usr/lib/git-core/git-remote-https` remain world-executable, and a process that speaks their protocol can push without the wrapper. In standard mode every real binary is reachable by path anyway.

9. **Shell text is scanned, not executed**. Commands built at run time (variables, encoded strings, script files) are not seen. Secrets that are encoded or split are not masked.

## Related Documentation

- [AI Agents Security](../agents/security.md): Overall agent security model
- [Agent Jobs](../agents/security-detailed.md): Who authorizes each job and where it runs
- [Containerization](containerization.md): Container-first philosophy
- [Git Hooks](git-hooks.md): Pre-commit and pre-push hooks
