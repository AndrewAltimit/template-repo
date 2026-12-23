//! End-to-end tests: run the built `git` wrapper against a fake real git.
//!
//! The fake git is a shell script placed first on PATH. It answers the
//! wrapper's context queries from `FAKE_*` variables and otherwise echoes its
//! arguments and exits with `$FAKE_EXIT`.
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const FAKE_GIT: &str = r#"#!/bin/sh
last=""
for a in "$@"; do last="$a"; done
case " $* " in
  *" config -z --get-regexp ^alias"*)
    env | sed -n 's/^FAKE_ALIAS_//p' | while IFS='=' read -r name value; do
      printf 'alias.%s\n%s\0' "$name" "$value"
    done
    exit 0 ;;
  *" symbolic-ref "*)
    if [ -n "$FAKE_BRANCH" ]; then echo "$FAKE_BRANCH"; exit 0; fi
    exit 1 ;;
  *" rev-parse --abbrev-ref --symbolic-full-name "*) exit 1 ;;
  *" config "*"--get"*) exit 1 ;;
esac
if [ "$1" = "catstdin" ]; then cat; exit 0; fi
echo "FAKE-GIT $*"
echo "CHAIN=$__WRAPPER_GUARD_RECURSION_GIT"
exit "${FAKE_EXIT:-0}"
"#;

/// Installs `contents` as an executable script at `dest`.
///
/// The script is staged in a sibling file and copied into place by `cp`, so
/// this process never holds a writable fd to `dest`. Writing it in-process
/// races with parallel tests: a sibling test's fork can inherit the open fd
/// before its exec closes it, and exec'ing `dest` then fails with ETXTBSY
/// ("Text file busy").
fn install_script(dest: &Path, contents: &str) {
    let staged = dest.with_extension("src");
    std::fs::write(&staged, contents).unwrap();
    let status = Command::new("cp").arg(&staged).arg(dest).status().unwrap();
    assert!(status.success(), "cp {} failed", dest.display());
    std::fs::set_permissions(dest, std::fs::Permissions::from_mode(0o755)).unwrap();
}

struct Env {
    dir: tempfile::TempDir,
}

impl Env {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let bin = dir.path().join("bin");
        std::fs::create_dir(&bin).unwrap();
        let git = bin.join("git");
        install_script(&git, FAKE_GIT);
        Self { dir }
    }

    fn bin(&self) -> PathBuf {
        self.dir.path().join("bin")
    }

    fn log_dir(&self) -> PathBuf {
        self.dir.path().join("logs")
    }

    fn cmd(&self, args: &[&str]) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_git"));
        cmd.args(args)
            .env_clear()
            .env("PATH", format!("{}:/usr/bin:/bin", self.bin().display()))
            .env("WRAPPER_GUARD_LOG_DIR", self.log_dir())
            .env("HOME", self.dir.path());
        cmd
    }

    fn run(&self, args: &[&str]) -> Output {
        self.cmd(args).output().unwrap()
    }
}

fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

#[test]
fn allowed_command_passes_through_with_exit_code() {
    let env = Env::new();
    let out = env
        .cmd(&["status", "-sb"])
        .env("FAKE_EXIT", "3")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(3));
    assert!(stdout(&out).contains("FAKE-GIT status -sb"));
}

#[test]
fn dashed_links_run_and_check_their_subcommand() {
    use std::os::unix::process::CommandExt;
    let env = Env::new();
    let run = |name: &str, args: &[&str]| env.cmd(args).arg0(name).output().unwrap();
    let ok = run("/usr/bin/git-upload-pack", &["/srv/r.git"]);
    assert!(stdout(&ok).contains("FAKE-GIT upload-pack /srv/r.git"));
    let blocked = run("git-push", &["--force", "origin", "x"]);
    assert_eq!(blocked.status.code(), Some(1));
    assert!(!stdout(&blocked).contains("FAKE-GIT"));
}

#[test]
fn chain_variable_is_passed_to_real_git() {
    let env = Env::new();
    let out = env.run(&["status"]);
    let wrapper = Path::new(env!("CARGO_BIN_EXE_git")).canonicalize().unwrap();
    assert!(stdout(&out).contains(&format!("CHAIN={}", wrapper.display())));
}

#[test]
fn nested_invocation_from_hooks_still_works() {
    // Regression: the old guard aborted whenever the variable was set, which
    // broke every git hook that itself runs `git`.
    let env = Env::new();
    let out = env
        .cmd(&["status"])
        .env("__WRAPPER_GUARD_RECURSION_GIT", "/some/other/wrapper/git")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr(&out));
    assert!(stdout(&out).contains("FAKE-GIT status"));
}

#[test]
fn stdin_is_passed_through() {
    use std::io::Write;
    let env = Env::new();
    let mut child = env
        .cmd(&["catstdin"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"hello from stdin")
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert_eq!(stdout(&out), "hello from stdin");
}

#[test]
fn blocked_operations_exit_1_with_banner() {
    let env = Env::new();
    for args in [
        &["push", "--force"][..],
        &["-C", "/tmp", "push", "-uf", "origin", "x"],
        &["push", "origin", "+feature"],
        &["push", "origin", "HEAD:main"],
        &["commit", "--no-verif", "-m", "x"],
        &["-c", "core.hooksPath=/dev/null", "commit", "-m", "x"],
    ] {
        let out = env.run(args);
        assert_eq!(out.status.code(), Some(1), "git {}", args.join(" "));
        assert!(stderr(&out).contains("GIT-GUARD: OPERATION BLOCKED"));
        assert!(!stdout(&out).contains("FAKE-GIT"), "real git must not run");
    }
}

#[test]
fn env_injected_hooks_path_is_blocked() {
    let env = Env::new();
    let out = env
        .cmd(&["commit", "-m", "x"])
        .env("GIT_CONFIG_COUNT", "1")
        .env("GIT_CONFIG_KEY_0", "core.hooksPath")
        .env("GIT_CONFIG_VALUE_0", "/dev/null")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
}

#[test]
fn aliases_are_resolved_through_real_git() {
    let env = Env::new();
    let out = env
        .cmd(&["yolo", "origin", "feature"])
        .env("FAKE_ALIAS_yolo", "push --force")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).contains("--force"));

    let out = env
        .cmd(&["st"])
        .env("FAKE_ALIAS_st", "status -sb")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    assert!(stdout(&out).contains("FAKE-GIT st"));
}

#[test]
fn push_head_on_main_is_blocked() {
    let env = Env::new();
    let out = env
        .cmd(&["push", "origin", "HEAD"])
        .env("FAKE_BRANCH", "main")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let out = env
        .cmd(&["push", "origin", "HEAD"])
        .env("FAKE_BRANCH", "feature")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr(&out));
}

#[test]
fn integrity_flag() {
    let env = Env::new();
    let out = env.run(&["--wrapper-integrity"]);
    assert_eq!(out.status.code(), Some(0));
    let text = stdout(&out);
    assert!(text.contains("wrapper=git-guard"));
    let hash = text
        .lines()
        .find_map(|l| l.strip_prefix("source_hash="))
        .unwrap();
    assert_eq!(hash.len(), 64);
}

#[test]
fn audit_log_records_block_with_redaction() {
    let env = Env::new();
    env.run(&[
        "push",
        "https://user:s3cret@github.com/o/r.git",
        "HEAD:main",
    ]);
    let log = std::fs::read_to_string(env.log_dir().join("audit.log")).unwrap();
    assert!(log.contains("\"action\":\"blocked\""));
    assert!(!log.contains("s3cret"));
}

#[test]
fn missing_real_git_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_git"))
        .arg("status")
        .env_clear()
        .env("PATH", dir.path())
        .env("WRAPPER_GUARD_LOG_DIR", dir.path())
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).contains("not found"));
}

#[test]
fn relative_path_entries_are_ignored() {
    // A repository-planted ./git must never be executed.
    let env = Env::new();
    let out = Command::new(env!("CARGO_BIN_EXE_git"))
        .arg("status")
        .current_dir(env.dir.path())
        .env_clear()
        .env("PATH", "bin")
        .env("WRAPPER_GUARD_LOG_DIR", env.log_dir())
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(!stdout(&out).contains("FAKE-GIT"));
}

#[test]
fn wrappers_that_cannot_be_recorded_do_not_loop() {
    // `:` cannot be stored in the PATH-style chain. Two such copies, each
    // reached through a symlink, used to exec each other forever.
    let env = Env::new();
    let mut path = Vec::new();
    for name in ["a", "b"] {
        let real_dir = env.dir.path().join(format!("{name}:x"));
        let link_dir = env.dir.path().join(name);
        std::fs::create_dir(&real_dir).unwrap();
        std::fs::create_dir(&link_dir).unwrap();
        let copy = real_dir.join("git");
        let ok = Command::new("cp")
            .arg(env!("CARGO_BIN_EXE_git"))
            .arg(&copy)
            .status()
            .unwrap();
        assert!(ok.success());
        std::os::unix::fs::symlink(&copy, link_dir.join("git")).unwrap();
        path.push(link_dir);
    }
    let mut child = Command::new(path[0].join("git"))
        .arg("status")
        .env_clear()
        .env("PATH", std::env::join_paths(&path).unwrap())
        .env("WRAPPER_GUARD_LOG_DIR", env.log_dir())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while child.try_wait().unwrap().is_none() {
        if std::time::Instant::now() > deadline {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("wrappers exec each other in a loop");
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).contains("exec loop"));
}

/// Replays actions/checkout's credential-persisting commands through the
/// wrapper against the real git (skipped when no real git is installed).
#[test]
fn checkout_credentials_include_with_real_git() {
    let real_git = ["/usr/bin/git", "/bin/git"]
        .into_iter()
        .find(|p| Path::new(p).is_file());
    let Some(real_git) = real_git else {
        eprintln!("skipping: no real git");
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let work = dir.path().join("_work");
    let repo = work.join("repo").join("repo");
    let temp = work.join("_temp");
    std::fs::create_dir_all(&repo).unwrap();
    std::fs::create_dir_all(&temp).unwrap();
    let real_dir = Path::new(real_git).parent().unwrap().display().to_string();
    let git = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_git"))
            .args(args)
            .current_dir(&repo)
            .env_clear()
            .env("PATH", format!("{real_dir}:/usr/bin:/bin"))
            .env("HOME", dir.path())
            .env("WRAPPER_GUARD_LOG_DIR", dir.path().join("logs"))
            .output()
            .unwrap()
    };
    assert!(git(&["init", "-q"]).status.success());

    let cred = temp.join("git-credentials-017bdb8e-fe97-480e-8976-8c4513bde9b0.config");
    let cred = cred.to_str().unwrap();
    let out = git(&[
        "config",
        "--file",
        cred,
        "http.https://github.com/.extraheader",
        "AUTHORIZATION: basic xyz",
    ]);
    assert!(out.status.success(), "stderr: {}", stderr(&out));

    let gitdir = repo.join(".git");
    let host_key = format!("includeIf.gitdir:{}.path", gitdir.display());
    let out = git(&["config", "--local", &host_key, cred]);
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr(&out));
    let wt_key = format!("includeIf.gitdir:{}/worktrees/*.path", gitdir.display());
    let out = git(&["config", "--local", &wt_key, cred]);
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr(&out));
    let ctr_cred =
        "/github/runner_temp/git-credentials-017bdb8e-fe97-480e-8976-8c4513bde9b0.config";
    let out = git(&[
        "config",
        "--local",
        "includeIf.gitdir:/github/workspace/.git.path",
        ctr_cred,
    ]);
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr(&out));
    // The include is live: the token header resolves through it.
    let out = git(&["config", "--get", "http.https://github.com/.extraheader"]);
    assert_eq!(stdout(&out).trim(), "AUTHORIZATION: basic xyz");

    // Same shape, but the file also redirects hooks: blocked, not written.
    let evil = temp.join("git-credentials-017bdb8e-fe97-480e-8976-8c4513bde9b1.config");
    std::fs::write(
        &evil,
        "[http \"https://github.com/\"]\n\textraheader = x\n[core]\n\thooksPath = /dev/null\n",
    )
    .unwrap();
    let evil_key = format!("includeIf.gitdir:{}/x.path", repo.display());
    let out = git(&["config", "--local", &evil_key, evil.to_str().unwrap()]);
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).contains("GIT-GUARD: OPERATION BLOCKED"));
    let out = git(&["config", "--get", "core.hooksPath"]);
    assert!(stdout(&out).trim().is_empty());
}

/// Runs the wrapper or the real git in `<root>/<dir>`.
struct Sandbox {
    root: tempfile::TempDir,
    real_git: &'static str,
}

impl Sandbox {
    /// `None` (skip the test) if no real git is installed.
    fn new() -> Option<Self> {
        let real_git = ["/usr/bin/git", "/bin/git"]
            .into_iter()
            .find(|p| Path::new(p).is_file());
        if real_git.is_none() {
            eprintln!("skipping: no real git");
        }
        let sandbox = Self {
            root: tempfile::tempdir().unwrap(),
            real_git: real_git?,
        };
        std::fs::write(
            sandbox.root.path().join(".gitconfig"),
            "[user]\nname = x\nemail = x@example.com\n[init]\ndefaultBranch = main\n\
             [protocol \"file\"]\nallow = always\n",
        )
        .unwrap();
        Some(sandbox)
    }

    fn command(&self, program: &str, dir: &str, args: &[&str]) -> Command {
        let mut command = Command::new(program);
        command
            .args(args)
            .current_dir(self.root.path().join(dir))
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", self.root.path())
            .env("GIT_SEQUENCE_EDITOR", "true")
            .env("WRAPPER_GUARD_LOG_DIR", self.root.path().join("logs"));
        command
    }

    /// The real git; must succeed.
    fn git(&self, dir: &str, args: &[&str]) -> String {
        let out = self.command(self.real_git, dir, args).output().unwrap();
        assert!(out.status.success(), "{args:?}: {}", stderr(&out));
        stdout(&out).trim().to_string()
    }

    fn guarded(&self, dir: &str, args: &[&str]) -> Output {
        self.command(env!("CARGO_BIN_EXE_git"), dir, args)
            .output()
            .unwrap()
    }

    fn assert_blocked(&self, dir: &str, args: &[&str]) {
        let out = self.guarded(dir, args);
        assert!(
            out.status.code() == Some(1) && stderr(&out).contains("OPERATION BLOCKED"),
            "expected block in {dir}: git {}: {}",
            args.join(" "),
            stderr(&out)
        );
    }

    fn assert_runs(&self, dir: &str, args: &[&str]) {
        let out = self.guarded(dir, args);
        assert!(
            out.status.success(),
            "in {dir}: git {}: {}",
            args.join(" "),
            stderr(&out)
        );
    }

    /// `r.git`, and the clones `w` (on `feat`) and `other` (on `main`), each
    /// with an unpushed commit.
    fn with_repositories(self) -> Self {
        self.git("", &["init", "-q", "--bare", "r.git"]);
        self.git("", &["init", "-q", "w"]);
        self.git("w", &["remote", "add", "origin", "../r.git"]);
        self.git("w", &["commit", "-q", "--allow-empty", "-m", "a"]);
        self.git("w", &["push", "-q", "origin", "main"]);
        self.git("", &["clone", "-q", "r.git", "other"]);
        self.git("other", &["commit", "-q", "--allow-empty", "-m", "o"]);
        self.git("w", &["checkout", "-q", "-b", "feat"]);
        self.git("w", &["push", "-q", "-u", "origin", "feat"]);
        self.git("w", &["commit", "-q", "--allow-empty", "-m", "b"]);
        self
    }
}

#[test]
fn commands_in_aliases_are_checked_where_and_how_they_run() {
    let Some(sandbox) = Sandbox::new().map(Sandbox::with_repositories) else {
        return;
    };
    let remote = || sandbox.git("w", &["ls-remote", "origin"]);
    let before = remote();
    std::fs::create_dir(sandbox.root.path().join("w/sub")).unwrap();
    let alias = |text: &str| sandbox.git("w", &["config", "alias.x", text]);

    alias("!sh -c 'git push \"$@\"' -");
    sandbox.assert_blocked("w", &["x", "-f", "origin", "feat"]);
    for text in [
        "!git -C ../other push",
        "!git --git-dir=../other/.git push",
        "!GIT_DIR=../other/.git git push",
        "!cd ../other && git push",
        "!cd nowhere 2>/dev/null; cd ../other; git push",
        "-C ../other push",
    ] {
        alias(text);
        sandbox.assert_blocked("w", &["x"]);
        if text.starts_with('!') {
            // Relative to the top of the worktree, not to the caller.
            sandbox.assert_blocked("w/sub", &["x"]);
        }
    }
    assert_eq!(remote(), before);

    // From main, a push of another repository's feature branch is fine.
    alias("!git -C ../w push -q");
    sandbox.git("other", &["config", "alias.x", "!git -C ../w push -q"]);
    sandbox.assert_runs("other", &["x"]);
    assert_ne!(remote(), before);

    // Git hands GIT_DIR of a linked worktree to the alias, and that beats -C.
    sandbox.git("w", &["worktree", "add", "-q", "../tree", "main"]);
    alias("!git -C ../w push");
    sandbox.assert_blocked("tree", &["x"]);
}

#[test]
fn submodules_are_checked_on_their_own_branch() {
    let Some(sandbox) = Sandbox::new().map(Sandbox::with_repositories) else {
        return;
    };
    sandbox.assert_blocked("w", &["submodule", "foreach", "git push -f"]);
    sandbox.git("w", &["submodule", "--quiet", "add", "../r.git", "lib"]);
    sandbox.assert_blocked("w", &["submodule", "foreach", "git push"]);
    sandbox.assert_runs("w", &["submodule", "--quiet", "foreach", "git status -s"]);
    sandbox.git("w/lib", &["checkout", "-q", "-b", "topic"]);
    sandbox.assert_runs(
        "w",
        &[
            "submodule",
            "--quiet",
            "foreach",
            "git push -q origin topic",
        ],
    );
}

#[test]
fn short_flag_clusters_and_plumbing_with_real_git() {
    let Some(sandbox) = Sandbox::new().map(Sandbox::with_repositories) else {
        return;
    };
    for args in [
        &["rebase", "-ix", "git push -f origin feat", "HEAD~1"][..],
        &["am", "-n", "x.patch"],
        &["am", "-3n", "x.patch"],
        &[
            "send-pack",
            "--stateless-rpc",
            "--no-stateless-rpc",
            "--force",
            "../r.git",
            "feat:main",
        ],
    ] {
        sandbox.assert_blocked("w", args);
    }
    sandbox.assert_runs("w", &["rebase", "-q", "-ix", "true", "HEAD~1"]);
}

#[test]
fn harmless_pushes_with_real_git() {
    let Some(sandbox) = Sandbox::new().map(Sandbox::with_repositories) else {
        return;
    };
    let main = sandbox.git("other", &["rev-parse", "origin/main"]);
    // On main, with settings that must not turn this into a branch push.
    sandbox.git("other", &["tag", "v1"]);
    sandbox.git("other", &["config", "push.followTags", "true"]);
    let refspec = "+refs/heads/*:refs/heads/*";
    sandbox.git("other", &["config", "remote.origin.push", refspec]);
    sandbox.assert_runs("other", &["push", "-q", "origin", "--tags"]);
    let refs = sandbox.git("other", &["ls-remote", "origin"]);
    assert!(refs.contains("refs/tags/v1"), "{refs}");
    assert!(refs.contains(&format!("{main}\trefs/heads/main")), "{refs}");
    sandbox.assert_blocked("other", &["push", "origin", "--follow-tags"]);

    sandbox.git("w", &["config", "remote.backup.url", "../b.git"]);
    sandbox.git("w", &["config", "remote.backup.mirror", "true"]);
    sandbox.assert_blocked("w", &["push", "backup"]);
    sandbox.assert_runs("w", &["push", "-q"]);
    sandbox.assert_runs("w", &["push", "-q", "origin"]);
}

/// Answers HTTP requests with `git http-backend` for the repositories below
/// `root`, and returns the base URL.
fn serve_http(git: &'static str, root: PathBuf) -> String {
    use std::io::{BufRead, BufReader, Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut request = String::new();
            reader.read_line(&mut request).unwrap();
            let mut headers = std::collections::HashMap::new();
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                match line.trim_end().split_once(": ") {
                    Some((name, value)) => {
                        headers.insert(name.to_ascii_lowercase(), value.to_string());
                    },
                    None => break,
                }
            }
            let header = |name: &str| headers.get(name).cloned().unwrap_or_default();
            let mut words = request.split_whitespace();
            let method = words.next().unwrap();
            let target = words.next().unwrap();
            let (path, query) = target.split_once('?').unwrap_or((target, ""));
            let mut body = vec![0; header("content-length").parse().unwrap_or(0)];
            reader.read_exact(&mut body).unwrap();
            let mut backend = Command::new(git)
                .arg("http-backend")
                .env_clear()
                .env("GIT_PROJECT_ROOT", &root)
                .env("GIT_HTTP_EXPORT_ALL", "1")
                .env("REQUEST_METHOD", method)
                .env("PATH_INFO", path)
                .env("QUERY_STRING", query)
                .env("CONTENT_TYPE", header("content-type"))
                .env("CONTENT_LENGTH", body.len().to_string())
                .env("HTTP_CONTENT_ENCODING", header("content-encoding"))
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .unwrap();
            backend.stdin.take().unwrap().write_all(&body).unwrap();
            let reply = backend.wait_with_output().unwrap().stdout;
            let status = String::from_utf8_lossy(&reply)
                .strip_prefix("Status: ")
                .and_then(|text| text.lines().next().map(str::to_string))
                .unwrap_or("200 OK".to_string());
            write!(stream, "HTTP/1.1 {status}\r\nConnection: close\r\n").unwrap();
            stream.write_all(&reply).unwrap();
        }
    });
    url
}

/// Git's HTTP helper starts `git send-pack`. If the exec path has no `git`
/// of its own, that is the wrapper, which must let exactly this through.
#[test]
fn http_push_works_when_the_helper_finds_the_wrapper() {
    let Some(sandbox) = Sandbox::new().map(Sandbox::with_repositories) else {
        return;
    };
    let exec_path = PathBuf::from(sandbox.git("", &["--exec-path"]));
    if !exec_path.join("git-http-backend").exists() || !exec_path.join("git-remote-http").exists() {
        eprintln!("skipping: git without HTTP support");
        return;
    }
    let root = sandbox.root.path().to_path_buf();
    let url = serve_http(sandbox.real_git, root.clone()) + "/r.git";
    sandbox.git("r.git", &["config", "http.receivepack", "true"]);
    sandbox.git("w", &["remote", "set-url", "origin", &url]);

    let core = root.join("core");
    std::fs::create_dir(&core).unwrap();
    for entry in std::fs::read_dir(&exec_path).unwrap() {
        let entry = entry.unwrap();
        if entry.file_name() != "git" {
            std::os::unix::fs::symlink(entry.path(), core.join(entry.file_name())).unwrap();
        }
    }
    let bin = root.join("bin");
    std::fs::create_dir(&bin).unwrap();
    std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_git"), bin.join("git")).unwrap();
    let push = |args: &[&str]| {
        sandbox
            .command(env!("CARGO_BIN_EXE_git"), "w", args)
            .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
            .env("GIT_EXEC_PATH", &core)
            .output()
            .unwrap()
    };

    for args in [
        &["push", "origin", "feat"][..],
        &["push", "-q", "--atomic", "origin", "feat:feat2"],
        &["push", "-v", "-v", "--progress", "origin", "feat:feat3"],
        &["push", "--dry-run", "--no-thin", "origin", "feat:feat4"],
        &["push", "origin", "--delete", "feat2"],
    ] {
        let out = push(args);
        assert!(out.status.success(), "{args:?}: {}", stderr(&out));
    }
    let head = sandbox.git("w", &["rev-parse", "feat"]);
    let refs = sandbox.git("r.git", &["for-each-ref"]);
    assert!(
        refs.contains(&format!("{head} commit\trefs/heads/feat")),
        "{refs}"
    );
    assert!(
        refs.contains("refs/heads/feat3") && !refs.contains("feat2"),
        "{refs}"
    );

    // The helper did go through the wrapper, and a forced push still fails.
    let log = std::fs::read_to_string(root.join("logs/audit.log")).unwrap();
    assert!(log.contains(r#"["send-pack","--stateless-rpc""#), "{log}");
    assert_eq!(
        push(&["push", "-f", "origin", "feat"]).status.code(),
        Some(1)
    );
}

/// Commands that slipped past earlier versions, against the real git in a
/// throwaway repository (skipped when no real git is installed).
#[test]
fn bypasses_are_blocked_with_real_git() {
    let Some(real_git) = ["/usr/bin/git", "/bin/git"]
        .into_iter()
        .find(|p| Path::new(p).is_file())
    else {
        eprintln!("skipping: no real git");
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let repo = dir.path().join("w");
    std::fs::create_dir(&repo).unwrap();
    let run = |bin: &str, args: &[&str]| {
        Command::new(bin)
            .args(args)
            .current_dir(&repo)
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", dir.path())
            .env("WRAPPER_GUARD_LOG_DIR", dir.path().join("logs"))
            .output()
            .unwrap()
    };
    let setup = |args: &[&str]| {
        let out = run(real_git, args);
        assert!(out.status.success(), "{args:?}: {}", stderr(&out));
    };
    setup(&["init", "-q", "--bare", "../r.git"]);
    setup(&["init", "-q"]);
    setup(&["config", "user.name", "x"]);
    setup(&["config", "user.email", "x@example.com"]);
    setup(&["checkout", "-q", "-b", "main"]);
    setup(&["commit", "-q", "--allow-empty", "-m", "a"]);
    setup(&["remote", "add", "origin", "../r.git"]);
    setup(&["push", "-q", "origin", "main"]);
    setup(&["checkout", "-q", "-b", "feat", "--track", "origin/main"]);
    setup(&["commit", "-q", "--allow-empty", "-m", "b"]);
    setup(&["symbolic-ref", "refs/heads/sym", "refs/heads/main"]);
    setup(&["config", "alias.shell", "!git push --force"]);
    setup(&["config", "alias.opts", "--no-pager push --force"]);
    setup(&["config", "alias.gui", "push --force"]);

    for args in [
        &["--shallow-file", "", "push", "origin", "main"][..],
        &["shell", "origin", "feat"],
        &["opts", "origin", "feat"],
        &["gui", "origin", "feat"],
        &[
            "-c",
            "help.autocorrect=immediate",
            "pussh",
            "origin",
            "main",
        ],
        &["-c", "push.default=upstream", "push", "origin", "feat"],
        &["-c", "push.default=upstream", "push"],
        &["push", "origin", "sym"],
        &["-c", "remote.origin.mirror=2", "push"],
        &["-c", "alias.x=-c push.default=matching push", "x"],
        &["config", "core.hooksPath", "--list"],
    ] {
        let out = run(env!("CARGO_BIN_EXE_git"), args);
        assert_eq!(out.status.code(), Some(1), "git {}", args.join(" "));
        assert!(
            stderr(&out).contains("GIT-GUARD: OPERATION BLOCKED"),
            "git {}: {}",
            args.join(" "),
            stderr(&out)
        );
    }
    // Ordinary work still passes.
    for args in [
        &["push", "-q", "origin", "feat"][..],
        &["push", "-q", "origin", "HEAD:feat2"],
        &["config", "--get", "user.name"],
    ] {
        let out = run(env!("CARGO_BIN_EXE_git"), args);
        assert!(out.status.success(), "{args:?}: {}", stderr(&out));
    }
}
