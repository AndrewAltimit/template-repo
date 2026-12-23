//! What git-guard blocks, and why.
//!
//! The policy is intentionally narrow: it protects the review workflow, not
//! the local working tree.
//!
//! 1. **Force pushes** - `--force`/`-f` (also inside short-flag clusters such
//!    as `-uf`), `--force-with-lease`, `--force-if-includes`, `+refspec`,
//!    `--mirror`, and any configured `remote.<name>.push` refspec with `+`.
//! 2. **Skipping hooks** - `--no-verify` on any command, `-n` on `commit`
//!    and `am`, and hook redirection via `core.hooksPath` or config includes injected
//!    with `-c`, `--config-env`, `GIT_CONFIG_PARAMETERS`,
//!    `GIT_CONFIG_KEY_<n>`, or written with `git config` / `git clone -c`,
//!    and changes to configured hooks (`hook.<name>.*`).
//! 3. **Pushes that can update a protected branch** (`main`, `master`) -
//!    explicit refspecs (`main`, `HEAD:main`, `:main`, `refs/heads/main`,
//!    wildcards), `HEAD` / bare `git push` while on or tracking a protected
//!    branch, a branch name that git maps to a protected one (symref,
//!    `push.default=upstream`, `remote.<name>.push`), `--all`/`--branches`,
//!    `--prune`, the `:` matching refspec, `push.default=matching`, and
//!    low-level `send-pack` / `http-push`.
//!
//! Long options are matched the way git's parse-options matches them,
//! including unique-prefix abbreviations (`--forc`, `--no-verif`); an
//! ambiguous abbreviation is blocked too (git would reject it anyway).
//! Aliases are expanded (recursively) before checking.
//!
//! Git puts its own exec path first on `PATH` for the commands it starts, so
//! a `git` inside a shell alias, `submodule foreach`, `bisect run` or
//! `rebase --exec` is the *real* git, not this wrapper. The git commands in
//! that shell text are therefore checked here (best effort, see [`crate::shell`]),
//! each in the repository it will run in ([`GitContext::enter`]).

use crate::cli::{self, Invocation, normalize_config_key};
use crate::shell;

/// Branches that must only change through pull requests.
pub const PROTECTED_BRANCHES: &[&str] = &["main", "master"];

/// Maximum alias expansion depth (git itself detects loops).
const MAX_ALIAS_DEPTH: usize = 16;

const FORCE_WHY: &str = "Force push can overwrite remote history";
const NO_VERIFY_WHY: &str = "Skipping hooks bypasses pre-commit/pre-push checks";
const HOOKS_WHY: &str = "Redirecting hooks bypasses pre-commit/pre-push checks";
const PROTECTED_WHY: &str = "Direct push to a protected branch bypasses PR review";

/// A blocked operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Violation {
    /// What triggered the block (flag, refspec, ...).
    pub what: String,
    /// Why it is blocked.
    pub why: &'static str,
}

impl Violation {
    fn new(what: impl Into<String>, why: &'static str) -> Self {
        Self {
            what: what.into(),
            why,
        }
    }
}

/// Information the policy needs from the repository. Implemented by
/// [`crate::query::RealGit`]; tests use a fake.
pub trait GitContext {
    /// All definitions of the alias `name` (`alias.<name>` and
    /// `alias.<name>.command`).
    fn aliases(&self, name: &str) -> Vec<String>;
    /// The same context after further global options (`-C`, `--git-dir`,
    /// `-c`, ...) and environment variables.
    fn enter(&self, opts: &[String], env: &[(String, String)]) -> Box<dyn GitContext + '_>;
    /// The contexts in which git runs shell text.
    fn shells(&self, site: ShellSite) -> Vec<Box<dyn GitContext + '_>>;
    /// Whether the directory options (`-C`) of this context can be followed.
    fn is_reachable(&self) -> bool;
    /// Whether git has a command `name` (builtin or `git-<name>`).
    fn is_git_command(&self, name: &str) -> bool;
    /// Target of `refs/heads/<branch>` if it is a symbolic ref.
    fn branch_symref(&self, branch: &str) -> Option<String>;
    /// Short name of the checked-out branch (`None` when detached).
    fn current_branch(&self) -> Option<String>;
    /// Where a bare `git push` would push, as `<remote>/<branch>`.
    fn push_destination(&self) -> Option<String>;
    /// Single config value.
    fn config_get(&self, key: &str) -> Option<String>;
    /// `(key, value)` pairs for keys matching the regex.
    fn config_get_regexp(&self, pattern: &str) -> Vec<(String, String)>;
    /// All values of a config key, read as paths.
    fn config_paths(&self, key: &str) -> Vec<String>;
    /// Whether the wrapper runs setgid (hardened mode).
    fn setgid_elevated(&self) -> bool;
    /// Whether `path` names an existing file.
    fn file_exists(&self, path: &str) -> bool;
    /// Key names defined in the config file at `path` (includes not
    /// followed); `None` if it cannot be read or defines nothing.
    fn config_file_keys(&self, path: &str) -> Option<Vec<String>>;
}

/// Where git starts a shell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellSite {
    /// Shell aliases, `bisect run`, `rebase --exec`: the top of the worktree.
    TopLevel,
    /// `submodule foreach`: every checked-out submodule.
    Submodules { recursive: bool },
}

/// Check a parsed invocation. `env` holds the process environment (only
/// `GIT_CONFIG_*` entries matter).
pub fn check(inv: &Invocation, env: &[(String, String)], ctx: &dyn GitContext) -> Vec<Violation> {
    let mut out = Vec::new();
    check_env(env, &mut out);
    check_invocation(inv, ctx, &[], &mut out);
    out
}

/// Config injected through `GIT_CONFIG_*` variables.
fn check_env(env: &[(String, String)], out: &mut Vec<Violation>) {
    for (key, source) in env_config_keys(env) {
        if let Some(why) = dangerous_config_key(&key) {
            out.push(Violation::new(format!("{source} ({key})"), why));
        }
    }
}

/// Check one git command line: the wrapper's own, an alias expansion, or a
/// `git` found in shell text. `ctx` is the place it runs in, before its own
/// global options. `seen` lists the aliases expanded so far.
fn check_invocation(
    inv: &Invocation,
    ctx: &dyn GitContext,
    seen: &[String],
    out: &mut Vec<Violation>,
) {
    for ov in &inv.config_overrides {
        if let Some(why) = dangerous_config_key(&ov.key) {
            out.push(Violation::new(ov.origin.clone(), why));
        }
    }
    let Some(sub) = &inv.subcommand else {
        return;
    };
    let entered;
    let ctx = if inv.context_opts.is_empty() {
        ctx
    } else {
        entered = ctx.enter(&inv.context_opts, &[]);
        &*entered
    };
    if is_builtin(sub) {
        check_subcommand(sub, &inv.args, ctx, seen, out);
        return;
    }

    // Not a core builtin: an alias, an external `git-<name>`, or a typo.
    // Core builtins cannot be aliased, which keeps the common path free of
    // extra processes.
    if seen.contains(sub) {
        return; // git reports the alias loop itself
    }
    if seen.len() >= MAX_ALIAS_DEPTH {
        out.push(Violation::new(
            format!("alias '{sub}'"),
            "Aliases are nested too deeply for safety checks",
        ));
        return;
    }
    let expansions = ctx.aliases(sub);
    // An installed external command wins over an alias of the same name, so
    // check these for what they are as well.
    if expansions.is_empty() || matches!(sub.as_str(), "subtree" | "http-push") {
        check_subcommand(sub, &inv.args, ctx, seen, out);
    }
    if expansions.is_empty() {
        check_autocorrect(sub, ctx, out);
    }
    let mut seen = seen.to_vec();
    seen.push(sub.clone());
    for expansion in &expansions {
        if let Some(text) = expansion.strip_prefix('!') {
            if ctx.setgid_elevated() {
                out.push(Violation::new(
                    format!("shell alias '{sub}' (!{text})"),
                    "Shell aliases run with the wrapper-guard group in hardened mode",
                ));
            }
            check_shell(text, &inv.args, ShellSite::TopLevel, ctx, &seen, out);
            continue;
        }
        let Some(mut words) = cli::split_cmdline(expansion) else {
            out.push(Violation::new(
                format!("alias '{sub}'"),
                "Alias could not be parsed for safety checks",
            ));
            continue;
        };
        words.extend(inv.args.iter().cloned());
        // An alias may start with global options (`-c k=v push`).
        check_invocation(&cli::parse(&words), ctx, &seen, out);
    }
}

/// Check every git command in shell text that git will run with `args`.
fn check_shell(
    text: &str,
    args: &[String],
    site: ShellSite,
    ctx: &dyn GitContext,
    seen: &[String],
    out: &mut Vec<Violation>,
) {
    let commands = shell::git_commands(text, args);
    if commands.is_empty() {
        return; // saves the query for the site
    }
    for shell in ctx.shells(site) {
        for command in &commands {
            check_env(&command.env, out);
            check_from(&command.dirs, &*shell, command, seen, out);
        }
    }
}

/// Follow the shell's `cd`s, then check the command. A `cd` that fails
/// (`cd nowhere; git push`) leaves the shell where it was.
fn check_from(
    dirs: &[String],
    ctx: &dyn GitContext,
    command: &shell::GitCommand,
    seen: &[String],
    out: &mut Vec<Violation>,
) {
    if let Some((dir, rest)) = dirs.split_first() {
        let there = ctx.enter(&["-C".to_string(), dir.clone()], &[]);
        let ctx = if there.is_reachable() { &*there } else { ctx };
        check_from(rest, ctx, command, seen, out);
    } else if command.env.is_empty() {
        check_invocation(&cli::parse(&command.args), ctx, seen, out);
    } else {
        let ctx = ctx.enter(&[], &command.env);
        check_invocation(&cli::parse(&command.args), &*ctx, seen, out);
    }
}

/// Dispatch on the resolved subcommand.
fn check_subcommand(
    sub: &str,
    args: &[String],
    ctx: &dyn GitContext,
    seen: &[String],
    out: &mut Vec<Violation>,
) {
    match sub {
        "push" => check_push(args, ctx, out),
        "commit" => check_commit(args, out),
        "am" => check_am(args, out),
        "send-pack" if is_http_helper_send_pack(args) => {},
        "send-pack" | "http-push" => out.push(Violation::new(
            format!("git {sub}"),
            "Low-level push commands bypass git-guard's push checks",
        )),
        "subtree" => check_subtree(args, ctx, out),
        "config" => {
            check_config_write(args, ctx, out);
            check_generic_no_verify(args, out);
        },
        "clone" => {
            check_clone_config(args, out);
            check_generic_no_verify(args, out);
        },
        "for-each-repo" => {
            // Options, then a git command line run with `git -C <repo>`.
            let mut key = None;
            let mut i = 0;
            while i < args.len() && args[i].starts_with('-') {
                i += match args[i].split_once('=') {
                    _ if args[i] == "--" => {
                        i += 1;
                        break;
                    },
                    Some((name, value)) if name.len() > 2 && "--config".starts_with(name) => {
                        key = Some(value);
                        1
                    },
                    None if args[i].len() > 2 && "--config".starts_with(args[i].as_str()) => {
                        key = args.get(i + 1).map(String::as_str);
                        2
                    },
                    _ => 1,
                };
            }
            let inner = cli::parse(args.get(i..).unwrap_or(&[]));
            check_invocation(&inner, ctx, seen, out);
            for repo in key.map(|key| ctx.config_paths(key)).unwrap_or_default() {
                let ctx = ctx.enter(&["-C".to_string(), repo], &[]);
                check_invocation(&inner, &*ctx, seen, out);
            }
        },
        "submodule" | "bisect" => {
            let verb = if sub == "submodule" { "foreach" } else { "run" };
            if let Some(pos) = args.iter().position(|a| a == verb) {
                let rest = &args[pos + 1..];
                let start = rest.iter().take_while(|a| a.starts_with('-')).count();
                let (options, command) = rest.split_at(start);
                let site = if sub == "submodule" {
                    ShellSite::Submodules {
                        recursive: options.iter().any(|o| o.starts_with("--r")),
                    }
                } else {
                    ShellSite::TopLevel
                };
                // Git runs `sh -c '<first word> "$@"'` with the others.
                if let Some((text, words)) = command.split_first() {
                    check_shell(text, words, site, ctx, seen, out);
                }
            }
            check_generic_no_verify(args, out);
        },
        "rebase" => {
            for text in rebase_exec_commands(args) {
                check_shell(text, &[], ShellSite::TopLevel, ctx, seen, out);
            }
            check_generic_no_verify(args, out);
        },
        _ => check_generic_no_verify(args, out),
    }
}

/// The commands given to `git rebase` with `-x` (also in a cluster such as
/// `-ix`) or `--exec`.
fn rebase_exec_commands(args: &[String]) -> Vec<&str> {
    let mut commands: Vec<&str> = short_options(args, "CsXx", "Sr")
        .into_iter()
        .filter(|(c, _)| *c == 'x')
        .map(|(_, value)| value)
        .collect();
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        let (name, value) = match arg.split_once('=') {
            Some((name, value)) => (name, Some(value)),
            None => (arg.as_str(), None),
        };
        if name.len() > 3 && "--exec".starts_with(name) {
            commands.extend(value.or_else(|| iter.next().map(String::as_str)));
        }
    }
    commands
}

/// Short options in `args` with their values, read like parse-options does:
/// `-ix CMD`, `-ixCMD`. Options in `with_value` take the rest of the cluster
/// or the next argument, those in `optional` only the rest.
fn short_options<'a>(args: &'a [String], with_value: &str, optional: &str) -> Vec<(char, &'a str)> {
    let mut found = Vec::new();
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        if arg == "--" {
            break;
        }
        let Some(cluster) = arg.strip_prefix('-').filter(|c| !c.starts_with('-')) else {
            continue;
        };
        for (pos, c) in cluster.char_indices() {
            let rest = &cluster[pos + c.len_utf8()..];
            if with_value.contains(c) {
                let value = if rest.is_empty() {
                    iter.next().map_or("", String::as_str)
                } else {
                    rest
                };
                found.push((c, value));
                break;
            }
            if optional.contains(c) {
                found.push((c, rest));
                break;
            }
            found.push((c, ""));
        }
    }
    found
}

/// `git am`: `-n` is `--no-verify` since git 2.40.
fn check_am(args: &[String], out: &mut Vec<Violation>) {
    if short_options(args, "Cp", "S")
        .iter()
        .any(|(c, _)| *c == 'n')
    {
        out.push(Violation::new("git am -n (--no-verify)", NO_VERIFY_WHY));
    }
    check_generic_no_verify(args, out);
}

/// Whether these are the arguments with which git's HTTP helper starts
/// `git send-pack` (`push_git()` in remote-curl.c, the same in git 2.39 to
/// 2.98): the stdio half of a `git push` that was already checked. It talks
/// to its parent process and cannot reach a remote by itself.
///
/// Everything else is refused, because a later `--no-stateless-rpc` (or
/// `--no-stat`) turns it back into a direct push. The helper's
/// `--force-with-lease` and `--force-if-includes` are left out: a `git push`
/// with those is refused anyway.
fn is_http_helper_send_pack(args: &[String]) -> bool {
    const OPTIONS: &[&str] = &[
        "--thin",
        "--dry-run",
        "--signed=yes",
        "--signed=if-asked",
        "--atomic",
        "--quiet",
        "--verbose",
        "--progress",
        "--no-progress",
    ];
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        [
            "--stateless-rpc",
            "--helper-status",
            options @ ..,
            url,
            "--stdin",
        ] => {
            !url.starts_with('-')
                && options
                    .iter()
                    .all(|o| OPTIONS.contains(o) || o.starts_with("--push-option="))
        },
        _ => false,
    }
}

/// With `help.autocorrect` active, git runs its best guess for a mistyped
/// command (`git pussh --force`), which was never checked.
fn check_autocorrect(sub: &str, ctx: &dyn GitContext, out: &mut Vec<Violation>) {
    let inactive = ["0", "false", "off", "no", "show", "never"];
    if let Some(value) = ctx.config_get("help.autocorrect")
        && !inactive.contains(&value.to_ascii_lowercase().as_str())
        && !ctx.is_git_command(sub)
    {
        out.push(Violation::new(
            format!("unknown command '{sub}' with help.autocorrect={value}"),
            "Git would run a guessed command that was not checked",
        ));
    }
}

/// Config keys that must not be injected or written: they redirect or
/// disable hooks, or pull in arbitrary config (which could do the same).
fn dangerous_config_key(key: &str) -> Option<&'static str> {
    let (section, sub, name) = normalize_config_key(key);
    match (section.as_str(), sub.is_some(), name.as_str()) {
        ("core", false, "hookspath") => Some(HOOKS_WHY),
        ("include", false, "path") | ("includeif", true, "path") => {
            Some("Config includes can redirect hooks (core.hooksPath)")
        },
        ("hook", true, "command" | "event" | "enabled") => {
            Some("Changing configured hooks can disable pre-commit/pre-push checks")
        },
        _ => None,
    }
}

/// Keys injected through the environment, with the variable they came from.
fn env_config_keys(env: &[(String, String)]) -> Vec<(String, String)> {
    let mut keys = Vec::new();
    for (name, value) in env {
        if name.starts_with("GIT_CONFIG_KEY_") {
            keys.push((value.clone(), name.clone()));
        } else if name == "GIT_CONFIG_PARAMETERS" {
            match cli::split_cmdline(value) {
                Some(entries) => {
                    for entry in entries {
                        // `key=value`; a subsection may contain `=` too, so
                        // every prefix is a candidate key.
                        keys.push((entry.clone(), name.clone()));
                        for (pos, _) in entry.match_indices('=') {
                            keys.push((entry[..pos].to_string(), name.clone()));
                        }
                    }
                },
                // Unparseable: fail closed if it mentions a dangerous key.
                None => {
                    let lower = value.to_ascii_lowercase();
                    if lower.contains("hookspath") {
                        keys.push(("core.hooksPath".to_string(), name.clone()));
                    }
                    if lower.contains("hook.") {
                        keys.push(("hook.x.enabled".to_string(), name.clone()));
                    }
                    if lower.contains("include") {
                        keys.push(("include.path".to_string(), name.clone()));
                    }
                },
            }
        }
    }
    keys
}

/// How a long option name (without `--`) matches a table entry, following
/// git's abbreviation rules.
fn long_matches(name: &str, option: &str, min_len: usize) -> bool {
    !name.is_empty() && name.len() >= min_len.min(option.len()) && option.starts_with(name)
}

/// `--no-verify` or an abbreviation of it (`--no-veri`). Prefixes shorter
/// than `--no-v` are ignored: they are ambiguous with every `--no-*` option.
fn is_no_verify(name: &str) -> bool {
    long_matches(name, "no-verify", 4)
}

fn check_generic_no_verify(args: &[String], out: &mut Vec<Violation>) {
    for arg in args {
        if arg == "--" {
            break;
        }
        if let Some(long) = arg.strip_prefix("--") {
            let name = long.split_once('=').map_or(long, |(n, _)| n);
            if is_no_verify(name) {
                out.push(Violation::new(arg.clone(), NO_VERIFY_WHY));
            }
        }
    }
}

/// `git commit`: `--no-verify` / `-n`, aware of options that take values
/// (so `-m -n` or `-mn` is a message, not a flag).
fn check_commit(args: &[String], out: &mut Vec<Violation>) {
    const LONG_WITH_VALUE: &[&str] = &[
        "message",
        "file",
        "author",
        "date",
        "reuse-message",
        "reedit-message",
        "fixup",
        "squash",
        "template",
        "cleanup",
        "trailer",
        "pathspec-from-file",
    ];
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        i += 1;
        if arg == "--" {
            break;
        }
        if let Some(long) = arg.strip_prefix("--") {
            let (name, has_value) = long
                .split_once('=')
                .map_or((long, false), |(n, _)| (n, true));
            if is_no_verify(name) {
                out.push(Violation::new(arg.clone(), NO_VERIFY_WHY));
            }
            if !has_value && LONG_WITH_VALUE.contains(&name) {
                i += 1;
            }
        } else if let Some(cluster) = arg.strip_prefix('-')
            && !cluster.is_empty()
        {
            for (pos, c) in cluster.char_indices() {
                match c {
                    'n' => out.push(Violation::new(
                        format!("-n (--no-verify) in {arg}"),
                        NO_VERIFY_WHY,
                    )),
                    'm' | 'F' | 'C' | 'c' | 't' => {
                        if pos + c.len_utf8() == cluster.len() {
                            i += 1;
                        }
                        break;
                    },
                    // Optional values, only when attached.
                    'u' | 'S' => break,
                    _ => {},
                }
            }
        }
    }
}

/// `git push`.
fn check_push(args: &[String], ctx: &dyn GitContext, out: &mut Vec<Violation>) {
    const DANGEROUS_LONG: &[(&str, usize, &str)] = &[
        ("force", 1, FORCE_WHY),
        ("force-with-lease", 1, FORCE_WHY),
        ("force-if-includes", 1, FORCE_WHY),
        (
            "mirror",
            1,
            "Mirror push force-updates and deletes remote refs",
        ),
        ("all", 1, "Pushing all branches includes protected branches"),
        (
            "branches",
            1,
            "Pushing all branches includes protected branches",
        ),
        ("prune", 1, "Prune can delete remote branches"),
        ("no-verify", 4, NO_VERIFY_WHY),
    ];
    // Matched with abbreviations: taking a value for a repository would turn
    // `push --push-opt x origin` (a bare push) into an explicit refspec.
    const LONG_WITH_VALUE: &[&str] = &[
        "repo",
        "receive-pack",
        "exec",
        "push-option",
        "recurse-submodules",
    ];

    let mut positionals: Vec<&str> = Vec::new();
    let mut repo_option: Option<&str> = None;
    let mut tags = false;
    let mut only_positional = false;
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        i += 1;
        if only_positional || !arg.starts_with('-') || arg == "-" {
            positionals.push(arg);
            continue;
        }
        if arg == "--" {
            only_positional = true;
            continue;
        }
        if let Some(long) = arg.strip_prefix("--") {
            let (name, has_value) = long
                .split_once('=')
                .map_or((long, false), |(n, _)| (n, true));
            let mut flagged = false;
            for &(option, min_len, why) in DANGEROUS_LONG {
                if !flagged && long_matches(name, option, min_len) {
                    out.push(Violation::new(arg.clone(), why));
                    flagged = true;
                }
            }
            // Ambiguous abbreviations are errors, so only unique ones count.
            if long_matches(name, "tags", 2) {
                tags = true;
            } else if long_matches(name, "no-tags", 5) {
                tags = false;
            } else if long_matches(name, "no-repo", 5) {
                repo_option = None;
            } else if long_matches(name, "repo", 3) {
                repo_option = long
                    .split_once('=')
                    .map(|(_, value)| value)
                    .or_else(|| args.get(i).map(String::as_str));
            }
            if !has_value && LONG_WITH_VALUE.iter().any(|o| long_matches(name, o, 1)) {
                i += 1;
            }
        } else {
            let cluster = &arg[1..];
            for (pos, c) in cluster.char_indices() {
                match c {
                    'f' => out.push(Violation::new(format!("-f in {arg}"), FORCE_WHY)),
                    'o' => {
                        if pos + 1 == cluster.len() {
                            i += 1;
                        }
                        break;
                    },
                    _ => {},
                }
            }
        }
    }

    let refspecs = positionals.get(1..).unwrap_or_default();
    let mut branch_cache: Option<Option<String>> = None;
    let mut current_branch = || {
        branch_cache
            .get_or_insert_with(|| ctx.current_branch())
            .clone()
    };

    let remote = positionals.first().copied().or(repo_option);
    let remotes = push_remotes(remote, &mut current_branch, ctx);
    if !refspecs.is_empty() {
        for spec in refspecs {
            check_refspec(spec, "", &mut current_branch, out);
            check_mapped_branch(spec, &remotes, ctx, out);
        }
        return;
    }
    check_mirror_config(&remotes, ctx, out);
    // `--tags` is the refspec `refs/tags/*`: git then uses neither the
    // current branch nor `remote.<name>.push`.
    if !tags {
        check_implicit_push(ctx, &remotes, &mut current_branch, out);
    }
}

/// The remotes a push uses, as far as their configuration matters.
enum Remotes {
    Named(Vec<String>),
    /// Not configured explicitly: any of them.
    Unknown,
}

impl Remotes {
    /// Whether the config key `remote.<name>.<variable>` belongs to one.
    fn include(&self, key: &str) -> bool {
        match self {
            Remotes::Named(names) => normalize_config_key(key)
                .1
                .is_some_and(|name| names.contains(&name)),
            Remotes::Unknown => true,
        }
    }
}

/// Resolve the remote like git does: the argument (a remote, or in recent
/// versions a group `remotes.<name>`), else the configured default.
fn push_remotes(
    remote: Option<&str>,
    current_branch: &mut dyn FnMut() -> Option<String>,
    ctx: &dyn GitContext,
) -> Remotes {
    let configured = || {
        let branch = current_branch();
        let of_branch = |name: &str| {
            let branch = short_branch(branch.as_deref()?);
            ctx.config_get(&format!("branch.{branch}.{name}"))
        };
        of_branch("pushRemote")
            .or_else(|| ctx.config_get("remote.pushDefault"))
            .or_else(|| of_branch("remote"))
    };
    let Some(name) = remote.map(str::to_string).or_else(configured) else {
        return Remotes::Unknown;
    };
    let group = format!("remotes.{name}");
    let mut names = vec![name];
    for (key, value) in ctx.config_get_regexp(r"^remotes\.") {
        if key.eq_ignore_ascii_case(&group) {
            names.extend(value.split_whitespace().map(str::to_string));
        }
    }
    Remotes::Named(names)
}

/// A remote with `mirror = true` turns a push without refspecs into
/// `--mirror`.
fn check_mirror_config(remotes: &Remotes, ctx: &dyn GitContext, out: &mut Vec<Violation>) {
    for (key, value) in ctx.config_get_regexp(r"^remote\..*\.mirror$") {
        if normalize_config_key(&key).2 == "mirror" && remotes.include(&key) && is_truthy(&value) {
            out.push(Violation::new(
                format!("{key}={value}"),
                "Mirror push force-updates and deletes remote refs",
            ));
        }
    }
}

/// `git push <remote> <branch>` (no `:`) does not always push to a branch of
/// the same name: git follows a symbolic ref, applies `remote.<name>.push`,
/// and with `push.default=upstream` uses the branch's upstream.
fn check_mapped_branch(
    spec: &str,
    remotes: &Remotes,
    ctx: &dyn GitContext,
    out: &mut Vec<Violation>,
) {
    let name = spec.strip_prefix('+').unwrap_or(spec);
    if name.contains([':', '*']) || matches!(name, "" | "HEAD" | "@") {
        return;
    }
    let branch = short_branch(name);
    if is_protected(branch) {
        return; // already reported
    }
    let mut hit = |dst: &str, via: &str| {
        if is_protected(dst) {
            out.push(Violation::new(
                format!("push of '{branch}' to '{dst}' ({via})"),
                PROTECTED_WHY,
            ));
        }
    };
    if let Some(target) = ctx.branch_symref(branch) {
        hit(&target, "symbolic ref");
    }
    if let Some(dst) = upstream_push_target(branch, ctx) {
        hit(&dst, "push.default=upstream");
    }
    let full = format!("refs/heads/{branch}");
    for (key, value) in ctx.config_get_regexp(r"^remote\..*\.push$") {
        if !remotes.include(&key) {
            continue;
        }
        let (forced, body) = match value.strip_prefix('+') {
            Some(rest) => (true, rest),
            None => (false, value.as_str()),
        };
        let Some((src, dst)) = body.split_once(':') else {
            continue;
        };
        let mapped = if let Some((prefix, suffix)) = src.split_once('*') {
            if !glob_one_star(src, &full) {
                continue;
            }
            dst.replacen('*', &full[prefix.len()..full.len() - suffix.len()], 1)
        } else if short_branch(src) == branch {
            dst.to_string()
        } else {
            continue;
        };
        if forced {
            out.push(Violation::new(format!("{key}={value}"), FORCE_WHY));
        }
        if is_protected(&mapped) {
            out.push(Violation::new(
                format!("push of '{branch}' to '{mapped}' ({key})"),
                PROTECTED_WHY,
            ));
        }
    }
}

/// The upstream ref `branch` is pushed to when `push.default` is `upstream`
/// (or its old name `tracking`).
fn upstream_push_target(branch: &str, ctx: &dyn GitContext) -> Option<String> {
    let mode = ctx.config_get("push.default")?;
    matches!(mode.as_str(), "upstream" | "tracking")
        .then(|| ctx.config_get(&format!("branch.{branch}.merge")))
        .flatten()
}

/// A bare `git push [<remote>]`: what would it update?
fn check_implicit_push(
    ctx: &dyn GitContext,
    remotes: &Remotes,
    current_branch: &mut dyn FnMut() -> Option<String>,
    out: &mut Vec<Violation>,
) {
    if let Some(branch) = current_branch() {
        if is_protected(&branch) {
            out.push(Violation::new(
                format!("push while on '{branch}'"),
                PROTECTED_WHY,
            ));
            return;
        }
        // `@{push}` below needs a remote-tracking ref; this does not.
        if let Some(dst) = upstream_push_target(short_branch(&branch), ctx)
            && is_protected(&dst)
        {
            out.push(Violation::new(
                format!("push to upstream '{dst}'"),
                PROTECTED_WHY,
            ));
            return;
        }
    }
    if let Some(dest) = ctx.push_destination() {
        let branch = dest.split_once('/').map_or(dest.as_str(), |(_, b)| b);
        if is_protected(branch) {
            out.push(Violation::new(
                format!("push to upstream '{dest}'"),
                PROTECTED_WHY,
            ));
        }
    }
    if ctx
        .config_get("push.default")
        .is_some_and(|v| v.eq_ignore_ascii_case("matching"))
    {
        out.push(Violation::new(
            "push.default=matching",
            "Matching push includes protected branches",
        ));
    }
    for (key, value) in ctx.config_get_regexp(r"^remote\..*\.push$") {
        if normalize_config_key(&key).2 == "push" && remotes.include(&key) {
            check_refspec(&value, &format!(" (from {key})"), current_branch, out);
        }
    }
}

/// Check one refspec. `origin` is appended to messages (config source).
fn check_refspec(
    spec: &str,
    origin: &str,
    current_branch: &mut dyn FnMut() -> Option<String>,
    out: &mut Vec<Violation>,
) {
    let (forced, spec_body) = match spec.strip_prefix('+') {
        Some(rest) => (true, rest),
        None => (false, spec),
    };
    if forced {
        out.push(Violation::new(
            format!("+ refspec '{spec}'{origin}"),
            FORCE_WHY,
        ));
    }
    if spec_body.is_empty() || spec_body == ":" {
        out.push(Violation::new(
            format!("matching refspec '{spec}'{origin}"),
            "Matching push includes protected branches",
        ));
        return;
    }

    let dst = match spec_body.split_once(':') {
        Some((src, "")) => src.to_string(),
        Some((_, dst)) if dst == "HEAD" || dst == "@" => {
            out.push(Violation::new(
                format!("refspec '{spec}'{origin}"),
                "Pushing to the remote HEAD updates its default branch",
            ));
            return;
        },
        Some((_, dst)) => dst.to_string(),
        None if spec_body == "HEAD" || spec_body == "@" => match current_branch() {
            Some(branch) => branch,
            None => return,
        },
        None => spec_body.to_string(),
    };

    let hit = if dst.contains('*') {
        PROTECTED_BRANCHES
            .iter()
            .any(|p| glob_one_star(&dst, p) || glob_one_star(&dst, &format!("refs/heads/{p}")))
    } else {
        is_protected(&dst)
    };
    if hit {
        out.push(Violation::new(
            format!("push to '{dst}' (refspec '{spec}'){origin}"),
            PROTECTED_WHY,
        ));
    }
}

/// `git subtree push [-P <prefix>] <repository> <ref>`.
fn check_subtree(args: &[String], ctx: &dyn GitContext, out: &mut Vec<Violation>) {
    const WITH_VALUE: &[&str] = &[
        "-P",
        "--prefix",
        "-m",
        "--message",
        "-b",
        "--branch",
        "--onto",
        "--annotate",
    ];
    let mut positionals = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        i += 1;
        if arg.starts_with('-') {
            if WITH_VALUE.contains(&arg.as_str()) {
                i += 1;
            }
            continue;
        }
        positionals.push(arg.as_str());
    }
    if let Some(verb) = positionals.iter().position(|p| *p == "push") {
        let mut current = || ctx.current_branch();
        for spec in positionals.iter().skip(verb + 2) {
            check_refspec(spec, " (git subtree push)", &mut current, out);
        }
    }
    check_generic_no_verify(args, out);
}

/// `git config` writes of hook-redirecting keys.
///
/// Like git, option parsing stops at the first non-option: in
/// `git config core.hooksPath --list`, `--list` is the new value.
///
/// A later `--no-<action>` cancels an action (`-l --no-list key value` writes),
/// so after any `--no-*` option the arguments are checked as a write.
fn check_config_write(args: &[String], ctx: &dyn GitContext, out: &mut Vec<Violation>) {
    const READ_OR_REMOVE: &[&str] = &[
        "--get",
        "--get-all",
        "--get-regexp",
        "--get-urlmatch",
        "--get-color",
        "--get-colorbool",
        "-l",
        "--list",
        "--unset",
        "--unset-all",
        "--remove-section",
        "-e",
        "--edit",
    ];
    let mut read_or_remove = false;
    let mut rename = false;
    let mut negated = false;
    let mut rest = args;
    let mut skip_options = |rest: &mut &[String]| {
        while let Some((arg, tail)) = rest.split_first() {
            if !arg.starts_with('-') || arg == "-" {
                break;
            }
            *rest = tail;
            if arg == "--" {
                break;
            }
            read_or_remove |= READ_OR_REMOVE.contains(&arg.as_str());
            negated |= arg.starts_with("--no-");
            // `--ren` is the shortest abbreviation git accepts
            rename |= arg.len() >= 5 && "--rename-section".starts_with(arg.as_str());
            if config_option_takes_value(arg) {
                *rest = rest.get(1..).unwrap_or(&[]);
            }
        }
    };
    skip_options(&mut rest);
    match rest.first().map(String::as_str) {
        Some("set") => {
            rest = &rest[1..];
            skip_options(&mut rest);
            read_or_remove = false;
        },
        Some("rename-section") => {
            rest = &rest[1..];
            skip_options(&mut rest);
            rename = true;
        },
        Some("get" | "list" | "unset" | "remove-section" | "edit") => return,
        _ => {},
    }

    let (Some(key), Some(value)) = (rest.first(), rest.get(1)) else {
        return;
    };
    if rename {
        // Renaming a prepared section writes its keys under the new name.
        let section = value.split('.').next().unwrap_or("").to_ascii_lowercase();
        if matches!(section.as_str(), "core" | "include" | "includeif" | "hook") {
            out.push(Violation::new(
                format!("git config rename-section {key} {value}"),
                HOOKS_WHY,
            ));
        }
    }
    if (negated || !(rename || read_or_remove))
        && let Some(why) = dangerous_config_key(key)
        && !is_checkout_credentials_include(key, value, ctx)
    {
        out.push(Violation::new(format!("git config {key}"), why));
    }
}

/// `git config` options whose value is the next argument (abbreviations
/// included).
fn config_option_takes_value(arg: &str) -> bool {
    const WITH_VALUE: &[&str] = &["file", "blob", "type", "default", "comment", "value", "url"];
    if let Some(name) = arg.strip_prefix("--") {
        return WITH_VALUE.iter().any(|o| long_matches(name, o, 1));
    }
    // `-f` and `-t` take the rest of the cluster, or else the next argument:
    // `-zf <file>` does, `-fset` (a file named "set") does not.
    arg.strip_prefix('-')
        .and_then(|cluster| cluster.split_once(['f', 't']))
        .is_some_and(|(_, attached)| attached.is_empty())
}

/// `git clone -c key=value` writes the key to the new repository's config.
fn check_clone_config(args: &[String], out: &mut Vec<Violation>) {
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        if arg == "--" {
            break;
        }
        let entry = if let Some(long) = arg.strip_prefix("--") {
            match long.split_once('=') {
                Some((name, value)) if long_matches(name, "config", 1) => Some(value),
                None if long_matches(long, "config", 1) => iter.next().map(String::as_str),
                _ => None,
            }
        } else if let Some(cluster) = arg.strip_prefix('-') {
            // `-o`, `-b`, `-u` and `-j` take the rest of the cluster.
            match cluster.find(['c', 'o', 'b', 'u', 'j']) {
                Some(pos) if cluster[pos..].starts_with('c') => match &cluster[pos + 1..] {
                    "" => iter.next().map(String::as_str),
                    value => Some(value),
                },
                _ => None,
            }
        } else {
            None
        };
        if let Some(entry) = entry {
            let key = entry.split_once('=').map_or(entry, |(k, _)| k);
            if let Some(why) = dangerous_config_key(key) {
                out.push(Violation::new(format!("git clone -c {entry}"), why));
            }
        }
    }
}

/// Container-side paths `actions/checkout` pairs with its host-side include.
const CONTAINER_RUNNER_TEMP: &str = "/github/runner_temp/";
const CONTAINER_WORKSPACE: &str = "/github/workspace/";

/// The one config include git-guard lets through: the credentials include
/// that `actions/checkout` (v6+) writes so later steps can fetch/push:
///
/// ```text
/// git config --local includeIf.gitdir:<work>/<repo>/<repo>/.git.path \
///     <work>/_temp/git-credentials-<uuid>.config
/// ```
///
/// plus the `.git/worktrees/*`, submodule (`.git/modules/<name>`), global
/// `include.path` (submodule auth) and container (`/github/workspace` ->
/// `/github/runner_temp`) variants of the same entry. Environment variables
/// such as `CI` or `RUNNER_TEMP` are deliberately not consulted (any process
/// can set them). Instead the entry must have checkout's exact shape:
///
/// - the value and the condition path are absolute Unix paths with no `.`
///   / `..` segments and no backslashes (Linux runners; the file that is
///   checked must be byte-for-byte the file git will include), and the
///   value's file name is `git-credentials-<uuid>.config`;
/// - host form: the file sits in a `_temp` directory whose parent (the
///   runner's `_work` root) contains the `gitdir:` condition path, and the
///   file **exists and defines only `http.<url>.extraheader`** (checkout
///   writes the token before adding the include);
/// - container form: `gitdir:/github/workspace/...` paired with
///   `/github/runner_temp/...`; if that file exists it must pass the same
///   content check.
///
/// An include of such a file cannot redirect hooks at the time it is
/// written. Rewriting the file afterwards is an ordinary file write, which
/// git-guard does not prevent anyway (see "Known limitations").
fn is_checkout_credentials_include(key: &str, value: &str, ctx: &dyn GitContext) -> bool {
    let (section, sub, _) = normalize_config_key(key);
    if !is_plain_absolute(value) {
        return false;
    }
    let Some((dir, file)) = value.rsplit_once('/') else {
        return false;
    };
    if !is_credentials_file_name(file) {
        return false;
    }
    let condition = match (section.as_str(), sub.as_deref()) {
        ("include", None) => None,
        ("includeif", Some(cond)) => {
            let Some(path) = cond.strip_prefix("gitdir:") else {
                return false;
            };
            if !is_plain_absolute(path) {
                return false;
            }
            Some(path)
        },
        _ => return false,
    };

    let content_ok = || {
        ctx.config_file_keys(value).is_some_and(|keys| {
            keys.iter().all(|k| {
                let (section, sub, name) = normalize_config_key(k);
                section == "http" && sub.is_some() && name == "extraheader"
            })
        })
    };

    if value.starts_with(CONTAINER_RUNNER_TEMP) {
        let paired = condition.is_some_and(|c| c.starts_with(CONTAINER_WORKSPACE));
        return paired && (!ctx.file_exists(value) || content_ok());
    }

    let Some(work_root) = dir.strip_suffix("/_temp") else {
        return false;
    };
    if let Some(cond) = condition
        && !cond.starts_with(&format!("{work_root}/"))
    {
        return false;
    }
    content_ok()
}

/// `git-credentials-<uuid>.config` (canonical 8-4-4-4-12 hex UUID).
fn is_credentials_file_name(name: &str) -> bool {
    let Some(uuid) = name
        .strip_prefix("git-credentials-")
        .and_then(|rest| rest.strip_suffix(".config"))
    else {
        return false;
    };
    let groups: Vec<&str> = uuid.split('-').collect();
    groups.len() == 5
        && groups
            .iter()
            .zip([8, 4, 4, 4, 12])
            .all(|(g, len)| g.len() == len && g.chars().all(|c| c.is_ascii_hexdigit()))
}

/// Absolute Unix path without `.`/`..` segments, backslashes, or glob
/// characters other than checkout's trailing `/*` (worktrees condition).
fn is_plain_absolute(path: &str) -> bool {
    let body = path.strip_suffix("/*").unwrap_or(path);
    path.starts_with('/')
        && !body.contains(['\\', '*', '?', '['])
        && !path.split('/').any(|seg| seg == ".." || seg == ".")
}

fn is_protected(branch: &str) -> bool {
    PROTECTED_BRANCHES.contains(&short_branch(branch))
}

/// `refs/heads/x` / `heads/x` -> `x`.
fn short_branch(name: &str) -> &str {
    name.strip_prefix("refs/heads/")
        .or_else(|| name.strip_prefix("heads/"))
        .unwrap_or(name)
}

/// Git booleans: any non-zero number is true, as is a key without a value.
fn is_truthy(value: &str) -> bool {
    !matches!(
        value.to_ascii_lowercase().as_str(),
        "false" | "no" | "off" | "0"
    )
}

/// Match `text` against a pattern with at most one `*` (git refspec globs).
fn glob_one_star(pattern: &str, text: &str) -> bool {
    match pattern.split_once('*') {
        Some((prefix, suffix)) => {
            text.len() >= prefix.len() + suffix.len()
                && text.starts_with(prefix)
                && text.ends_with(suffix)
        },
        None => pattern == text,
    }
}

/// Core git commands, which can never be aliases.
///
/// Commands that some installations lack are left out, because there an
/// alias of that name works: separately packaged ones (`gui`, `citool`,
/// `send-email`, `instaweb`, `subtree`, `http-push`), recent ones (`hook`,
/// `diagnose`, `replay`, `refs`, `backfill`, `diff-pairs`), and deprecated
/// ones that new versions let aliases replace (`whatchanged`).
fn is_builtin(name: &str) -> bool {
    const BUILTINS: &[&str] = &[
        "add",
        "am",
        "annotate",
        "apply",
        "archive",
        "bisect",
        "blame",
        "branch",
        "bugreport",
        "bundle",
        "cat-file",
        "check-attr",
        "check-ignore",
        "check-mailmap",
        "check-ref-format",
        "checkout",
        "checkout-index",
        "cherry",
        "cherry-pick",
        "clean",
        "clone",
        "column",
        "commit",
        "commit-graph",
        "commit-tree",
        "config",
        "count-objects",
        "credential",
        "credential-cache",
        "credential-store",
        "describe",
        "diff",
        "diff-files",
        "diff-index",
        "diff-tree",
        "difftool",
        "fast-export",
        "fast-import",
        "fetch",
        "fetch-pack",
        "filter-branch",
        "fmt-merge-msg",
        "for-each-ref",
        "for-each-repo",
        "format-patch",
        "fsck",
        "fsck-objects",
        "gc",
        "get-tar-commit-id",
        "grep",
        "hash-object",
        "help",
        "http-backend",
        "index-pack",
        "init",
        "init-db",
        "interpret-trailers",
        "log",
        "ls-files",
        "ls-remote",
        "ls-tree",
        "mailinfo",
        "mailsplit",
        "maintenance",
        "merge",
        "merge-base",
        "merge-file",
        "merge-index",
        "merge-one-file",
        "merge-tree",
        "mergetool",
        "mktag",
        "mktree",
        "multi-pack-index",
        "mv",
        "name-rev",
        "notes",
        "pack-objects",
        "pack-refs",
        "patch-id",
        "prune",
        "prune-packed",
        "pull",
        "push",
        "range-diff",
        "read-tree",
        "rebase",
        "receive-pack",
        "reflog",
        "remote",
        "repack",
        "replace",
        "request-pull",
        "rerere",
        "reset",
        "restore",
        "rev-list",
        "rev-parse",
        "revert",
        "rm",
        "send-pack",
        "shortlog",
        "show",
        "show-branch",
        "show-index",
        "show-ref",
        "sparse-checkout",
        "stage",
        "stash",
        "status",
        "stripspace",
        "submodule",
        "switch",
        "symbolic-ref",
        "tag",
        "unpack-file",
        "unpack-objects",
        "update-index",
        "update-ref",
        "update-server-info",
        "upload-archive",
        "upload-pack",
        "var",
        "verify-commit",
        "verify-pack",
        "verify-tag",
        "version",
        "worktree",
        "write-tree",
    ];
    BUILTINS.contains(&name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[derive(Default, Clone)]
    struct Fake {
        aliases: HashMap<String, String>,
        /// Every option passed to `enter`, shared by the entered contexts.
        context: std::rc::Rc<std::cell::RefCell<Vec<String>>>,
        /// Other repositories: option or variable value -> branch there.
        elsewhere: HashMap<String, &'static str>,
        branch: Option<String>,
        push_dest: Option<String>,
        config: HashMap<String, String>,
        regexp: Vec<(String, String)>,
        setgid: bool,
        /// Existing config files: path -> key names.
        files: HashMap<String, Vec<String>>,
    }

    impl GitContext for Fake {
        fn aliases(&self, name: &str) -> Vec<String> {
            self.aliases.get(name).cloned().into_iter().collect()
        }
        fn enter(&self, opts: &[String], env: &[(String, String)]) -> Box<dyn GitContext + '_> {
            self.context.borrow_mut().extend_from_slice(opts);
            let mut there = self.clone();
            for place in opts.iter().chain(env.iter().map(|(_, value)| value)) {
                let place = place.strip_prefix("--git-dir=").unwrap_or(place);
                if let Some(branch) = self.elsewhere.get(place) {
                    there.branch = Some(branch.to_string());
                    there.push_dest = None;
                }
            }
            Box::new(there)
        }
        fn shells(&self, site: ShellSite) -> Vec<Box<dyn GitContext + '_>> {
            match site {
                ShellSite::TopLevel => vec![Box::new(self.clone())],
                ShellSite::Submodules { .. } => {
                    vec![self.enter(&["submodule".to_string()], &[])]
                },
            }
        }
        fn is_reachable(&self) -> bool {
            self.context
                .borrow()
                .last()
                .is_none_or(|dir| dir != "nowhere")
        }
        fn config_paths(&self, _key: &str) -> Vec<String> {
            self.elsewhere.keys().cloned().collect()
        }
        fn is_git_command(&self, name: &str) -> bool {
            name == "lfs"
        }
        fn branch_symref(&self, branch: &str) -> Option<String> {
            (branch == "sym").then(|| "refs/heads/main".to_string())
        }
        fn current_branch(&self) -> Option<String> {
            self.branch.clone()
        }
        fn push_destination(&self) -> Option<String> {
            self.push_dest.clone()
        }
        fn config_get(&self, key: &str) -> Option<String> {
            self.config.get(key).cloned()
        }
        fn config_get_regexp(&self, _pattern: &str) -> Vec<(String, String)> {
            self.regexp.clone()
        }
        fn setgid_elevated(&self) -> bool {
            self.setgid
        }
        fn file_exists(&self, path: &str) -> bool {
            self.files.contains_key(path)
        }
        fn config_file_keys(&self, path: &str) -> Option<Vec<String>> {
            self.files.get(path).filter(|k| !k.is_empty()).cloned()
        }
    }

    fn feature() -> Fake {
        Fake {
            branch: Some("feature".into()),
            push_dest: Some("origin/feature".into()),
            ..Fake::default()
        }
    }

    fn run_with(ctx: &Fake, env: &[(&str, &str)], args: &[&str]) -> Vec<Violation> {
        let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        let env: Vec<(String, String)> = env
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        check(&cli::parse(&args), &env, ctx)
    }

    fn blocked(args: &[&str]) -> bool {
        !run_with(&feature(), &[], args).is_empty()
    }

    fn assert_blocked(cases: &[&[&str]]) {
        for args in cases {
            assert!(blocked(args), "expected block: git {}", args.join(" "));
        }
    }

    fn assert_allowed(cases: &[&[&str]]) {
        for args in cases {
            let v = run_with(&feature(), &[], args);
            assert!(
                v.is_empty(),
                "expected allow: git {} -> {v:?}",
                args.join(" ")
            );
        }
    }

    // ---- force push -------------------------------------------------------

    #[test]
    fn force_flags_blocked() {
        assert_blocked(&[
            &["push", "--force"],
            &["push", "-f"],
            &["push", "--force-with-lease"],
            &["push", "--force-with-lease=main:abc123"],
            &["push", "--force-if-includes"],
            &["push", "origin", "feature", "--force"],
        ]);
    }

    #[test]
    fn force_in_short_clusters_blocked() {
        assert_blocked(&[
            &["push", "-uf", "origin", "feature"],
            &["push", "-fu", "origin", "feature"],
            &["push", "-qvf"],
        ]);
        // `-o` takes a value: `-of` is push-option "f", not force.
        assert_allowed(&[&["push", "-of", "origin", "feature"]]);
        assert_allowed(&[&["push", "-o", "ci.skip", "origin", "feature"]]);
    }

    #[test]
    fn abbreviated_long_options_blocked() {
        assert_blocked(&[
            &["push", "--forc"],
            &["push", "--for"],
            &["push", "--force-w"],
            &["push", "--force-wi=main"],
            &["push", "--mirr"],
            &["push", "--no-verif"],
            &["push", "--no-ve"],
            &["commit", "--no-veri", "-m", "x"],
        ]);
        // Unrelated options that share a prefix are fine.
        assert_allowed(&[&["push", "--follow-tags", "origin", "feature"]]);
    }

    #[test]
    fn plus_refspecs_blocked() {
        assert_blocked(&[
            &["push", "origin", "+feature"],
            &["push", "origin", "+HEAD:feature"],
            &["push", "origin", "+refs/heads/x:refs/heads/x"],
        ]);
    }

    #[test]
    fn mirror_all_prune_blocked() {
        assert_blocked(&[
            &["push", "--mirror"],
            &["push", "--all", "origin"],
            &["push", "--branches", "origin"],
            &["push", "--prune", "origin", "refs/heads/*:refs/heads/*"],
        ]);
    }

    #[test]
    fn force_on_other_commands_is_fine() {
        assert_allowed(&[
            &["checkout", "--force", "feature"],
            &["clean", "-f"],
            &["fetch", "origin", "+refs/heads/*:refs/remotes/origin/*"],
            &["branch", "-f", "x", "HEAD"],
        ]);
    }

    // ---- global options ---------------------------------------------------

    #[test]
    fn global_options_before_push_do_not_hide_it() {
        assert_blocked(&[
            &["-C", "/tmp", "push", "--force"],
            &["-c", "user.name=x", "push", "-f"],
            &["--git-dir", "/r/.git", "push", "origin", "main"],
            &["--work-tree=/r", "--no-pager", "push", "--force"],
            &["--", "push", "-f"],
        ]);
    }

    // ---- no-verify / hooks ------------------------------------------------

    #[test]
    fn no_verify_blocked_everywhere() {
        assert_blocked(&[
            &["commit", "--no-verify", "-m", "x"],
            &["commit", "-n", "-m", "x"],
            &["commit", "-anm", "x"],
            &["commit", "-an", "-m", "x"],
            &["push", "--no-verify"],
            &["merge", "--no-verify", "feature"],
            &["rebase", "--no-verify", "main"],
            &["am", "--no-verify", "x.patch"],
            &["am", "-n", "x.patch"],
            &["am", "-3n", "x.patch"],
            &["am", "-C", "1", "-sn", "x.patch"],
            &["pull", "--no-verify"],
        ]);
    }

    #[test]
    fn commit_message_values_are_not_flags() {
        assert_allowed(&[
            &["commit", "-m", "-n"],
            &["commit", "-mn"],
            &["commit", "-m", "--no-verify"],
            &["commit", "--message", "--no-verify"],
            &["commit", "-F", "-n"],
            &["commit", "--", "-n"],
        ]);
    }

    #[test]
    fn short_n_is_not_no_verify_elsewhere() {
        assert_allowed(&[
            &["log", "-n", "5"],
            &["cherry-pick", "-n", "abc123"],
            &["revert", "-n", "abc123"],
            &["merge", "-n", "feature"],
            &["push", "-n", "origin", "feature"],
            &["clean", "-n"],
            &["rebase", "-n", "main"],
            // Values, not flags.
            &["am", "-Cn", "x.patch"],
            &["am", "-S-n", "x.patch"],
            &["am", "--", "-n"],
        ]);
    }

    #[test]
    fn hooks_path_injection_blocked() {
        assert_blocked(&[
            &["-c", "core.hooksPath=/dev/null", "commit", "-m", "x"],
            &["-c", "CORE.HOOKSPATH=/dev/null", "commit", "-m", "x"],
            &["--config-env=core.hooksPath=EMPTY", "push"],
            &["-c", "include.path=/tmp/evil", "commit"],
            &["-c", "includeIf.gitdir:/.path=/tmp/evil", "commit"],
        ]);
    }

    #[test]
    fn env_config_injection_blocked() {
        let ctx = feature();
        let v = run_with(
            &ctx,
            &[
                ("GIT_CONFIG_COUNT", "1"),
                ("GIT_CONFIG_KEY_0", "core.hooksPath"),
                ("GIT_CONFIG_VALUE_0", "/dev/null"),
            ],
            &["commit", "-m", "x"],
        );
        assert_eq!(v.len(), 1);
        let v = run_with(
            &ctx,
            &[("GIT_CONFIG_PARAMETERS", "'core.hooksPath'='/dev/null'")],
            &["commit", "-m", "x"],
        );
        assert_eq!(v.len(), 1);
        let v = run_with(
            &ctx,
            &[(
                "GIT_CONFIG_PARAMETERS",
                "'core.hookspath=/x' 'user.name'='y'",
            )],
            &["status"],
        );
        assert_eq!(v.len(), 1);
        // Harmless injected config is fine.
        let v = run_with(
            &ctx,
            &[("GIT_CONFIG_PARAMETERS", "'user.name'='bot'")],
            &["commit", "-m", "x"],
        );
        assert!(v.is_empty());
    }

    #[test]
    fn config_writes_of_hooks_path_blocked() {
        assert_blocked(&[
            &["config", "core.hooksPath", "/dev/null"],
            &["config", "--local", "core.hooksPath", "/dev/null"],
            &["config", "set", "core.hooksPath", "/dev/null"],
            &["config", "--add", "include.path", "/tmp/x"],
            &["config", "-f", ".git/config", "core.hooksPath", "x"],
        ]);
        assert_allowed(&[
            &["config", "core.hooksPath"],
            &["config", "--get", "core.hooksPath"],
            &["config", "--unset", "core.hooksPath"],
            &["config", "get", "core.hooksPath"],
            &["config", "user.name", "Bot"],
            &["config", "--list"],
        ]);
    }

    // ---- actions/checkout credentials include -----------------------------

    const WORK: &str = "/home/r/actions-runner/_work";
    const UUID: &str = "017bdb8e-fe97-480e-8976-8c4513bde9b0";

    fn cred() -> String {
        format!("{WORK}/_temp/git-credentials-{UUID}.config")
    }

    fn ctr_cred() -> String {
        format!("/github/runner_temp/git-credentials-{UUID}.config")
    }

    fn runner(files: &[(String, &[&str])]) -> Fake {
        let mut ctx = feature();
        for (path, keys) in files {
            ctx.files
                .insert(path.clone(), keys.iter().map(|k| k.to_string()).collect());
        }
        ctx
    }

    const TOKEN_KEYS: &[&str] = &["http.https://github.com/.extraheader"];

    fn check_strs(ctx: &Fake, args: &[String]) -> Vec<Violation> {
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        run_with(ctx, &[], &args)
    }

    fn sv(args: &[&str]) -> Vec<String> {
        args.iter().map(|s| s.to_string()).collect()
    }

    /// The exact commands actions/checkout v6/v7 issues (src/git-auth-helper.ts).
    #[test]
    fn checkout_credentials_include_allowed() {
        let ctx = runner(&[(cred(), TOKEN_KEYS)]);
        let (cred, ctr) = (cred(), ctr_cred());
        let host = format!("includeIf.gitdir:{WORK}/repo/repo/.git.path");
        let host_wt = format!("includeIf.gitdir:{WORK}/repo/repo/.git/worktrees/*.path");
        let sub = format!("includeIf.gitdir:{WORK}/repo/repo/.git/modules/lib.path");
        let sub_cfg = format!("{WORK}/repo/repo/.git/modules/lib/config");
        let cases = [
            sv(&["config", "--local", &host, &cred]),
            sv(&["config", "--local", &host_wt, &cred]),
            sv(&[
                "config",
                "--local",
                "includeIf.gitdir:/github/workspace/.git.path",
                &ctr,
            ]),
            sv(&[
                "config",
                "--local",
                "includeIf.gitdir:/github/workspace/.git/worktrees/*.path",
                &ctr,
            ]),
            sv(&["config", "--file", &sub_cfg, &sub, &cred]),
            sv(&["config", "--global", "include.path", &cred]),
        ];
        for args in &cases {
            let v = check_strs(&ctx, args);
            assert!(
                v.is_empty(),
                "expected allow: git {} -> {v:?}",
                args.join(" ")
            );
        }
    }

    #[test]
    fn credentials_include_lookalikes_blocked() {
        let cred = cred();
        let host = format!("includeIf.gitdir:{WORK}/repo/repo/.git.path");
        let evil =
            format!("{WORK}/_temp/git-credentials-017bdb8e-fe97-480e-8976-8c4513bde9b1.config");
        let nested =
            format!("{WORK}/_temp/git-credentials-017bdb8e-fe97-480e-8976-8c4513bde9b2.config");
        let missing =
            format!("{WORK}/_temp/git-credentials-00000000-0000-0000-0000-000000000000.config");
        let outside = format!("/tmp/_temp/git-credentials-{UUID}.config");
        let ctx = runner(&[
            (cred.clone(), TOKEN_KEYS),
            (
                evil.clone(),
                &["http.https://github.com/.extraheader", "core.hookspath"],
            ),
            (nested.clone(), &["include.path"]),
            (outside.clone(), TOKEN_KEYS),
        ]);
        let cases = [
            // file redirects hooks or nests another include
            sv(&["config", &host, &evil]),
            sv(&["config", &host, &nested]),
            // file does not exist yet (could be planted later)
            sv(&["config", &host, &missing]),
            // wrong file names
            sv(&["config", &host, &format!("{WORK}/_temp/hooks.config")]),
            sv(&[
                "config",
                &host,
                &format!("{WORK}/_temp/git-credentials-xyz.config"),
            ]),
            // relative, traversal, home-relative values
            sv(&[
                "config",
                &host,
                &format!("_temp/git-credentials-{UUID}.config"),
            ]),
            sv(&[
                "config",
                &host,
                &format!("{WORK}/_temp/../_temp/git-credentials-{UUID}.config"),
            ]),
            sv(&[
                "config",
                &host,
                &format!("~/_temp/git-credentials-{UUID}.config"),
            ]),
            // backslash: the checked path must be the included path
            sv(&[
                "config",
                &host,
                &format!("{WORK}\\x/_temp/git-credentials-{UUID}.config"),
            ]),
            sv(&[
                "config",
                &format!("includeIf.gitdir:{WORK}/**/.git.path"),
                &cred,
            ]),
            // credentials file outside the runner root that holds the repo
            sv(&["config", &host, &outside]),
            // other include conditions and keys
            sv(&["config", "includeIf.onbranch:main.path", &cred]),
            sv(&["config", "includeIf.gitdir/i:/x/.git.path", &cred]),
            sv(&["config", "includeIf.gitdir:repo/.git.path", &cred]),
            sv(&[
                "config",
                &format!("includeIf.gitdir:{WORK}/../x/.git.path"),
                &cred,
            ]),
            sv(&["config", "core.hooksPath", &cred]),
            // container value paired with a host gitdir, and vice versa
            sv(&["config", &host, &ctr_cred()]),
            sv(&[
                "config",
                "includeIf.gitdir:/github/workspace/.git.path",
                &outside,
            ]),
        ];
        for args in &cases {
            assert!(
                !check_strs(&ctx, args).is_empty(),
                "expected block: git {}",
                args.join(" ")
            );
        }
        // -c injection of the same include stays blocked.
        let inject = format!("{host}={cred}");
        assert!(!run_with(&ctx, &[], &["-c", &inject, "fetch"]).is_empty());
    }

    #[test]
    fn credentials_include_file_content_is_checked() {
        let ctr = ctr_cred();
        let ctx = runner(&[(ctr.clone(), &["core.hookspath"])]);
        let args = sv(&[
            "config",
            "includeIf.gitdir:/github/workspace/.git.path",
            &ctr,
        ]);
        assert!(!check_strs(&ctx, &args).is_empty());

        let cred = cred();
        let empty = runner(&[(cred.clone(), &[])]);
        let host = format!("includeIf.gitdir:{WORK}/repo/repo/.git.path");
        assert!(!check_strs(&empty, &sv(&["config", &host, &cred])).is_empty());
    }

    // ---- protected branches -----------------------------------------------

    #[test]
    fn explicit_protected_targets_blocked() {
        assert_blocked(&[
            &["push", "origin", "main"],
            &["push", "origin", "master"],
            &["push", "origin", "HEAD:main"],
            &["push", "origin", "feature:refs/heads/main"],
            &["push", "origin", "refs/heads/main"],
            &["push", "origin", "heads/main"],
            &["push", "origin", ":main"],
            &["push", "origin", "--delete", "main"],
            &["push", "-u", "origin", "main"],
            &["push", "origin", "feature", "main"],
            &["push", "origin", "main:"],
            &["push", "https://github.com/o/r.git", "x:main"],
            &["push", "origin", "refs/heads/*:refs/heads/*"],
            &["push", "origin", "feature:HEAD"],
            &["push", "origin", ":"],
            &["push", "--repo", "origin", "origin", "--", "main"],
        ]);
    }

    #[test]
    fn feature_pushes_allowed() {
        assert_allowed(&[
            &["push", "origin", "feature"],
            &["push", "-u", "origin", "feature"],
            &["push", "origin", "HEAD"],
            &["push", "origin", "HEAD:feature"],
            &["push", "origin", "--delete", "old-branch"],
            &["push", "origin", "main-fix"],
            &["push", "origin", "origin/main"],
            &["push", "origin", "v1.0.0"],
            &["push", "--tags", "origin"],
            &["push", "origin"],
            &["push"],
            &["push", "--push-option", "main", "origin", "feature"],
        ]);
    }

    #[test]
    fn head_resolves_to_current_branch() {
        let ctx = Fake {
            branch: Some("main".into()),
            ..Fake::default()
        };
        assert!(!run_with(&ctx, &[], &["push", "origin", "HEAD"]).is_empty());
        assert!(!run_with(&ctx, &[], &["push", "origin", "@"]).is_empty());
        assert!(!run_with(&ctx, &[], &["push"]).is_empty());
        assert!(!run_with(&ctx, &[], &["push", "origin"]).is_empty());
    }

    #[test]
    fn upstream_tracking_protected_branch_blocked() {
        let ctx = Fake {
            branch: Some("feature".into()),
            push_dest: Some("origin/main".into()),
            ..Fake::default()
        };
        assert!(!run_with(&ctx, &[], &["push"]).is_empty());
        // Explicit feature refspec does not use the upstream.
        assert!(run_with(&ctx, &[], &["push", "origin", "feature"]).is_empty());
    }

    #[test]
    fn push_config_checked_for_bare_push() {
        let matching = Fake {
            config: HashMap::from([("push.default".into(), "matching".into())]),
            ..feature()
        };
        assert!(!run_with(&matching, &[], &["push"]).is_empty());

        let forced_cfg = Fake {
            regexp: vec![(
                "remote.origin.push".into(),
                "+refs/heads/*:refs/heads/*".into(),
            )],
            ..feature()
        };
        assert!(!run_with(&forced_cfg, &[], &["push", "origin"]).is_empty());

        let mirror = Fake {
            regexp: vec![("remote.origin.mirror".into(), "true".into())],
            ..feature()
        };
        assert!(!run_with(&mirror, &[], &["push"]).is_empty());

        let benign = Fake {
            regexp: vec![(
                "remote.origin.push".into(),
                "refs/heads/feature:refs/heads/feature".into(),
            )],
            ..feature()
        };
        assert!(run_with(&benign, &[], &["push"]).is_empty());
    }

    #[test]
    fn plumbing_push_blocked() {
        assert_blocked(&[
            &["send-pack", "--force", "origin", "main"],
            &["send-pack", "origin", "feature"],
            &["http-push", "https://x/r.git", "main"],
            &["subtree", "push", "-P", "lib", "origin", "main"],
            &["subtree", "push", "--prefix", "lib", "origin", "+feature"],
        ]);
        assert_allowed(&[&["subtree", "push", "-P", "lib", "origin", "lib-split"]]);
    }

    // ---- aliases ----------------------------------------------------------

    #[test]
    fn aliases_are_expanded() {
        let ctx = Fake {
            aliases: HashMap::from([
                ("p".into(), "push --force".into()),
                ("pm".into(), "push origin main".into()),
                ("pp".into(), "p".into()),
                ("ci".into(), "commit --no-verify".into()),
                ("st".into(), "status -sb".into()),
                ("loop".into(), "loop".into()),
            ]),
            ..feature()
        };
        assert!(!run_with(&ctx, &[], &["p"]).is_empty());
        assert!(!run_with(&ctx, &[], &["pm"]).is_empty());
        assert!(!run_with(&ctx, &[], &["pp", "origin", "x"]).is_empty());
        assert!(!run_with(&ctx, &[], &["ci", "-m", "x"]).is_empty());
        assert!(!run_with(&ctx, &[], &["-C", "/r", "p"]).is_empty());
        assert!(run_with(&ctx, &[], &["st"]).is_empty());
        assert!(run_with(&ctx, &[], &["loop"]).is_empty());
        assert!(run_with(&ctx, &[], &["unknown-cmd"]).is_empty());
    }

    #[test]
    fn builtins_are_never_alias_expanded() {
        let ctx = Fake {
            aliases: HashMap::from([("status".into(), "push --force".into())]),
            ..feature()
        };
        assert!(run_with(&ctx, &[], &["status"]).is_empty());
    }

    #[test]
    fn harmless_shell_aliases_blocked_only_when_setgid() {
        let mut ctx = Fake {
            aliases: HashMap::from([("x".into(), "!git log --oneline | head".into())]),
            ..feature()
        };
        assert!(run_with(&ctx, &[], &["x"]).is_empty());
        ctx.setgid = true;
        assert!(!run_with(&ctx, &[], &["x"]).is_empty());
    }

    /// Git prepends its exec path to PATH, so the inner `git` is the real one.
    #[test]
    fn git_commands_in_shell_text_are_checked() {
        for text in [
            "!git push --force",
            "!git push",
            "!cd sub && /usr/bin/git push -f origin x",
            "!f() { git push \"$@\"; }; f",
            "!sh -c 'git push --force'",
        ] {
            let ctx = Fake {
                aliases: HashMap::from([("x".into(), text.into())]),
                ..feature()
            };
            assert!(
                !run_with(&ctx, &[], &["x", "origin", "main"]).is_empty(),
                "{text}"
            );
        }
        assert_blocked(&[
            &["submodule", "foreach", "git push --force"],
            &["submodule", "foreach", "--recursive", "git", "push", "-f"],
            &["bisect", "run", "git", "push", "-f"],
            &["rebase", "-x", "git push origin HEAD:main", "HEAD~1"],
            &["rebase", "--exec=git commit --no-verify", "HEAD~1"],
            &["rebase", "--exe=git push -f", "HEAD~1"],
            &["rebase", "-ix", "git push -f origin x", "HEAD~1"],
            &["rebase", "-ixgit push -f origin x", "HEAD~1"],
            &["rebase", "-s", "ort", "-qix", "git push -f", "HEAD~1"],
            &["submodule", "foreach", "git push", "--force"],
            &["submodule", "foreach", "git push $1 #", "--force"],
            &["bisect", "run", "sh", "-c", "git push \"$@\"", "-", "-f"],
            &["for-each-repo", "--config=a.b", "push", "--force"],
            &["for-each-repo", "--config", "a.b", "--", "push", "--force"],
        ]);
        assert_allowed(&[
            &["submodule", "foreach", "git status"],
            &["bisect", "run", "cargo", "test"],
            &["rebase", "-x", "cargo test", "HEAD~2"],
            &["rebase", "-ix", "cargo test", "HEAD~2"],
            // The strategy is called "x...".
            &["rebase", "-sxgit push -f", "HEAD~2"],
            &["for-each-repo", "--config=a.b", "fetch"],
        ]);
    }

    #[test]
    fn aliases_with_global_options_are_parsed() {
        let ctx = Fake {
            aliases: HashMap::from([
                ("fp".into(), "--no-pager push --force".into()),
                ("nh".into(), "-c core.hooksPath=/dev/null commit".into()),
                ("mp".into(), "-c push.default=matching push".into()),
            ]),
            ..feature()
        };
        assert!(!run_with(&ctx, &[], &["fp"]).is_empty());
        assert!(!run_with(&ctx, &[], &["nh", "-m", "x"]).is_empty());
        // Options from the alias reach later config queries.
        run_with(&ctx, &[], &["mp"]);
        assert!(
            ctx.context
                .borrow()
                .contains(&"push.default=matching".to_string())
        );
    }

    #[test]
    fn optional_commands_can_be_aliases() {
        for name in ["gui", "send-email", "whatchanged", "subtree"] {
            let ctx = Fake {
                aliases: HashMap::from([(name.into(), "push --force".into())]),
                ..feature()
            };
            assert!(!run_with(&ctx, &[], &[name]).is_empty(), "{name}");
        }
        // An installed git-subtree wins over a harmless-looking alias.
        let ctx = Fake {
            aliases: HashMap::from([("subtree".into(), "status".into())]),
            ..feature()
        };
        let args = ["subtree", "push", "-P", "lib", "origin", "main"];
        assert!(!run_with(&ctx, &[], &args).is_empty());
    }

    #[test]
    fn autocorrect_cannot_guess_a_push() {
        let with = |value: &str| Fake {
            config: HashMap::from([("help.autocorrect".into(), value.into())]),
            ..feature()
        };
        for value in ["immediate", "1", "20", "-1", "prompt"] {
            assert!(!run_with(&with(value), &[], &["pussh", "-f"]).is_empty());
            assert!(run_with(&with(value), &[], &["lfs", "ls-files"]).is_empty());
        }
        for value in ["0", "never", "show"] {
            assert!(run_with(&with(value), &[], &["pussh", "-f"]).is_empty());
        }
    }

    #[test]
    fn explicit_branch_mapped_to_protected_branch_blocked() {
        assert_blocked(&[&["push", "origin", "sym"]]);
        let upstream = |mode: &str| Fake {
            config: HashMap::from([
                ("push.default".into(), mode.into()),
                ("branch.feature.merge".into(), "refs/heads/main".into()),
            ]),
            ..feature()
        };
        for mode in ["upstream", "tracking"] {
            let ctx = upstream(mode);
            assert!(!run_with(&ctx, &[], &["push", "origin", "feature"]).is_empty());
            assert!(!run_with(&ctx, &[], &["push"]).is_empty());
            assert!(run_with(&ctx, &[], &["push", "origin", "feature:feature"]).is_empty());
        }
        assert!(run_with(&upstream("simple"), &[], &["push", "origin", "feature"]).is_empty());

        for (value, bad) in [
            ("refs/heads/feature:refs/heads/main", true),
            ("+refs/heads/*:refs/heads/*", true),
            ("refs/heads/feat*:refs/heads/x/*", false),
            ("refs/heads/other:refs/heads/main", false),
        ] {
            let ctx = Fake {
                regexp: vec![("remote.origin.push".into(), value.into())],
                ..feature()
            };
            let v = run_with(&ctx, &[], &["push", "origin", "feature"]);
            assert_eq!(!v.is_empty(), bad, "{value}: {v:?}");
        }
    }

    #[test]
    fn option_values_do_not_turn_a_bare_push_into_an_explicit_one() {
        let ctx = Fake {
            branch: Some("main".into()),
            ..Fake::default()
        };
        for args in [
            &["push", "--push-opt", "x", "origin"][..],
            &["push", "--recurse-submodules", "check", "origin"],
            &["push", "--shallow", "x"],
        ] {
            assert!(!run_with(&ctx, &[], args).is_empty(), "{args:?}");
        }
    }

    #[test]
    fn config_write_disguises_blocked() {
        assert_blocked(&[
            &["config", "core.hooksPath", "--list"],
            &["config", "--fil", ".git/config", "core.hooksPath", "x"],
            &["config", "--commen", "--list", "core.hooksPath", "x"],
            &["config", "-t", "path", "core.hooksPath", "x"],
            &["config", "-zt", "path", "core.hooksPath", "x"],
            &["config", "-zf", ".git/config", "core.hooksPath", "x"],
            &["config", "-f.git/config", "core.hooksPath", "x"],
            &["config", "-fset", "core.hooksPath", "x"],
            &["config", "-tpath", "core.hooksPath", "x"],
            &["config", "set", "-t", "path", "core.hooksPath", "x"],
            &["config", "--", "core.hooksPath", "x"],
            &["config", "set", "--all", "core.hooksPath", "x"],
            &["config", "-l", "--no-list", "core.hooksPath", "x"],
            &["config", "--list", "--no-lis", "core.hooksPath", "x"],
            &["config", "--unset", "--no-unset", "core.hooksPath", "x"],
            &["config", "--get", "--no-get", "include.path", "x"],
            &[
                "config",
                "--rename-section",
                "--no-rename-section",
                "core.hooksPath",
                "x",
            ],
            &["config", "--no-includes", "--rename-section", "foo", "core"],
            &["config", "--rename-section", "foo", "core"],
            &["config", "--ren", "foo", "core"],
            &["config", "--rena", "foo", "core"],
            &["config", "rename-section", "foo", "includeIf.gitdir:/x"],
            &["config", "hook.lint.enabled", "false"],
            &["config", "hook.pre-push.enabled", "false"],
            &["-c", "hook.pre-commit.enabled=false", "commit", "-m", "x"],
            &["clone", "-c", "core.hooksPath=/x", "url"],
            &["clone", "-qccore.hooksPath=/x", "url"],
            &["clone", "--conf=include.path=/x", "url"],
            &["clone", "--config", "core.hooksPath=/x", "url"],
        ]);
        assert_allowed(&[
            &["config", "user.name", "core.hooksPath"],
            &["config", "--get-regexp", "core.hooksPath", "x"],
            &["config", "--no-includes", "--get", "core.hooksPath"],
            &["config", "-l", "--no-list", "user.name", "x"],
            &["config", "-t", "path", "--get", "core.hooksPath", "x"],
            &["config", "-zf", "x", "user.name", "core.hooksPath"],
            &["config", "unset", "core.hooksPath"],
            &["config", "--rename-section", "branch.a", "branch.b"],
            &["config", "--ren", "branch.a", "branch.b"],
            &["clone", "-c", "core.autocrlf=false", "-b", "c", "url"],
        ]);
    }

    #[test]
    fn env_config_key_with_equals_in_subsection_blocked() {
        let env = [(
            "GIT_CONFIG_PARAMETERS",
            "'includeIf.gitdir:/a=b/.path'='/x'",
        )];
        assert!(!run_with(&feature(), &env, &["status"]).is_empty());
    }

    /// The argument list built by `push_git()` in git's remote-curl.c.
    #[test]
    fn stateless_send_pack_is_gits_own_http_push() {
        const URL: &str = "https://x/r/";
        assert_allowed(&[
            &[
                "send-pack",
                "--stateless-rpc",
                "--helper-status",
                "--thin",
                "--no-progress",
                URL,
                "--stdin",
            ],
            &[
                "send-pack",
                "--stateless-rpc",
                "--helper-status",
                "--thin",
                "--dry-run",
                "--signed=if-asked",
                "--atomic",
                "--quiet",
                "--push-option=ci.skip",
                "--progress",
                URL,
                "--stdin",
            ],
        ]);
        assert_blocked(&[
            &[
                "send-pack",
                "--stateless-rpc",
                "--no-stateless-rpc",
                "--force",
                URL,
                "x:main",
            ],
            &[
                "send-pack",
                "--stateless-rpc",
                "--helper-status",
                "--no-stat",
                URL,
                "--stdin",
            ],
            &[
                "send-pack",
                "--stateless-rpc",
                "--helper-status",
                URL,
                "--no-stateless-rpc",
                "--stdin",
            ],
            &[
                "send-pack",
                "--stateless-rpc",
                "--helper-status",
                URL,
                "x:main",
                "--stdin",
            ],
            &["send-pack", "--stateless-rpc", "--stdin", URL],
            &["send-pack", "--stateless-rpc"],
        ]);
    }

    #[test]
    fn tags_push_ignores_the_current_branch() {
        let main = Fake {
            branch: Some("main".into()),
            push_dest: Some("origin/main".into()),
            config: HashMap::from([("push.followTags".into(), "true".into())]),
            regexp: vec![(
                "remote.origin.push".into(),
                "+refs/heads/*:refs/heads/*".into(),
            )],
            ..Fake::default()
        };
        for args in [
            &["push", "origin", "--tags"][..],
            &["push", "--tag"],
            &["push", "--no-tags", "--tags", "origin"],
        ] {
            assert!(run_with(&main, &[], args).is_empty(), "{args:?}");
        }
        for args in [
            &["push", "origin", "--follow-tags"][..],
            &["push", "--tags", "--no-tags", "origin"],
            &["push", "--tags", "--no-tag", "origin"],
            &["push", "--tags", "origin", "main"],
            &["push", "--tags", "origin", "HEAD"],
            &["push", "--tags", "--force", "origin"],
            &["push", "-o", "--tags", "origin"],
        ] {
            assert!(!run_with(&main, &[], args).is_empty(), "{args:?}");
        }
        // Current git lets `mirror = true` win over `--tags`.
        let mirror = Fake {
            regexp: vec![("remote.origin.mirror".into(), "true".into())],
            ..feature()
        };
        assert!(!run_with(&mirror, &[], &["push", "origin", "--tags"]).is_empty());
    }

    #[test]
    fn only_the_config_of_the_pushed_remote_counts() {
        let mirror = |config: &[(&str, &str)]| Fake {
            regexp: vec![
                ("remote.backup.mirror".into(), "true".into()),
                (
                    "remote.backup.push".into(),
                    "refs/heads/feature:refs/heads/main".into(),
                ),
                ("remotes.all".into(), "origin backup".into()),
            ],
            config: config
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            ..feature()
        };
        let plain = mirror(&[]);
        for args in [
            &["push", "origin"][..],
            &["push", "--repo=origin"],
            &["push", "--repo", "backup", "origin"],
            &["push", "origin", "feature"],
        ] {
            assert!(run_with(&plain, &[], args).is_empty(), "{args:?}");
        }
        for args in [
            &["push", "backup"][..],
            &["push", "--repo=backup"],
            &["push", "--rep", "backup"],
            &["push", "backup", "feature"],
            &["push", "all"],
            // No configured default: any remote may be used.
            &["push"],
        ] {
            assert!(!run_with(&plain, &[], args).is_empty(), "{args:?}");
        }
        for (key, value, bad) in [
            ("branch.feature.remote", "origin", false),
            ("branch.feature.remote", "backup", true),
            ("branch.feature.pushRemote", "backup", true),
            ("remote.pushDefault", "backup", true),
        ] {
            let ctx = mirror(&[(key, value)]);
            assert_eq!(!run_with(&ctx, &[], &["push"]).is_empty(), bad, "{key}");
        }
    }

    #[test]
    fn inner_commands_are_checked_in_their_own_repository() {
        let with = |alias: &str| Fake {
            aliases: HashMap::from([("x".into(), alias.into())]),
            elsewhere: HashMap::from([
                ("../other".into(), "main"),
                ("../other/.git".into(), "main"),
                ("../topic".into(), "topic"),
                ("submodule".into(), "main"),
            ]),
            ..feature()
        };
        for alias in [
            "!git -C ../other push",
            "!git --git-dir=../other/.git push",
            "!git --git-dir ../other/.git push",
            "!GIT_DIR=../other/.git git push",
            "!cd ../other && git push",
            "!sh -c 'cd ../other; git push'",
            "!cd nowhere; cd ../other; git push",
            "-C ../other push",
            "!GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0=core.hooksPath git commit",
        ] {
            assert!(!run_with(&with(alias), &[], &["x"]).is_empty(), "{alias}");
        }
        for alias in [
            "!git push",
            "!git -C ../topic push",
            "!git -C ../other fetch; git push",
            "!(cd ../other && git pull); git push",
        ] {
            assert!(run_with(&with(alias), &[], &["x"]).is_empty(), "{alias}");
        }
        // The reverse: main here does not matter for a push from elsewhere.
        let mut on_main = with("!cd ../topic && git push");
        on_main.branch = Some("main".into());
        assert!(run_with(&on_main, &[], &["x"]).is_empty());
        on_main
            .aliases
            .insert("x".into(), "!cd nowhere; git push".into());
        assert!(!run_with(&on_main, &[], &["x"]).is_empty());

        let ctx = with("status");
        for args in [
            &["submodule", "foreach", "git push"][..],
            &["for-each-repo", "--config=a.b", "push"],
        ] {
            assert!(!run_with(&ctx, &[], args).is_empty(), "{args:?}");
        }
    }

    #[test]
    fn numeric_mirror_is_true() {
        let mirror = Fake {
            regexp: vec![("remote.origin.mirror".into(), "2".into())],
            ..feature()
        };
        assert!(!run_with(&mirror, &[], &["push"]).is_empty());
    }

    #[test]
    fn subtree_push_found_after_option_values() {
        assert_blocked(&[&[
            "subtree",
            "--annotate",
            "x",
            "push",
            "-P",
            "l",
            "origin",
            "main",
        ]]);
    }

    #[test]
    fn everyday_commands_allowed() {
        assert_allowed(&[
            &["status"],
            &["--version"],
            &[],
            &["commit", "-m", "fix: thing"],
            &["commit", "-am", "fix"],
            &["commit", "--amend", "--no-edit"],
            &["log", "--oneline", "-5"],
            &["diff", "--no-color"],
            &["rebase", "-i", "HEAD~3"],
            &["reset", "--hard", "HEAD~1"],
            &["tag", "-f", "v1"],
        ]);
    }

    #[test]
    fn violation_messages_are_specific() {
        let v = run_with(&feature(), &[], &["push", "origin", "HEAD:main"]);
        assert_eq!(v.len(), 1);
        assert!(v[0].what.contains("main"));
        assert_eq!(v[0].why, PROTECTED_WHY);
    }
}
