//! `gh` alias resolution.
//!
//! `gh alias set c 'pr comment 1 --body "$1"'` would otherwise hide a
//! content-posting command behind a name the wrapper does not recognise.
//! The alias table in gh's `config.yml` is consulted and the invocation is
//! expanded exactly as gh would (positional `$N` substitution, otherwise
//! append), so the expanded command is validated and then executed directly.
//!
//! Aliases can be nested below a builtin (`pr yolo`) and can expand to other
//! aliases; both are followed.

use std::path::PathBuf;

/// Top-level gh commands (including cobra aliases such as `cs`, `ext`) that
/// an alias cannot replace. `co` (a default alias) and `help` can be
/// replaced, so they are not listed.
const BUILTINS: &[&str] = &[
    "accessibility",
    "a11y",
    "agent",
    "agent-task",
    "agent-tasks",
    "agents",
    "alias",
    "api",
    "attestation",
    "auth",
    "browse",
    "cache",
    "codespace",
    "cs",
    "completion",
    "config",
    "copilot",
    "discussion",
    "extension",
    "extensions",
    "ext",
    "gist",
    "gpg-key",
    "issue",
    "label",
    "licenses",
    "org",
    "pr",
    "preview",
    "project",
    "release",
    "repo",
    "ruleset",
    "rs",
    "run",
    "search",
    "secret",
    "skill",
    "ssh-key",
    "status",
    "variable",
    "workflow",
    "version",
];

/// Whether `name` is a builtin top-level command.
pub fn is_builtin(name: &str) -> bool {
    BUILTINS.contains(&name)
}

/// How a non-builtin command resolves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resolution {
    /// Expanded argument vector (replaces the whole invocation).
    Expanded(Vec<String>),
    /// Shell alias (`!cmd`).
    Shell(String),
    /// Not an alias: an extension or a typo.
    Unknown,
    /// gh's config exists but cannot be read here, so whether this is an
    /// alias is not known (gh tolerates duplicate keys, this parser does not).
    Unreadable,
}

/// Aliases gh defines by itself unless the config has its own.
const DEFAULT_ALIASES: &[(&str, &str)] = &[("co", "pr checkout")];

/// Maximum alias-to-alias expansions.
const MAX_DEPTH: usize = 16;

/// Resolve the command at `args`' positionals against gh's alias table,
/// following aliases of aliases.
pub fn resolve(args: &[String]) -> Resolution {
    let config = gh_config_path().and_then(|p| std::fs::read(p).ok());
    let text = config.as_deref().map(String::from_utf8_lossy);
    resolve_in(text.as_deref().unwrap_or(""), args)
}

/// [`resolve`] on config text, separated from file access for testing.
fn resolve_in(config: &str, args: &[String]) -> Resolution {
    let mut current: Option<Vec<String>> = None;
    for _ in 0..MAX_DEPTH {
        let args = current.as_deref().unwrap_or(args);
        let positionals = crate::args::parse(args).positionals;
        let Some((_, command)) = positionals.first() else {
            break;
        };
        let Some(table) = alias_table(config) else {
            if is_builtin(command) {
                break;
            }
            return Resolution::Unreadable;
        };
        // Longest name first; only non-builtins can be one-word aliases.
        let shortest = if is_builtin(command) { 2 } else { 1 };
        let hit = (shortest..=positionals.len().min(3)).rev().find_map(|n| {
            let words: Vec<&str> = positionals[..n].iter().map(|(_, w)| w.as_str()).collect();
            lookup_in(&table, &words).map(|expansion| (n, expansion))
        });
        let Some((n, expansion)) = hit else {
            break;
        };
        // Drop the leading words of the name, keep flags given before it.
        let last = positionals[n - 1].0;
        let leading: Vec<usize> = positionals[..n - 1].iter().map(|(i, _)| *i).collect();
        let kept: Vec<String> = args
            .iter()
            .enumerate()
            .filter(|(i, _)| !leading.contains(i))
            .map(|(_, arg)| arg.clone())
            .collect();
        match resolve_with(&kept, last - leading.len(), &expansion) {
            Resolution::Expanded(expanded) => current = Some(expanded),
            other => return other,
        }
    }
    current.map_or(Resolution::Unknown, Resolution::Expanded)
}

/// Expansion logic, separated from config lookup for testing.
pub fn resolve_with(args: &[String], cmd_index: usize, expansion: &str) -> Resolution {
    if let Some(shell) = expansion.strip_prefix('!') {
        return Resolution::Shell(shell.to_string());
    }
    let rest = &args[cmd_index + 1..];
    // Mirrors gh's ExpandAlias: substitute $N while the expansion still
    // contains '$'; otherwise append the argument.
    let mut exp = expansion.to_string();
    let mut extra = Vec::new();
    for (i, arg) in rest.iter().enumerate() {
        if exp.contains('$') {
            exp = exp.replace(&format!("${}", i + 1), arg);
        } else {
            extra.push(arg.clone());
        }
    }
    let Some(mut words) = shell_split(&exp) else {
        return Resolution::Unknown;
    };
    words.extend(extra);
    let mut out = args[..cmd_index].to_vec();
    out.extend(words);
    Resolution::Expanded(out)
}

/// The part of gh's `config.yml` that matters here.
#[derive(serde::Deserialize)]
struct GhConfig {
    #[serde(default)]
    aliases: Option<AliasMap>,
}

/// Aliases by name. gh takes names as they are written in the file, so `1`
/// and `true` are names as well: read every key as text.
#[derive(Default)]
struct AliasMap(Vec<(String, String)>);

impl<'de> serde::Deserialize<'de> for AliasMap {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Visitor;
        impl<'de> serde::de::Visitor<'de> for Visitor {
            type Value = AliasMap;

            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a mapping of aliases")
            }

            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut map: A,
            ) -> Result<AliasMap, A::Error> {
                use serde::de::Error;
                use serde_norway::Value;
                let mut aliases: Vec<(String, String)> = Vec::new();
                while let Some(name) = map.next_key::<String>()? {
                    if aliases.iter().any(|(n, _)| *n == name) {
                        return Err(A::Error::custom("duplicate alias"));
                    }
                    match map.next_value::<Value>()? {
                        Value::String(expansion) => aliases.push((name, expansion)),
                        // Its spelling in the file is lost.
                        Value::Number(_) | Value::Bool(_) => {
                            return Err(A::Error::custom("alias expansion is not text"));
                        },
                        _ => {},
                    }
                }
                Ok(AliasMap(aliases))
            }
        }
        deserializer.deserialize_map(Visitor)
    }
}

/// (name words, expansion) of every alias, or `None` if the config text
/// cannot be parsed.
fn alias_table(content: &str) -> Option<Vec<(Vec<String>, String)>> {
    let mut table: Vec<(Vec<String>, String)> = Vec::new();
    if !content.trim().is_empty() {
        let doc: Option<GhConfig> = serde_norway::from_str(content).ok()?;
        for (name, expansion) in doc.and_then(|doc| doc.aliases).unwrap_or_default().0 {
            if let Some(words) = shell_split(&name) {
                table.push((words, expansion));
            }
        }
    }
    for (name, expansion) in DEFAULT_ALIASES {
        if !table.iter().any(|(words, _)| words == &[*name]) {
            table.push((vec![name.to_string()], expansion.to_string()));
        }
    }
    Some(table)
}

/// Expansion of the alias named by `words`.
fn lookup_in(table: &[(Vec<String>, String)], words: &[&str]) -> Option<String> {
    table
        .iter()
        .find(|(name, _)| name == words)
        .map(|(_, expansion)| expansion.clone())
}

/// Location of gh's `config.yml`, following gh's own rules.
fn gh_config_path() -> Option<PathBuf> {
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty());
    let dir = if let Some(dir) = var("GH_CONFIG_DIR") {
        PathBuf::from(dir)
    } else if let Some(xdg) = var("XDG_CONFIG_HOME") {
        PathBuf::from(xdg).join("gh")
    } else if cfg!(windows) {
        PathBuf::from(var("APPDATA")?).join("GitHub CLI")
    } else {
        PathBuf::from(var("HOME")?).join(".config").join("gh")
    };
    Some(dir.join("config.yml"))
}

/// POSIX-shell-like word splitting (single/double quotes, backslash).
fn shell_split(s: &str) -> Option<Vec<String>> {
    let mut words = Vec::new();
    let mut cur = String::new();
    let mut in_word = false;
    let mut quote: Option<char> = None;
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some('\''), c) => cur.push(c),
            (Some('"'), '\\') => match chars.peek() {
                Some(&n) if matches!(n, '"' | '\\' | '$' | '`') => {
                    cur.push(n);
                    chars.next();
                },
                _ => cur.push('\\'),
            },
            (None, '\\') => {
                cur.push(chars.next()?);
                in_word = true;
            },
            (None, '\'' | '"') => {
                quote = Some(c);
                in_word = true;
            },
            (None, c) if c.is_whitespace() => {
                if in_word {
                    words.push(std::mem::take(&mut cur));
                    in_word = false;
                }
            },
            (_, c) => {
                cur.push(c);
                in_word = true;
            },
        }
    }
    if quote.is_some() {
        return None;
    }
    if in_word {
        words.push(cur);
    }
    Some(words)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(s: &[&str]) -> Vec<String> {
        s.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn builtins() {
        assert!(is_builtin("pr"));
        assert!(is_builtin("api"));
        assert!(!is_builtin("c"));
    }

    #[test]
    fn positional_substitution() {
        let r = resolve_with(
            &a(&["c", "42", "hello world"]),
            0,
            "pr comment $1 --body \"$2\"",
        );
        assert_eq!(
            r,
            Resolution::Expanded(a(&["pr", "comment", "42", "--body", "hello world"]))
        );
    }

    #[test]
    fn appended_arguments() {
        let r = resolve_with(&a(&["co", "12", "--force"]), 0, "pr checkout");
        assert_eq!(
            r,
            Resolution::Expanded(a(&["pr", "checkout", "12", "--force"]))
        );
    }

    #[test]
    fn shell_alias() {
        assert_eq!(
            resolve_with(&a(&["x"]), 0, "!echo hi"),
            Resolution::Shell("echo hi".into())
        );
    }

    #[test]
    fn unbalanced_quotes_are_unknown() {
        assert_eq!(
            resolve_with(&a(&["x"]), 0, "pr comment 'oops"),
            Resolution::Unknown
        );
    }

    #[test]
    fn shell_split_rules() {
        assert_eq!(
            shell_split(r#"a "b \"c\"" 'd e' f\ g"#).unwrap(),
            a(&["a", "b \"c\"", "d e", "f g"])
        );
    }

    #[test]
    fn lookup_reads_gh_config_aliases() {
        let config = r#"
version: "1"
git_protocol: https
editor:
prompt: enabled
aliases:
    co: pr checkout
    c: 'pr comment 1 --body "$1"'
    sh: '!gh pr list | head'
    odd: [not, a, string]
hosts:
    github.com:
        user: someone
"#;
        let table = alias_table(config).unwrap();
        let look = |name: &str| lookup_in(&table, &[name]);
        assert_eq!(look("co").as_deref(), Some("pr checkout"));
        assert_eq!(look("c").as_deref(), Some(r#"pr comment 1 --body "$1""#));
        assert_eq!(look("sh").as_deref(), Some("!gh pr list | head"));
        assert_eq!(look("odd"), None);
        assert_eq!(look("missing"), None);
        assert!(alias_table("aliases: [").is_none());
        // `co` exists without any config and can be replaced.
        assert_eq!(alias_table("").unwrap().len(), 1);
        let own = alias_table("aliases:\n  co: pr comment\n").unwrap();
        assert_eq!(lookup_in(&own, &["co"]).as_deref(), Some("pr comment"));
    }

    #[test]
    fn names_that_are_not_yaml_strings() {
        let config = "aliases:\n  1: pr comment 1\n  0x1F: pr comment 2\n  1.0: pr comment 3\n  \
                      true: pr comment 4\n  ~: pr comment 5\n  \"6\": pr comment 6\n";
        for (name, number) in [
            ("1", "1"),
            ("0x1F", "2"),
            ("1.0", "3"),
            ("true", "4"),
            ("~", "5"),
            ("6", "6"),
        ] {
            assert_eq!(
                resolve_in(config, &a(&[name])),
                Resolution::Expanded(a(&["pr", "comment", number])),
                "{name}"
            );
        }
        assert!(alias_table("aliases:\n").is_some());
        assert!(alias_table("version: 1\n").is_some());
        assert!(alias_table("aliases:\n  a: 1\n").is_none());
    }

    #[test]
    fn nested_and_chained_aliases() {
        let config = "aliases:\n  pr yolo: pr comment 1 --body\n  b: pr comment\n  a: b 1\n  \
                      loop: loop\n";
        let r = |args: &[&str]| resolve_in(config, &a(args));
        assert_eq!(
            r(&["pr", "-R", "o/r", "yolo", "text"]),
            Resolution::Expanded(a(&["-R", "o/r", "pr", "comment", "1", "--body", "text"]))
        );
        assert_eq!(
            r(&["a", "--body", "x"]),
            Resolution::Expanded(a(&["pr", "comment", "1", "--body", "x"]))
        );
        assert_eq!(r(&["pr", "list"]), Resolution::Unknown);
        assert_eq!(r(&["nope"]), Resolution::Unknown);
        assert!(matches!(r(&["loop"]), Resolution::Expanded(_)));
    }

    #[test]
    fn unparseable_config_is_not_treated_as_no_alias() {
        // gh accepts duplicate keys and would run the alias.
        let config = "aliases:\n  z: pr comment\n  z: pr comment\n";
        assert_eq!(resolve_in(config, &a(&["z"])), Resolution::Unreadable);
        assert_eq!(resolve_in(config, &a(&["pr", "list"])), Resolution::Unknown);
    }
}
