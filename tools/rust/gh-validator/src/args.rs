//! Command-line model of a `gh` invocation.
//!
//! `gh` uses cobra/pflag, so this parser follows pflag rules: `--flag=value`
//! or `--flag value` for long flags; short flags may be clustered (`-wb`)
//! with a value-taking flag consuming the rest of the cluster (`-bBODY`,
//! `-b=BODY`) or the next argument; `--` ends flag parsing.
//!
//! The parser records every place user *content* can enter a request
//! ("slots"): body/title/notes text, content files, and `gh api` fields and
//! input files. Each slot remembers where its value lives in the argument
//! vector so the value can be sanitized in place.
//!
//! Meaning of a short flag depends on the command: `-F` is `--body-file` for
//! `pr`/`issue`, `--notes-file` for `release`, and `--field` for `api`; `-t`
//! is `--title` except for `api` (`--template`); `-a` is `--assignee` for
//! `issue` but the boolean `--approve` for `pr review`; `-b` is `--body`,
//! but `--branch` for `run list`. The command is identified first with a
//! generic pass, then the arguments are parsed with the command's own flags
//! ([`crate::short_flags`]).
//!
//! The generic rules, under which `-b`, `-n` and `-t` are always content,
//! stay in use for commands and flags missing from that table, and if gh
//! could see another command in the arguments than the generic pass did.
//!
//! Mistaking a boolean flag for a value-taking one would swallow the next
//! argument (`pr review -a -b TEXT`) and hide content. As a safety net, a
//! non-content flag never swallows an argument that itself looks like a flag.

use crate::short_flags;

/// What a content slot holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotKind {
    /// Markdown body text (`--body`, `--notes`): full checks.
    Body,
    /// Short text (`--title`, `--subject`, `--description`).
    Title,
    /// Plain value that is published but not rendered as markdown
    /// (`gh variable set --body`): masked and emoji-checked only.
    Plain,
    /// File whose contents become a markdown body (`--body-file`,
    /// `--notes-file`, `pr create --template`).
    BodyFile,
    /// `gh api -f key=value` / `-F key=value`.
    ApiField,
    /// `gh api -F key=@file`: file contents become the field value.
    ApiFieldFile,
    /// `gh api --input file`: raw request body.
    ApiInput,
}

impl SlotKind {
    pub fn is_file(self) -> bool {
        matches!(
            self,
            SlotKind::BodyFile | SlotKind::ApiFieldFile | SlotKind::ApiInput
        )
    }
}

/// A place in the argument vector that carries user content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slot {
    pub kind: SlotKind,
    /// Index of the argument holding the value.
    pub index: usize,
    /// Byte offset of the value inside that argument (`--body=` -> 7).
    pub offset: usize,
    /// For api fields: the field name (`body` in `-f body=...`).
    pub field: Option<String>,
    /// Flag as written, for messages.
    pub flag: String,
}

impl Slot {
    /// The slot's current value.
    pub fn value<'a>(&self, args: &'a [String]) -> &'a str {
        args[self.index].get(self.offset..).unwrap_or("")
    }

    /// Replace the slot's value in `args`.
    pub fn set_value(&self, args: &mut [String], value: &str) {
        let arg = &mut args[self.index];
        arg.truncate(self.offset);
        arg.push_str(value);
    }

    /// Whether the text is markdown that GitHub renders (mentions notify).
    pub fn is_markdown(&self) -> bool {
        match self.kind {
            SlotKind::Body | SlotKind::Title | SlotKind::BodyFile => true,
            SlotKind::ApiField | SlotKind::ApiFieldFile => self.is_api_text_field(),
            SlotKind::ApiInput | SlotKind::Plain => false,
        }
    }

    /// Text fields, also nested ones (`comments[][body]`).
    fn is_api_text_field(&self) -> bool {
        matches!(
            self.field_name(),
            Some("body" | "title" | "description" | "message")
        )
    }

    /// Last component of the API field name: `body` for `comments[][body]`.
    pub fn field_name(&self) -> Option<&str> {
        let field = self.field.as_deref()?;
        let last = field.rsplit('[').find(|part| *part != "]").unwrap_or(field);
        Some(last.trim_end_matches(']'))
    }
}

/// A parsed invocation.
#[derive(Debug, Clone, Default)]
pub struct Parsed {
    /// Positional arguments (index, value). `[0]` is the command.
    pub positionals: Vec<(usize, String)>,
    /// Content slots.
    pub slots: Vec<Slot>,
    /// Boolean flags that matter to policy (`editor`).
    pub editor: bool,
    /// Location (index, byte offset) of `gh secret set --body` values: never
    /// rewritten, but kept out of the audit log.
    pub secret_values: Vec<(usize, usize)>,
    /// `gh gist edit --add` files (index, byte offset).
    pub added_files: Vec<(usize, usize)>,
    /// Arguments with a `gh api --header`. They can hold the credentials of
    /// the request and are not published, so they are never rewritten.
    pub headers: Vec<usize>,
}

impl Parsed {
    pub fn command(&self) -> Option<&str> {
        self.positionals.first().map(|(_, s)| s.as_str())
    }

    /// The subcommand, with gh's `new` alias spelled `create`.
    pub fn subcommand(&self) -> Option<&str> {
        self.positionals
            .get(1)
            .map(|(_, s)| if s == "new" { "create" } else { s.as_str() })
    }

    /// Positionals after command and subcommand.
    pub fn operands(&self) -> impl Iterator<Item = &(usize, String)> {
        self.positionals.iter().skip(2)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Role {
    /// Flag without a value.
    Bool,
    /// Value-taking flag whose value is not content.
    Value,
    /// Value-taking flag whose value is content of this kind.
    Content(SlotKind),
    /// `--editor` / `-e` (bool).
    Editor,
    /// `gh api -f` (raw string field).
    ApiRawField,
    /// `gh api -F` (typed field; `@file` reads a file).
    ApiTypedField,
    /// `gh secret set --body`.
    Secret,
    /// `gh gist edit --add`.
    AddFile,
    /// `gh api --header`.
    Header,
}

impl Role {
    fn takes_value(self) -> bool {
        !matches!(self, Role::Bool | Role::Editor)
    }

    /// The safety net for misread flags: such a flag does not swallow an
    /// argument that looks like a flag itself.
    fn leaves_flags(self) -> bool {
        matches!(self, Role::Value | Role::Header)
    }
}

/// Long flags that take a value, for every command (no content meaning).
const LONG_VALUE_FLAGS: &[&str] = &[
    "repo",
    "hostname",
    "jq",
    "json",
    "search",
    "state",
    "label",
    "assignee",
    "author",
    "base",
    "head",
    "milestone",
    "project",
    "reviewer",
    "limit",
    "add-label",
    "remove-label",
    "add-assignee",
    "remove-assignee",
    "add-reviewer",
    "remove-reviewer",
    "add-project",
    "remove-project",
    "match-head-commit",
    "author-email",
    "homepage",
    "target",
    "discussion-category",
    "notes-start-tag",
    "branch",
    "remote",
    "ref",
    "env",
    "org",
    "visibility",
    "color",
    "filename",
    "workflow",
    "commit",
    "method",
    "header",
    "preview",
    "cache",
    "sort",
    "order",
    "created",
    "event",
    "status",
    "user",
    "app",
    "field-id",
    "id",
    "owner",
    "language",
    "topic",
    "template",
    "name",
    "add",
    "remove",
    "reason",
    "duplicate-of",
    "category",
    "env-file",
    "visibility",
    "repos",
    "type",
    "field",
    "number",
    "parent",
    "gitignore",
    "license",
    "team",
    "source",
    "format",
];

/// Short flags that take a value (non-api commands, no content meaning).
const SHORT_VALUE_FLAGS: &[char] = &[
    'R', 'L', 'S', 's', 'q', 'l', 'a', 'A', 'B', 'H', 'm', 'p', 'r', 'j', 'T',
];

/// Short flags that take a value for `gh api`.
const API_SHORT_VALUE_FLAGS: &[char] = &['R', 'X', 'H', 'p', 'q', 't'];

/// Short flags in [`SHORT_VALUE_FLAGS`] that are boolean for this command.
fn is_bool_short(command: Option<&str>, subcommand: Option<&str>, c: char) -> bool {
    match (command, subcommand) {
        // --approve, --request-changes
        (Some("pr"), Some("review")) => matches!(c, 'a' | 'r'),
        // --merge, --rebase, --squash
        (Some("pr"), Some("merge")) => matches!(c, 'm' | 'r' | 's'),
        // --prerelease
        (Some("release"), Some("create")) => c == 'p',
        // --list
        (Some("issue"), Some("develop")) => c == 'l',
        _ => false,
    }
}

/// `gh api` and `gh workflow run` share the `key=value` field flags.
fn has_fields(command: Option<&str>, subcommand: Option<&str>) -> bool {
    command == Some("api") || (command, subcommand) == (Some("workflow"), Some("run"))
}

fn long_role(command: Option<&str>, subcommand: Option<&str>, name: &str) -> Role {
    if let Some(role) = value_command_role(command, name) {
        return role;
    }
    if has_fields(command, subcommand) {
        return match name {
            "raw-field" => Role::ApiRawField,
            "field" => Role::ApiTypedField,
            // `workflow run --json` is a boolean (inputs from stdin).
            "json" => Role::Bool,
            "input" => Role::Content(SlotKind::ApiInput),
            "header" => Role::Header,
            n if LONG_VALUE_FLAGS.contains(&n) => Role::Value,
            _ => Role::Bool,
        };
    }
    match name {
        "body" | "notes" | "message" | "readme" => Role::Content(SlotKind::Body),
        // Boolean for `pr review`, the closing comment for `close`/`reopen`.
        "comment" if subcommand != Some("review") => Role::Content(SlotKind::Body),
        "title" | "subject" | "description" | "desc" => Role::Content(SlotKind::Title),
        "body-file" | "notes-file" | "from-file" => Role::Content(SlotKind::BodyFile),
        // Published values that are not markdown; `--attach file#alt text`.
        "text" | "value" | "attach" => Role::Content(SlotKind::Plain),
        "name" if subcommand == Some("artifact") || command == Some("label") => {
            Role::Content(SlotKind::Plain)
        },
        "add" if (command, subcommand) == (Some("gist"), Some("edit")) => Role::AddFile,
        "template" if command == Some("pr") && subcommand == Some("create") => {
            Role::Content(SlotKind::BodyFile)
        },
        "editor" => Role::Editor,
        n if LONG_VALUE_FLAGS.contains(&n) => Role::Value,
        _ => Role::Bool,
    }
}

/// Role of short flag `c` of `known`, a command in the flag table.
fn known_short_role(
    command: Option<&str>,
    subcommand: Option<&str>,
    known: &str,
    c: char,
) -> Option<Role> {
    let (long, takes_value) = short_flags::lookup(known, c)?;
    Some(match long_role(command, subcommand, long) {
        Role::Editor => Role::Editor,
        role if takes_value && role.takes_value() => role,
        _ if takes_value => Role::Value,
        _ => Role::Bool,
    })
}

/// Role of a short flag by generic rules, where in doubt it is content.
fn short_role(command: Option<&str>, subcommand: Option<&str>, c: char) -> Role {
    if c == 'b'
        && let Some(role) = value_command_role(command, "body")
    {
        return role;
    }
    if has_fields(command, subcommand) {
        return match c {
            'f' => Role::ApiRawField,
            'F' => Role::ApiTypedField,
            'r' if command == Some("workflow") => Role::Value,
            'H' if command == Some("api") => Role::Header,
            c if API_SHORT_VALUE_FLAGS.contains(&c) => Role::Value,
            _ => Role::Bool,
        };
    }
    if command == Some("gist") {
        return match c {
            'd' => Role::Content(SlotKind::Title),
            'a' if subcommand == Some("edit") => Role::AddFile,
            'r' if subcommand == Some("edit") => Role::Value,
            'f' | 'R' | 'L' | 'q' => Role::Value,
            _ => Role::Bool,
        };
    }
    match c {
        'b' | 'n' => Role::Content(SlotKind::Body),
        't' => Role::Content(SlotKind::Title),
        'F' => Role::Content(SlotKind::BodyFile),
        'T' if command == Some("pr") && subcommand == Some("create") => {
            Role::Content(SlotKind::BodyFile)
        },
        'e' if matches!(command, Some("secret" | "variable")) => Role::Value,
        'e' => Role::Editor,
        'c' if matches!(command, Some("pr" | "issue"))
            && matches!(subcommand, Some("close" | "reopen")) =>
        {
            Role::Content(SlotKind::Body)
        },
        'd' if matches!(command, Some("repo" | "label" | "project"))
            && matches!(subcommand, Some("create" | "edit")) =>
        {
            Role::Content(SlotKind::Title)
        },
        c if is_bool_short(command, subcommand, c) => Role::Bool,
        c if SHORT_VALUE_FLAGS.contains(&c) => Role::Value,
        _ => Role::Bool,
    }
}

/// `gh secret set --body` is the secret itself (encrypted, never shown):
/// rewriting it would corrupt the secret. `gh variable set --body` is a
/// plain value.
fn value_command_role(command: Option<&str>, name: &str) -> Option<Role> {
    match (command, name) {
        (Some("secret"), "body") => Some(Role::Secret),
        (Some("variable"), "body") => Some(Role::Content(SlotKind::Plain)),
        _ => None,
    }
}

/// Parse `args` (without argv\[0\]).
pub fn parse(args: &[String]) -> Parsed {
    // Pass 1: find command/subcommand with command-agnostic rules.
    let generic = parse_with(args, None, None, None);
    let command = generic.command().map(str::to_string);
    let subcommand = generic.subcommand().map(str::to_string);
    let known = known_command(args, &generic);
    // Pass 2: command-specific flag meanings.
    parse_with(args, command.as_deref(), subcommand.as_deref(), known)
}

/// The command in the short flag table, if gh finds it at the same place.
///
/// Cobra looks for the subcommand before it knows any flags, so it takes
/// every `--flag` without `=` and every two-character `-f` to have a value.
/// `gh --draft run --latest list release create v1 -n TEXT` is therefore a
/// `release create`, whatever the other words suggest.
fn known_command(args: &[String], generic: &Parsed) -> Option<&'static str> {
    let mut words: Vec<(usize, &str)> = Vec::new();
    let mut iter = args.iter().enumerate();
    while let Some((i, arg)) = iter.next() {
        if arg == "--" {
            break;
        }
        if !arg.starts_with('-') {
            words.push((i, arg));
        } else if !arg.contains('=') && (arg.starts_with("--") || arg.len() == 2) {
            iter.next();
        }
    }
    let names: Vec<&str> = words.iter().map(|(_, word)| *word).collect();
    let (known, len) = short_flags::command(&names)?;
    let same = generic.positionals.len() >= len
        && words[..len]
            .iter()
            .zip(&generic.positionals)
            .all(|((i, _), (j, _))| i == j);
    same.then_some(known)
}

fn parse_with(
    args: &[String],
    command: Option<&str>,
    subcommand: Option<&str>,
    known: Option<&str>,
) -> Parsed {
    let mut parsed = Parsed::default();
    let mut i = 0;
    let mut flags_done = false;

    while i < args.len() {
        let arg = &args[i];
        let idx = i;
        i += 1;

        if flags_done || !arg.starts_with('-') || arg == "-" {
            parsed.positionals.push((idx, arg.clone()));
            continue;
        }
        if arg == "--" {
            flags_done = true;
            continue;
        }

        if let Some(long) = arg.strip_prefix("--") {
            let (name, inline) = match long.split_once('=') {
                Some((n, _)) => (n, true),
                None => (long, false),
            };
            let role = long_role(command, subcommand, name);
            if role == Role::Editor {
                parsed.editor = true;
            }
            if !role.takes_value() {
                continue;
            }
            let (vidx, offset) = if inline {
                (idx, 2 + name.len() + 1)
            } else if i < args.len() && !(role.leaves_flags() && looks_like_flag(&args[i])) {
                i += 1;
                (i - 1, 0)
            } else {
                continue;
            };
            add_slot(&mut parsed, args, role, vidx, offset, arg);
            continue;
        }

        // Short flag cluster.
        let cluster = &arg[1..];
        for (pos, c) in cluster.char_indices() {
            let role = known
                .and_then(|known| known_short_role(command, subcommand, known, c))
                .unwrap_or_else(|| short_role(command, subcommand, c));
            if role == Role::Editor {
                parsed.editor = true;
            }
            let rest_start = 1 + pos + c.len_utf8();
            if !role.takes_value() {
                if arg[rest_start..].starts_with('=') {
                    break; // `-w=true`
                }
                continue;
            }
            let (vidx, offset) = if rest_start < arg.len() {
                // pflag: `-b=value` strips the `=`.
                let skip_eq = usize::from(arg[rest_start..].starts_with('='));
                (idx, rest_start + skip_eq)
            } else if i < args.len() && !(role.leaves_flags() && looks_like_flag(&args[i])) {
                i += 1;
                (i - 1, 0)
            } else {
                break;
            };
            add_slot(&mut parsed, args, role, vidx, offset, &format!("-{c}"));
            break;
        }
    }
    parsed
}

fn looks_like_flag(arg: &str) -> bool {
    arg.len() > 1 && arg.starts_with('-') && arg != "--"
}

fn add_slot(
    parsed: &mut Parsed,
    args: &[String],
    role: Role,
    index: usize,
    offset: usize,
    flag: &str,
) {
    let value = args[index].get(offset..).unwrap_or("");
    let slot = |kind, offset, field: Option<&str>| Slot {
        kind,
        index,
        offset,
        field: field.map(str::to_string),
        flag: flag.to_string(),
    };
    match role {
        Role::Content(kind) => parsed.slots.push(slot(kind, offset, None)),
        Role::ApiRawField | Role::ApiTypedField => {
            let (key, eq) = match value.split_once('=') {
                Some((k, _)) => (k, true),
                None => (value, false),
            };
            let value_offset = offset + key.len() + usize::from(eq);
            let field_value = args[index].get(value_offset..).unwrap_or("");
            if role == Role::ApiTypedField && field_value.starts_with('@') {
                parsed
                    .slots
                    .push(slot(SlotKind::ApiFieldFile, value_offset + 1, Some(key)));
            } else {
                parsed
                    .slots
                    .push(slot(SlotKind::ApiField, value_offset, Some(key)));
            }
        },
        Role::Secret => parsed.secret_values.push((index, offset)),
        Role::AddFile => parsed.added_files.push((index, offset)),
        Role::Header => parsed.headers.push(index),
        Role::Bool | Role::Value | Role::Editor => {},
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(s: &[&str]) -> Vec<String> {
        s.iter().map(|x| x.to_string()).collect()
    }

    fn slots(args: &[&str]) -> Vec<(SlotKind, String)> {
        let args = a(args);
        let p = parse(&args);
        p.slots
            .iter()
            .map(|s| (s.kind, s.value(&args).to_string()))
            .collect()
    }

    #[test]
    fn command_detection() {
        let p = parse(&a(&["pr", "-R", "o/r", "create", "--title", "t"]));
        assert_eq!(p.command(), Some("pr"));
        assert_eq!(p.subcommand(), Some("create"));
        let p = parse(&a(&["--version"]));
        assert_eq!(p.command(), None);
    }

    #[test]
    fn body_forms() {
        use SlotKind::*;
        assert_eq!(
            slots(&["pr", "comment", "1", "--body", "x"]),
            [(Body, "x".into())]
        );
        assert_eq!(
            slots(&["pr", "comment", "1", "--body=x=y"]),
            [(Body, "x=y".into())]
        );
        assert_eq!(
            slots(&["pr", "comment", "1", "-b", "x"]),
            [(Body, "x".into())]
        );
        assert_eq!(
            slots(&["pr", "comment", "1", "-bxyz"]),
            [(Body, "xyz".into())]
        );
        assert_eq!(
            slots(&["pr", "comment", "1", "-b=xyz"]),
            [(Body, "xyz".into())]
        );
        // Clustered with a boolean flag first (pflag semantics).
        assert_eq!(
            slots(&["issue", "create", "-wbhello"]),
            [(Body, "hello".into())]
        );
        assert_eq!(
            slots(&["issue", "create", "-wb", "hello"]),
            [(Body, "hello".into())]
        );
    }

    #[test]
    fn file_forms() {
        use SlotKind::*;
        assert_eq!(
            slots(&["pr", "create", "-F", "b.md"]),
            [(BodyFile, "b.md".into())]
        );
        assert_eq!(
            slots(&["pr", "create", "-Fb.md"]),
            [(BodyFile, "b.md".into())]
        );
        assert_eq!(
            slots(&["pr", "create", "--body-file=-"]),
            [(BodyFile, "-".into())]
        );
        assert_eq!(
            slots(&["release", "create", "v1", "-F", "n.md"]),
            [(BodyFile, "n.md".into())]
        );
        assert_eq!(
            slots(&["release", "create", "v1", "--notes-file", "n.md"]),
            [(BodyFile, "n.md".into())]
        );
        assert_eq!(
            slots(&["pr", "create", "--template", "t.md"]),
            [(BodyFile, "t.md".into())]
        );
        // issue create --template is a template *name*, not a file.
        assert!(slots(&["issue", "create", "--template", "Bug report"]).is_empty());
    }

    #[test]
    fn title_and_notes() {
        use SlotKind::*;
        assert_eq!(
            slots(&["pr", "create", "-t", "T", "-b", "B"]),
            [(Title, "T".into()), (Body, "B".into())]
        );
        assert_eq!(
            slots(&["release", "create", "v1", "-n", "N"]),
            [(Body, "N".into())]
        );
        assert_eq!(
            slots(&["pr", "merge", "1", "--subject", "S"]),
            [(Title, "S".into())]
        );
    }

    #[test]
    fn api_fields() {
        use SlotKind::*;
        let args = a(&[
            "api",
            "repos/o/r/issues/1/comments",
            "-f",
            "body=hello",
            "-Ftitle=x",
            "--field",
            "body=@b.md",
            "--raw-field=k=v",
            "--input",
            "in.json",
            "-X",
            "POST",
        ]);
        let p = parse(&args);
        let got: Vec<_> = p
            .slots
            .iter()
            .map(|s| (s.kind, s.field.clone(), s.value(&args).to_string()))
            .collect();
        assert_eq!(
            got,
            vec![
                (ApiField, Some("body".into()), "hello".into()),
                (ApiField, Some("title".into()), "x".into()),
                (ApiFieldFile, Some("body".into()), "b.md".into()),
                (ApiField, Some("k".into()), "v".into()),
                (ApiInput, None, "in.json".into()),
            ]
        );
        assert_eq!(p.positionals.len(), 2);
    }

    #[test]
    fn secret_and_variable_values() {
        assert!(slots(&["secret", "set", "X", "--body", "v@lue"]).is_empty());
        assert!(slots(&["secret", "set", "X", "-b", "v@lue"]).is_empty());
        assert_eq!(
            slots(&["variable", "set", "X", "--body", "v"]),
            [(SlotKind::Plain, "v".into())]
        );
    }

    #[test]
    fn api_template_is_not_title() {
        assert!(slots(&["api", "user", "-t", "{{.login}}"]).is_empty());
    }

    #[test]
    fn editor_detection() {
        assert!(parse(&a(&["pr", "comment", "1", "--editor"])).editor);
        assert!(parse(&a(&["issue", "comment", "1", "-e"])).editor);
        assert!(parse(&a(&["pr", "create", "-we"])).editor);
        assert!(!parse(&a(&["pr", "view", "1"])).editor);
    }

    #[test]
    fn double_dash_stops_flags() {
        let p = parse(&a(&["pr", "comment", "--", "--body", "x"]));
        assert!(p.slots.is_empty());
        assert_eq!(p.positionals.len(), 4);
    }

    /// `-a`, `-r`, `-m`, `-s`, `-p` take a value for some commands and are
    /// boolean for others; the body after them must still be seen.
    #[test]
    fn boolean_shorts_do_not_swallow_content() {
        use SlotKind::Body;
        for args in [
            &["pr", "review", "1", "-a", "-b", "x"][..],
            &["pr", "review", "1", "-ab", "x"],
            &["pr", "review", "1", "-r", "--body", "x"],
            &["pr", "review", "1", "-c", "-b", "x"],
            &["pr", "review", "1", "--comment", "-b", "x"],
            &["pr", "merge", "1", "-s", "-b", "x"],
            &["pr", "merge", "1", "-sdb", "x"],
            &["pr", "merge", "1", "-m", "--body", "x"],
            &["pr", "merge", "1", "-rb", "x"],
            &["release", "create", "v1", "-pn", "x"],
            // Unknown boolean spelled like a value flag elsewhere.
            &["pr", "comment", "1", "--search", "--body", "x"],
        ] {
            assert_eq!(slots(args), [(Body, "x".into())], "{args:?}");
        }
        // Real value flags still take their value.
        let args = a(&["issue", "create", "-a", "me", "-l", "bug", "-b", "x"]);
        assert_eq!(parse(&args).positionals.len(), 2);
    }

    #[test]
    fn less_common_content_flags() {
        use SlotKind::*;
        for (args, kind) in [
            (&["issue", "close", "1", "--comment", "x"][..], Body),
            (&["pr", "close", "1", "-c", "x"], Body),
            (&["issue", "reopen", "1", "-cx"], Body),
            (&["repo", "create", "r", "-d", "x"], Title),
            (&["repo", "edit", "-d", "x"], Title),
            (&["label", "create", "l", "-d", "x"], Title),
            (&["project", "edit", "1", "--readme", "x"], Body),
            (&["project", "item-edit", "--text", "x"], Plain),
            (&["issue", "artifact", "create", "1", "--name", "x"], Plain),
            (&["agent-task", "create", "-F", "x"], BodyFile),
            (&["pr", "new", "-T", "x"], BodyFile),
        ] {
            assert_eq!(slots(args), [(kind, "x".into())], "{args:?}");
        }
        assert!(slots(&["pr", "create", "-d"]).is_empty());
        // Not content: stays on the fast path.
        assert!(slots(&["run", "download", "1", "--name", "x"]).is_empty());
    }

    #[test]
    fn short_flags_mean_what_the_command_says() {
        use SlotKind::*;
        for args in [
            &["run", "list", "-b", "main"][..],
            &["run", "ls", "-b", "main", "-w", "ci.yml"],
            &["run", "download", "12", "-n", "logs"],
            &["repo", "sync", "-b", "main"],
            &["repo", "view", "-b", "main"],
            &["repo", "autolink", "create", "-n", "T-", "https://x/<num>"],
            &["browse", "-n", "-b", "main"],
            &["pr", "checkout", "5", "-b", "topic"],
            &["pr", "list", "--json", "number", "-t", "{{.}}"],
            &["pr", "-R", "o/r", "view", "-t", "{{.}}"],
            &["issue", "develop", "1", "-n", "topic", "-b", "main"],
            &["cs", "create", "-b", "main"],
            &["agent-task", "create", "-b", "main"],
            &["auth", "status", "-t"],
        ] {
            assert!(slots(args).is_empty(), "{args:?}");
        }
        for (args, kind) in [
            (&["discussion", "comment", "1", "-b", "x"][..], Body),
            (&["issue", "artifact", "new", "1", "f", "-b", "x"], Body),
            (&["pr", "revert", "1", "-db", "x"], Body),
            (&["release", "edit", "v1", "-n", "x"], Body),
            (&["pr", "merge", "1", "-dt", "x"], Title),
            (&["repo", "deploy-key", "add", "k", "-wt", "x"], Title),
            (&["label", "edit", "l", "-n", "x"], Plain),
            // Commands and flags missing from the table.
            (&["future", "create", "-b", "x"], Body),
            (&["run", "list", "-n", "x"], Body),
            // Cobra runs `release create` here, not `run list`.
            (
                &[
                    "--draft", "run", "--latest", "list", "release", "create", "v1", "-n", "x",
                ],
                Body,
            ),
        ] {
            assert_eq!(slots(args), [(kind, "x".into())], "{args:?}");
        }
        // `-w=true` is complete; the letters after `=` are no flags.
        assert_eq!(
            slots(&["pr", "create", "-w=t", "-b", "x"]),
            [(Body, "x".into())]
        );
    }

    #[test]
    fn headers_are_recorded() {
        for args in [
            &["api", "x", "-H", "Authorization: y"][..],
            &["api", "x", "-iH", "Authorization: y"],
            &["api", "x", "--header", "Authorization: y"],
        ] {
            assert_eq!(parse(&a(args)).headers, [3], "{args:?}");
        }
        assert_eq!(parse(&a(&["api", "x", "-HA: y"])).headers, [2]);
    }

    #[test]
    fn workflow_inputs_are_fields() {
        use SlotKind::*;
        assert_eq!(
            slots(&[
                "workflow", "run", "x.yml", "--json", "-f", "a=1", "-F", "b=2", "-F", "c=@f"
            ]),
            [
                (ApiField, "1".into()),
                (ApiField, "2".into()),
                (ApiFieldFile, "f".into())
            ]
        );
    }

    #[test]
    fn nested_api_fields_are_text() {
        let args = a(&["api", "x", "-f", "comments[][body]=hi", "-f", "labels[]=a"]);
        let p = parse(&args);
        assert_eq!(p.slots[0].field_name(), Some("body"));
        assert!(p.slots[0].is_markdown());
        assert_eq!(p.slots[1].field_name(), Some("labels"));
        assert!(!p.slots[1].is_markdown());
    }

    #[test]
    fn set_value_rewrites_in_place() {
        let mut args = a(&["pr", "comment", "--body=old", "-bold2", "-f", "body=old3"]);
        let p = parse(&args);
        for s in &p.slots {
            s.set_value(&mut args, "new");
        }
        assert_eq!(
            args,
            a(&["pr", "comment", "--body=new", "-bnew", "-f", "body=old3"])
        );

        let mut args = a(&["api", "x", "-f", "body=old3", "-F", "k=@f.md"]);
        let p = parse(&args);
        for s in &p.slots {
            s.set_value(&mut args, "new");
        }
        assert_eq!(args, a(&["api", "x", "-f", "body=new", "-F", "k=@new"]));
    }

    #[test]
    fn missing_value_does_not_panic() {
        assert!(slots(&["pr", "comment", "--body"]).is_empty());
        assert!(slots(&["pr", "comment", "-b"]).is_empty());
        assert!(slots(&["api", "x", "-f"]).is_empty());
        let _ = parse(&a(&["-", "--", "-\u{e9}b"]));
        let _ = parse(&a(&["pr", "comment", "-\u{e9}bvalue"]));
    }
}
