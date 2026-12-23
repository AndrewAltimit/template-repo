//! Find the git commands in a piece of shell text.
//!
//! This is a small lexer, not a shell: it understands quoting, comments,
//! redirections, command separators, subshells and `$(...)`, positional
//! parameters (also through `shift`, functions, `eval` and nested
//! `sh -c '...' name args`), `cd`, and `GIT_*` assignments. Text that builds
//! the command at run time (other variables, encoded strings) is out of
//! reach; the goal is to catch the direct forms an alias or an agent would
//! normally use.

use std::mem::take;

/// Nested `sh -c` / `eval` / function levels that are followed.
const MAX_NESTING: usize = 4;

/// A `git ...` command found in shell text.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GitCommand {
    /// Directories the shell changed to before the command, in order.
    pub dirs: Vec<String>,
    /// Repository and config variables assigned in the text.
    pub env: Vec<(String, String)>,
    /// Arguments after `git`.
    pub args: Vec<String>,
}

/// All `git ...` commands in `text` when git runs it with `args`: like git,
/// this appends `"$@"` to the text if there are any.
pub fn git_commands(text: &str, args: &[String]) -> Vec<GitCommand> {
    let mut found = Vec::new();
    let mut params = vec![text.to_string()];
    params.extend_from_slice(args);
    let text = if args.is_empty() {
        text.to_string()
    } else {
        format!("{text} \"$@\"")
    };
    scan(&text, Scope::new(params), 0, true, &mut found);
    found
}

/// Shell state that a subshell inherits but cannot change for its parent.
#[derive(Debug, Clone)]
struct Scope {
    /// `$0`, `$1`, ...
    params: Vec<String>,
    dirs: Vec<String>,
    env: Vec<(String, String)>,
}

impl Scope {
    fn new(params: Vec<String>) -> Self {
        Self {
            params,
            dirs: Vec::new(),
            env: Vec::new(),
        }
    }

    fn with_params(&self, params: Vec<String>) -> Self {
        Self {
            params,
            ..self.clone()
        }
    }
}

/// What a `)` or a second backtick returns to.
struct Outer {
    scope: Scope,
    words: Vec<String>,
    word: String,
    in_word: bool,
    quote: Option<char>,
    backtick: bool,
}

fn scan(text: &str, scope: Scope, nesting: usize, follow_calls: bool, found: &mut Vec<GitCommand>) {
    Lexer {
        text,
        scope,
        nesting,
        follow_calls,
        found,
        words: Vec::new(),
        word: String::new(),
        in_word: false,
        maybe_no_word: false,
        redirect: false,
        outer: Vec::new(),
        functions: Vec::new(),
        function_params: Vec::new(),
    }
    .run();
}

struct Lexer<'a> {
    text: &'a str,
    scope: Scope,
    nesting: usize,
    /// Whether to read a function again for each call of it.
    follow_calls: bool,
    found: &'a mut Vec<GitCommand>,
    /// Finished words of the current command.
    words: Vec<String>,
    word: String,
    in_word: bool,
    /// The word so far is a quoted `$@` without parameters: no word at all.
    maybe_no_word: bool,
    /// The next word is the target of a redirection.
    redirect: bool,
    outer: Vec<Outer>,
    /// Names of functions defined so far.
    functions: Vec<String>,
    /// Parameters to restore at the end of the function bodies being read.
    function_params: Vec<Vec<String>>,
}

impl Lexer<'_> {
    fn run(mut self) {
        let mut quote: Option<char> = None;
        let mut chars = self.text.chars().peekable();
        while let Some(c) = chars.next() {
            // Substitutions run inside double quotes too.
            if quote != Some('\'') {
                if c == '`' {
                    if self.outer.last().is_some_and(|o| o.backtick) {
                        quote = self.leave();
                    } else {
                        self.enter(quote.take(), true);
                    }
                    continue;
                }
                if c == '$' {
                    match chars.peek() {
                        Some('(') => {
                            chars.next();
                            self.enter(quote.take(), false);
                        },
                        Some('{') => {
                            chars.next();
                            let mut name = String::new();
                            for c in chars.by_ref() {
                                if c == '}' {
                                    break;
                                }
                                name.push(c);
                            }
                            self.expand(&name, true, quote.is_some());
                        },
                        Some(&c) if c.is_ascii_digit() || matches!(c, '@' | '*') => {
                            chars.next();
                            self.expand(&c.to_string(), false, quote.is_some());
                        },
                        _ => self.push('$'),
                    }
                    continue;
                }
            }
            match (quote, c) {
                (Some(q), c) if c == q => quote = None,
                (Some('\''), c) => self.push(c),
                (_, '\\') => match chars.next() {
                    Some('\n') | None => {},
                    Some(next) => {
                        // Inside double quotes other backslashes are literal.
                        if quote.is_some() && !matches!(next, '"' | '\\' | '$' | '`') {
                            self.push('\\');
                        }
                        self.push(next);
                    },
                },
                (Some(_), c) => self.push(c),
                (None, '\'' | '"') => {
                    quote = Some(c);
                    self.in_word = true;
                },
                (None, '#') if !self.in_word => while chars.next_if(|c| *c != '\n').is_some() {},
                (None, '<' | '>') => {
                    // `2>file`: the digits belong to the redirection.
                    if self.word.chars().all(|c| c.is_ascii_digit()) {
                        self.word.clear();
                        self.in_word = false;
                    }
                    self.end_word();
                    while chars
                        .next_if(|c| matches!(c, '<' | '>' | '&' | '|'))
                        .is_some()
                    {}
                    self.redirect = true;
                },
                (None, '(') => {
                    self.end_word();
                    if self.words.len() == 1 && chars.peek() == Some(&')') {
                        self.functions.append(&mut self.words);
                        chars.next();
                        continue;
                    }
                    // `<(...)` is no redirection target; a bare `(` starts a
                    // new command.
                    if !take(&mut self.redirect) {
                        self.end_command();
                    }
                    self.enter(None, false);
                },
                (None, ')') => quote = self.leave(),
                (None, ';' | '&' | '|' | '\n') => self.end_command(),
                (None, c) if c.is_whitespace() => self.end_word(),
                (None, '~')
                    if !self.in_word
                        && chars
                            .peek()
                            .is_none_or(|c| matches!(c, '/' | ';' | '&') || c.is_whitespace()) =>
                {
                    self.in_word = true;
                    self.word.push_str(&home().unwrap_or_else(|| "~".into()));
                },
                (None, c) => self.push(c),
            }
        }
        self.end_command();
        // Unterminated substitutions: their commands were read above.
        while !self.outer.is_empty() {
            self.leave();
        }
        self.end_command();
    }

    fn push(&mut self, c: char) {
        self.word.push(c);
        self.in_word = true;
    }

    fn end_word(&mut self) {
        let no_word = take(&mut self.maybe_no_word) && self.word.is_empty();
        let word = take(&mut self.word);
        if take(&mut self.in_word) && !no_word && !take(&mut self.redirect) {
            self.words.push(word);
        }
    }

    /// Start a subshell and put the current command aside until its end.
    fn enter(&mut self, quote: Option<char>, backtick: bool) {
        self.outer.push(Outer {
            scope: self.scope.clone(),
            words: take(&mut self.words),
            word: take(&mut self.word),
            in_word: take(&mut self.in_word),
            quote,
            backtick,
        });
    }

    /// End a subshell and return the quote state around it.
    fn leave(&mut self) -> Option<char> {
        self.end_command();
        let outer = self.outer.pop()?;
        self.scope = outer.scope;
        self.words = outer.words;
        self.word = outer.word;
        self.in_word = outer.in_word;
        outer.quote
    }

    /// Expand parameter `name`, the inside of `${...}` if `braces`.
    fn expand(&mut self, name: &str, braces: bool, quoted: bool) {
        let end = match name.chars().next() {
            Some('@' | '*') => 1,
            _ => name
                .find(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                .unwrap_or(name.len()),
        };
        let (param, operator) = name.split_at(end);
        let mut values: Vec<String> = match (param, param.parse::<usize>()) {
            ("@" | "*", _) => self.scope.params.iter().skip(1).cloned().collect(),
            (_, Ok(n)) => self.scope.params.get(n).cloned().into_iter().collect(),
            ("HOME", _) => home().into_iter().collect(),
            _ => {
                // Unknown at this point: keep the text.
                let text = if braces {
                    format!("${{{name}}}")
                } else {
                    format!("${name}")
                };
                self.word.push_str(&text);
                self.in_word = true;
                return;
            },
        };
        // `${1:-main}`, `${1:+main}`; other operators leave the value as is.
        let test = operator.strip_prefix(':').unwrap_or(operator);
        let is_set = values.iter().any(|v| !v.is_empty());
        if let Some(text) = test.strip_prefix(['-', '=']).filter(|_| !is_set) {
            values = vec![text.trim_matches(['"', '\'']).to_string()];
        } else if let Some(text) = test.strip_prefix('+').filter(|_| is_set) {
            values = vec![text.trim_matches(['"', '\'']).to_string()];
        }

        if !quoted {
            for (i, value) in values.iter().enumerate() {
                if i > 0 || value.starts_with(char::is_whitespace) {
                    self.end_word();
                }
                for (j, part) in value.split_whitespace().enumerate() {
                    if j > 0 {
                        self.end_word();
                    }
                    self.word.push_str(part);
                    self.in_word = true;
                }
                if value.ends_with(char::is_whitespace) {
                    self.end_word();
                }
            }
        } else if param == "@" {
            self.maybe_no_word = values.is_empty();
            for (i, value) in values.iter().enumerate() {
                if i > 0 {
                    self.end_word();
                }
                self.word.push_str(value);
                self.in_word = true;
            }
        } else {
            self.word.push_str(&values.join(" "));
        }
    }

    fn end_command(&mut self) {
        self.end_word();
        self.redirect = false;
        const KEYWORDS: &[&str] = &[
            "then", "do", "else", "elif", "if", "while", "until", "time", "!",
        ];
        let mut words = take(&mut self.words);
        loop {
            match words.first().map(String::as_str) {
                Some("{") => self.function_params.push(self.scope.params.clone()),
                Some(word) if KEYWORDS.contains(&word) => {},
                _ => break,
            }
            words.remove(0);
        }
        let Some(first) = words.first().cloned() else {
            return;
        };

        // Assignments: on their own (or exported) they last, otherwise they
        // belong to the command.
        let mut env = self.scope.env.clone();
        for word in &words {
            if let Some((name, value)) = word.split_once('=')
                && (matches!(name, "GIT_DIR" | "GIT_WORK_TREE" | "GIT_COMMON_DIR")
                    || name.starts_with("GIT_CONFIG"))
            {
                env.push((name.to_string(), value.to_string()));
            } else if is_program(word, "git") {
                break;
            }
        }
        if first == "export" || words.iter().all(|w| w.contains('=')) {
            self.scope.env = env;
            return;
        }

        match first.as_str() {
            "}" => {
                if let Some(params) = self.function_params.pop() {
                    self.scope.params = params;
                }
                return;
            },
            "shift" => {
                let count = words.get(1).and_then(|n| n.parse().ok()).unwrap_or(1);
                let end = self.scope.params.len().min(1 + count);
                self.scope.params.drain(1.min(end)..end);
                return;
            },
            "cd" | "pushd" => {
                let dir = words[1..]
                    .iter()
                    .find(|w| !matches!(w.as_str(), "--" | "-P" | "-L"));
                match dir {
                    // Unknown until run time: check the current place.
                    Some(dir) if dir == "-" || dir.contains('$') => {},
                    Some(dir) => self.scope.dirs.push(dir.clone()),
                    None => self.scope.dirs.extend(home()),
                }
                return;
            },
            _ => {},
        }

        let nested = self.nesting + 1;
        if self.follow_calls && nested <= MAX_NESTING && self.functions.contains(&first) {
            // Read the text again with the arguments of this call.
            let scope = self.scope.with_params(words.clone());
            scan(self.text, scope, nested, false, self.found);
        }
        for (i, word) in words.iter().enumerate() {
            let rest = &words[i + 1..];
            if is_program(word, "git") {
                self.found.push(GitCommand {
                    dirs: self.scope.dirs.clone(),
                    env,
                    args: rest.to_vec(),
                });
                break;
            }
            if nested > MAX_NESTING {
                continue;
            }
            let mut inner = self.scope.clone();
            inner.env = env.clone();
            if word == "eval" {
                scan(&rest.join(" "), inner, nested, true, self.found);
            } else if ["sh", "bash", "dash", "zsh", "ksh"]
                .iter()
                .any(|shell| is_program(word, shell))
            {
                let script = script_index(rest);
                if let Some(at) = script {
                    let inner = inner.with_params(rest[at + 1..].to_vec());
                    scan(&rest[at], inner, nested, true, self.found);
                }
                // An option this lexer does not know may have moved the
                // script, so look at the other words as well.
                for (at, text) in rest.iter().enumerate() {
                    if Some(at) != script && text.contains("git") && text.contains(' ') {
                        let inner = inner.with_params(Vec::new());
                        scan(text, inner, nested, true, self.found);
                    }
                }
            }
        }
    }
}

/// Index of the script in the arguments of `sh`: the first operand if there
/// is a `-c` option.
fn script_index(args: &[String]) -> Option<usize> {
    let mut command = false;
    let mut i = 0;
    while let Some(arg) = args.get(i) {
        if arg == "--" || arg == "-" {
            i += 1;
            break;
        }
        let Some(cluster) = arg.strip_prefix(['-', '+']) else {
            break;
        };
        if !cluster.starts_with('-') {
            command |= cluster.contains('c');
            // `-o pipefail`, `-O extglob`
            i += cluster.matches(['o', 'O']).count();
        }
        i += 1;
    }
    (command && i < args.len()).then_some(i)
}

/// Whether `word` runs `name`, by path or not.
fn is_program(word: &str, name: &str) -> bool {
    let base = word.rsplit(['/', '\\']).next().unwrap_or(word);
    base.strip_suffix(".exe").unwrap_or(base) == name
}

fn home() -> Option<String> {
    std::env::var("HOME").ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn commands(text: &str, args: &[&str]) -> Vec<GitCommand> {
        let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        git_commands(text, &args)
    }

    fn found(text: &str, args: &[&str]) -> Vec<String> {
        commands(text, args)
            .iter()
            .map(|c| c.args.join(" "))
            .collect()
    }

    #[test]
    fn finds_commands_between_separators() {
        assert_eq!(
            found("cd x && git add . ; git commit -m 'a; b' | cat", &[]),
            ["add .", "commit -m a; b"]
        );
        assert_eq!(found("X=1 exec /usr/bin/git push -f", &[]), ["push -f"]);
        assert_eq!(found("echo hi", &[]), Vec::<String>::new());
    }

    #[test]
    fn quoting_does_not_hide_git() {
        assert_eq!(found(r#"g'i't pu"s"h --for\ce"#, &[]), ["push --force"]);
    }

    #[test]
    fn arguments_reach_the_command() {
        assert_eq!(found("git push", &["-f", "origin"]), ["push -f origin"]);
        assert!(found(r#"f() { git push "$@"; }; f"#, &["-f"]).contains(&"push -f".into()));
        assert_eq!(
            found("git push origin $1 && true", &["main"]),
            ["push origin main"]
        );
        assert_eq!(
            found("git push origin HEAD:${1:-main} #", &["x"]),
            ["push origin HEAD:x"]
        );
        assert_eq!(
            found("git push origin HEAD:${1:-main}", &[]),
            ["push origin HEAD:main"]
        );
        // Unquoted parameters are split, quoted ones are not.
        assert_eq!(
            commands("git push $1 #", &["-f origin"])[0].args,
            ["push", "-f", "origin"]
        );
        // An empty "$@" is no argument.
        assert_eq!(
            commands(r#"git push origin "$@""#, &[])[0].args,
            ["push", "origin"]
        );
    }

    #[test]
    fn positional_parameters_of_nested_scripts() {
        for (text, args) in [
            (r#"sh -c 'git push "$@"' -"#, &["-f"][..]),
            (r#"bash -o pipefail -ec 'git push $1' name"#, &["-f"]),
            (r#"sh -c '"$@"' - git push"#, &["-f"]),
            (r#"sh -c '$0 push $1' git"#, &["-f"]),
            (r#"sh -c 'eval "git push $1"' -"#, &["-f"]),
            (r#"f() { shift; git push "$@"; }; f"#, &["x", "-f"]),
            (r#"f() { git push "$@"; }; f -f"#, &[]),
            (r#"f() { sh -c "git push $1"; }; f -f"#, &[]),
            (r#"g() { git push "$@"; }; f() { g "$@"; }; f"#, &["-f"]),
            (r#"sh -c "sh -c 'git push \"\$1\"' - \"\$1\"" -"#, &["-f"]),
        ] {
            let all = found(text, args);
            assert!(all.contains(&"push -f".into()), "{text}: {all:?}");
        }
    }

    #[test]
    fn nested_shells_and_substitutions() {
        assert_eq!(found("sh -c 'git push -f'", &[]), ["push -f"]);
        assert_eq!(found("eval \"git push -f\"", &[]), ["push -f"]);
        assert_eq!(found("echo \"$(git push -f)\"", &[])[0], "push -f");
        assert_eq!(found("echo `git push -f`", &[]), ["push -f"]);
        // The surrounding command goes on after the substitution.
        assert_eq!(found("git push $(true) -f", &[]), ["push -f"]);
        assert_eq!(found("git push `true` -f", &[]), ["push -f"]);
        assert_eq!(found("echo \"$(date)\" && git push -f", &[]), ["push -f"]);
    }

    #[test]
    fn redirections_and_comments_are_not_arguments() {
        for text in [
            "git push origin >/dev/null 2>&1",
            "git push 2> /dev/null origin",
            "git push origin &>log",
            "git push origin # a comment",
        ] {
            assert_eq!(commands(text, &[])[0].args, ["push", "origin"], "{text}");
        }
        assert_eq!(found("git push x#y", &[]), ["push x#y"]);
    }

    #[test]
    fn places_are_tracked() {
        let c = commands("cd ../other && git push", &[]);
        assert_eq!(c[0].dirs, ["../other"]);
        // A subshell does not move its parent.
        let c = commands("(cd a; cd b; git fetch); git push", &[]);
        assert_eq!(c[0].dirs, ["a", "b"]);
        assert!(c[1].dirs.is_empty());
        assert!(commands("cd \"$x\" && git push", &[])[0].dirs.is_empty());

        let dir = |v: &str| vec![("GIT_DIR".to_string(), v.to_string())];
        for text in [
            "GIT_DIR=x git push",
            "env GIT_DIR=x git push",
            "export GIT_DIR=x; git push",
            "GIT_DIR=x sh -c 'git push'",
        ] {
            assert_eq!(commands(text, &[])[0].env, dir("x"), "{text}");
        }
    }

    #[test]
    fn unterminated_text_does_not_panic() {
        for text in [
            "git push '",
            "git \\",
            "$(",
            "`",
            "\"$(git",
            "\u{e9}'",
            "${",
            "${1:-",
            "$",
            ")",
            "}",
            "(",
            "f()",
            "shift 9",
            ">",
            "x (",
            "f() { f; }; f",
        ] {
            let _ = found(text, &["\u{e9}"]);
        }
    }
}
