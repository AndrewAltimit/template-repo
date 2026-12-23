//! [`GitContext`] backed by the real git binary.
//!
//! Queries replay the invocation's repository-selecting global options
//! (`-C`, `-c`, `--git-dir`, ...) and inherit the environment, so they see
//! exactly the config the real command will see, including anything injected
//! on the command line. Commands inside aliases and shell text are looked up
//! where they will run. They only run when needed: alias lookup for
//! subcommands that are not core builtins, branch/upstream/config lookup for
//! `git push`.

use crate::policy::{GitContext, ShellSite};
use std::process::Stdio;
use wrapper_common::binary_finder::RealBinary;

/// Variables that carry git's global options into a shell it starts.
const SHELL_VARS: &[&str] = &[
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_IMPLICIT_WORK_TREE",
    "GIT_NAMESPACE",
    "GIT_CONFIG_PARAMETERS",
];

/// A place to ask git about: where the wrapper was started, or where a
/// command inside an alias or shell text will run.
#[derive(Clone)]
pub struct RealGit<'a> {
    real: &'a RealBinary,
    /// Working directory; `None` is the wrapper's own.
    dir: Option<String>,
    /// Changes to the environment (`None` removes a variable).
    env: Vec<(String, Option<String>)>,
    /// Global options (`-C`, `-c`, `--git-dir`, ...).
    opts: Vec<String>,
}

impl<'a> RealGit<'a> {
    pub fn new(real: &'a RealBinary) -> Self {
        Self {
            real,
            dir: None,
            env: Vec::new(),
            opts: Vec::new(),
        }
    }

    /// Run `git --no-pager <context opts> <args>`; stdout on success.
    fn raw(&self, args: &[&str]) -> Option<String> {
        let mut command = self.real.command();
        if let Some(dir) = &self.dir {
            command.current_dir(dir);
        }
        for (name, value) in &self.env {
            match value {
                Some(value) => command.env(name, value),
                None => command.env_remove(name),
            };
        }
        let output = command
            .arg("--no-pager")
            .args(&self.opts)
            .args(args)
            .env("GIT_TERMINAL_PROMPT", "0")
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .ok()?;
        output
            .status
            .success()
            .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
    }

    /// [`Self::raw`], trimmed; `None` when empty.
    fn git(&self, args: &[&str]) -> Option<String> {
        let text = self.raw(args)?.trim().to_string();
        (!text.is_empty()).then_some(text)
    }
}

impl GitContext for RealGit<'_> {
    fn aliases(&self, name: &str) -> Vec<String> {
        self.config_get_regexp(r"^alias\.")
            .into_iter()
            .filter(|(key, _)| is_alias_key(key, name))
            .map(|(_, value)| value)
            .collect()
    }

    fn enter(&self, opts: &[String], env: &[(String, String)]) -> Box<dyn GitContext + '_> {
        let mut there = self.clone();
        there.opts.extend_from_slice(opts);
        there
            .env
            .extend(env.iter().map(|(k, v)| (k.clone(), Some(v.clone()))));
        Box::new(there)
    }

    /// Git moves to the top of the worktree and hands its global options on
    /// as variables, with exceptions (linked worktrees, submodules). So let
    /// git start a shell the same way and report what it got.
    fn shells(&self, site: ShellSite) -> Vec<Box<dyn GitContext + '_>> {
        let mut report = r#"printf '%s\0' "$(pwd -P)""#.to_string();
        for name in SHELL_VARS {
            report.push_str(&format!(r#" "${name}""#));
        }
        let output = match site {
            ShellSite::TopLevel => self.raw(&[
                "-c",
                &format!("alias.git-guard-context=!{report}"),
                "git-guard-context",
            ]),
            ShellSite::Submodules { recursive } => {
                let mut args = vec!["submodule", "--quiet", "foreach"];
                if recursive {
                    args.push("--recursive");
                }
                args.push(&report);
                self.raw(&args)
            },
        };
        // No repository, or no submodule yet: one may appear before the command
        // runs (`!git submodule update --init && git submodule foreach ...`).
        let Some(output) = output.filter(|output| !output.is_empty()) else {
            return vec![Box::new(self.clone())];
        };
        let fields: Vec<&str> = output.split_terminator('\0').collect();
        fields
            .as_chunks::<{ 1 + SHELL_VARS.len() }>()
            .0
            .iter()
            .map(|shell| {
                let mut there = self.clone();
                there.dir = Some(shell[0].to_string());
                there.opts.clear();
                for (name, value) in SHELL_VARS.iter().zip(&shell[1..]) {
                    let value = (!value.is_empty()).then(|| value.to_string());
                    there.env.push((name.to_string(), value));
                }
                Box::new(there) as Box<dyn GitContext + '_>
            })
            .collect()
    }

    fn is_reachable(&self) -> bool {
        self.raw(&["version"]).is_some()
    }

    fn is_git_command(&self, name: &str) -> bool {
        self.git(&["--list-cmds=main,others"])
            .is_some_and(|out| out.lines().any(|l| l == name))
    }

    fn branch_symref(&self, branch: &str) -> Option<String> {
        self.git(&["symbolic-ref", "--quiet", &format!("refs/heads/{branch}")])
    }

    fn current_branch(&self) -> Option<String> {
        self.git(&["symbolic-ref", "--quiet", "--short", "HEAD"])
    }

    fn push_destination(&self) -> Option<String> {
        self.git(&[
            "rev-parse",
            "--abbrev-ref",
            "--symbolic-full-name",
            "@{push}",
        ])
    }

    fn config_get(&self, key: &str) -> Option<String> {
        self.git(&["config", "--get", key])
    }

    fn config_get_regexp(&self, pattern: &str) -> Vec<(String, String)> {
        // `-z`: "key\nvalue\0", so multi-line values stay intact.
        self.raw(&["config", "-z", "--get-regexp", pattern])
            .map(|out| {
                out.split('\0')
                    .filter(|entry| !entry.is_empty())
                    .map(|entry| match entry.split_once('\n') {
                        Some((k, v)) => (k.to_string(), v.to_string()),
                        None => (entry.to_string(), String::new()),
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    fn config_paths(&self, key: &str) -> Vec<String> {
        self.raw(&["config", "-z", "--type=path", "--get-all", key])
            .map(|out| out.split_terminator('\0').map(str::to_string).collect())
            .unwrap_or_default()
    }

    fn setgid_elevated(&self) -> bool {
        wrapper_common::platform::is_setgid_elevated()
    }

    fn file_exists(&self, path: &str) -> bool {
        std::path::Path::new(path).exists()
    }

    fn config_file_keys(&self, path: &str) -> Option<Vec<String>> {
        // `--file` reads only that file; with includes off, an include inside
        // it shows up as an `include.path` key (and fails the check).
        self.git(&[
            "config",
            "--file",
            path,
            "--no-includes",
            "--name-only",
            "--list",
        ])
        .map(|out| out.lines().map(str::to_string).collect())
    }
}

/// Whether config key `key` defines the alias `name`: `alias.<name>`
/// (case-insensitive) or, in newer git, `alias.<name>.command` (exact).
fn is_alias_key(key: &str, name: &str) -> bool {
    let Some(rest) = key.strip_prefix("alias.") else {
        return false;
    };
    rest.eq_ignore_ascii_case(name) || rest.strip_suffix(".command") == Some(name)
}

#[cfg(test)]
mod tests {
    use super::is_alias_key;

    #[test]
    fn alias_keys() {
        assert!(is_alias_key("alias.co", "co"));
        assert!(is_alias_key("alias.co", "CO"));
        assert!(is_alias_key(
            "alias.r\u{e4}tta till.command",
            "r\u{e4}tta till"
        ));
        assert!(!is_alias_key("alias.Co.command", "co"));
        assert!(!is_alias_key("alias.cob", "co"));
        assert!(!is_alias_key("alias.co.other", "co"));
    }
}
