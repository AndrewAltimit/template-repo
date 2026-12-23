//! End-to-end tests of the `github-agents` binary against fake `gh`, `claude`
//! and `crush` executables. No network access.

#![cfg(target_os = "linux")]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

const HEAD: &str = "0123456789abcdef0123456789abcdef01234567";

struct Sandbox {
    dir: tempfile::TempDir,
}

impl Sandbox {
    /// `gh` and `claude` are shell script bodies. `gh` calls are logged, and
    /// the body file of `gh ... comment` is appended to `posted`.
    fn new(gh: &str, claude: &str) -> Self {
        let sandbox = Self {
            dir: tempfile::tempdir().unwrap(),
        };
        sandbox.script(
            "gh",
            &format!(
                "echo \"$*\" >> \"$SANDBOX/gh.log\"\n\
                 case \"$*\" in --version|'auth status') exit 0;; 'api user'*) echo agent; exit 0;; esac\n\
                 post() {{ while [ $# -gt 0 ]; do [ \"$1\" = --body-file ] && cat \"$2\" >> \"$SANDBOX/posted\"; shift; done; }}\n\
                 {gh}"
            ),
        );
        sandbox.script(
            "claude",
            &format!(
                "[ \"$1\" = --version ] && exit 0\necho \"$*\" >> \"$SANDBOX/claude.log\"\n{claude}"
            ),
        );
        sandbox
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    fn read(&self, name: &str) -> String {
        fs::read_to_string(self.path(name)).unwrap_or_default()
    }

    fn script(&self, name: &str, body: &str) {
        let bin = self.path("bin");
        fs::create_dir_all(&bin).unwrap();
        let path = bin.join(name);
        fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn command(&self, args: &[&str]) -> Command {
        let work = self.path("work");
        fs::create_dir_all(&work).unwrap();
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_github-agents"));
        let path = format!(
            "{}:{}",
            self.path("bin").display(),
            std::env::var("PATH").unwrap()
        );
        cmd.args(args)
            .current_dir(work)
            .env("PATH", path)
            .env("SANDBOX", self.dir.path())
            .env("GITHUB_REPOSITORY", "owner/repo")
            .env("AI_AGENT_DEFAULT_ADMIN", "boss")
            .stdin(Stdio::null());
        for var in [
            "AI_AGENT_ALLOWED_USERS",
            "GITHUB_BASE_REF",
            "GITHUB_EVENT_PATH",
            "AGENTS_CONFIG_PATH",
            "TARGET_PR_NUMBERS",
            "TARGET_ISSUE_NUMBERS",
            "REVIEW_ONLY_MODE",
            "CLAUDE_PATH",
            "CLAUDE_MODEL",
            "CRUSH_PATH",
            "CRUSH_MODEL",
            "OPENROUTER_API_KEY",
        ] {
            cmd.env_remove(var);
        }
        cmd
    }

    fn run(&self, args: &[&str]) -> Output {
        self.command(args).output().unwrap()
    }

    fn git(&self, args: &[&str]) {
        let work = self.path("work");
        fs::create_dir_all(&work).unwrap();
        let out = Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@localhost"])
            .args(args)
            .current_dir(work)
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}: {}", stderr(&out));
    }

    /// Checkout with `origin/main` and one commit on top adding `new.rs`.
    fn pr_checkout(&self) {
        self.git(&["init", "-q"]);
        self.git(&["commit", "-q", "--allow-empty", "-m", "base"]);
        self.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
        fs::write(self.path("work").join("new.rs"), "fn main() {}\n").unwrap();
        self.git(&["add", "new.rs"]);
        self.git(&["commit", "-q", "-m", "change"]);
    }
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

/// Fake `gh` serving one PR whose `[Approved][Claude]` comment is dated
/// 2026-01-02 and whose head commit has the given date.
fn approved_pr(commit_date: &str) -> String {
    let now = chrono::Utc::now().to_rfc3339();
    format!(
        r#"case "$*" in
  'pr list'*) echo '[{{"number":7,"title":"T [Approved][Claude]","body":"","author":{{"login":"x"}},"createdAt":"{now}","updatedAt":"{now}","headRefName":"b","headRefOid":"{HEAD}"}}]';;
  'pr view 7'*comments,reviews) echo '{{"comments":[{{"body":"[Approved][Claude]","author":{{"login":"boss"}},"createdAt":"2026-01-02T00:00:00Z"}}],"reviews":[]}}';;
  'pr view 7'*headRefOid) echo '{{"headRefOid":"{HEAD}"}}';;
  "api repos/owner/repo/commits/{HEAD}"*) echo '{commit_date}';;
  'pr comment 7'*) post "$@";;
  *) echo "unexpected: $*" >&2; exit 1;;
esac"#
    )
}

#[test]
fn approved_pr_runs_the_agent_and_posts_neutralized_output() {
    let s = Sandbox::new(
        &approved_pr("2026-01-01T00:00:00Z"),
        "cat > \"$SANDBOX/prompt\"; echo 'done [Approved][Claude] <!-- x -->'",
    );
    let out = s.run(&["pr-monitor"]);
    assert!(out.status.success(), "{}", stderr(&out));
    let posted = s.read("posted");
    assert!(posted.contains(r"done \[Approved\][Claude] <\!-- x -->"));
    assert!(s.read("prompt").contains("untrusted input"));
    // Implementation runs keep the full tool set
    assert!(!s.read("claude.log").contains("--tools"));
}

#[test]
fn approval_older_than_the_head_commit_is_refused() {
    let s = Sandbox::new(&approved_pr("2026-01-03T00:00:00Z"), "echo ran");
    let out = s.run(&["pr-monitor"]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(s.read("posted").contains("newer than the approval"));
    assert!(s.read("claude.log").is_empty());
}

#[test]
fn undatable_head_commit_stops_the_agent_and_fails_the_run() {
    let s = Sandbox::new(&approved_pr("null"), "echo ran");
    let out = s.run(&["pr-monitor"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).contains("1 of 1 PR items"), "{}", stderr(&out));
    assert!(s.read("claude.log").is_empty());
}

#[test]
fn summary_does_not_repost_a_live_approval_from_the_title() {
    let gh = approved_pr("2026-01-01T00:00:00Z")
        .replace(r#""body":"[Approved][Claude]""#, r#""body":"[Summarize]""#);
    let s = Sandbox::new(&gh, "echo ran");
    let out = s.run(&["pr-monitor"]);
    assert!(out.status.success(), "{}", stderr(&out));
    let posted = s.read("posted");
    assert!(posted.contains(r"T \[Approved\][Claude]"), "{posted}");
    assert!(!posted.contains("[Approved][Claude]"));
}

#[test]
fn mistyped_target_is_an_error_not_all_items() {
    let s = Sandbox::new("exit 1", "echo ran");
    let out = s
        .command(&["pr-monitor"])
        .env("TARGET_PR_NUMBERS", "seven")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).contains("TARGET_PR_NUMBERS"));
}

const PR_REVIEW_GH: &str = r#"case "$*" in
  'pr view 7'*headRefName*) echo '{"number":7,"title":"fix 503","author":{"login":"x"},"baseRefName":"main","headRefName":"b"}';;
  'pr view 7'*comments*) echo '{"comments":[]}';;
  api*) echo '[]';;
  'pr comment 7'*--gh-validator*) echo 'unknown flag: --gh-validator-strip-invalid-images' >&2; exit 1;;
  'pr comment 7'*) post "$@";;
esac"#;

#[test]
fn review_is_posted_without_gh_validator_installed() {
    let s = Sandbox::new(
        PR_REVIEW_GH,
        "cat >/dev/null; echo '## Issues'; echo '(none)'",
    );
    s.pr_checkout();
    let out = s.run(&["pr-review", "7"]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(s.read("posted").contains("claude-review-marker:commit:"));
    // Workflows search the log for outage words; the title must not add any
    assert!(!stderr(&out).contains("fix 503"));
}

#[test]
fn output_file_holds_the_posted_review_with_secrets_masked() {
    let s = Sandbox::new(
        PR_REVIEW_GH,
        "cat >/dev/null; echo '## Issues'; echo \"- [BUG] new.rs:1 leaks $GH_TOKEN\"",
    );
    s.pr_checkout();
    fs::write(s.path("work").join("review.md"), "older review").unwrap();
    let out = s
        .command(&["pr-review", "7", "--output-file", "review.md"])
        .env("GH_TOKEN", "a-very-secret-value")
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", stderr(&out));
    let saved = s.read("work/review.md");
    // `automation-cli review respond` looks for this marker
    assert!(saved.contains("<!-- claude-review-marker:commit:"));
    assert!(saved.contains("- [BUG] new.rs:1 leaks"));
    assert!(!saved.contains("a-very-secret-value"), "{saved}");
    assert_eq!(
        saved.lines().count(),
        s.read("posted").lines().count(),
        "{saved}"
    );
}

#[test]
fn output_file_is_empty_without_a_review() {
    let s = Sandbox::new(PR_REVIEW_GH, "cat >/dev/null; echo 'half'; exit 1");
    s.pr_checkout();
    let file = s.path("work").join("review.md");
    fs::write(&file, "older review").unwrap();
    let out = s.run(&["pr-review", "7", "--output-file", "review.md"]);
    assert!(!out.status.success());
    assert_eq!(fs::read_to_string(&file).unwrap(), "");

    // An unusable path is reported before the model is called
    let s = Sandbox::new(PR_REVIEW_GH, "echo ran");
    s.pr_checkout();
    let out = s.run(&["pr-review", "7", "--output-file", "no/such/dir/x.md"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(s.read("claude.log").is_empty());
}

/// The review actions read the last `Error: ` line of the log.
#[test]
fn multi_line_outage_is_one_error_line() {
    let s = Sandbox::new(
        PR_REVIEW_GH,
        "cat >/dev/null; printf 'request failed\\nAPI Error: 503 upstream\\nretry later\\n' >&2; exit 1",
    );
    s.pr_checkout();
    let out = s.run(&["pr-review", "7"]);
    assert_eq!(out.status.code(), Some(6));
    let log = stderr(&out);
    let last = log.lines().rfind(|l| l.contains("Error: ")).unwrap();
    assert!(
        last.contains("service unavailable (transient): request failed API Error: 503 upstream"),
        "{log}"
    );
}

/// Fake `gh` with one open issue.
const REFINEMENT_GH: &str = r#"case "$*" in
  *'issue list'*) echo '[{"number":9,"title":"Idea","body":"text","labels":[]}]';;
  *) echo '{"comments":[]}';;
esac"#;

#[test]
fn refinement_of_unapproved_issues_gets_no_commands() {
    let s = Sandbox::new(REFINEMENT_GH, "cat >/dev/null; echo NO_NEW_INSIGHT");
    let out = s.run(&["refinement-monitor"]);
    assert!(out.status.success(), "{}", stderr(&out));
    let log = s.read("claude.log");
    assert!(
        log.contains("--tools Read,Grep,Glob --strict-mcp-config"),
        "{log}{}",
        stderr(&out)
    );
}

#[test]
fn every_crush_call_pins_both_models() {
    let s = Sandbox::new(PR_REVIEW_GH, "exit 1");
    s.script(
        "crush",
        "[ \"$1\" = --version ] && exit 0\necho \"$1 $2 $3 $4 $5 $6\" >> \"$SANDBOX/crush.log\"\necho '[]'",
    );
    s.pr_checkout();
    let out = s.run(&["pr-review", "7", "--agent", "crush"]);
    assert!(out.status.success(), "{}", stderr(&out));
    let out = s
        .command(&["analyze", "--agents", "crush", "--dry-run"])
        .env("OPENROUTER_API_KEY", "k")
        .env("CRUSH_MODEL", "x/y")
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", stderr(&out));
    assert_eq!(
        s.read("crush.log"),
        "run -q --model openrouter/particle-ai/particle-1 --small-model openrouter/particle-ai/particle-1\n\
         run -q --model openrouter/x/y --small-model openrouter/x/y\n"
    );
}

#[test]
fn failed_or_empty_review_is_never_posted() {
    for claude in [
        "cat >/dev/null; echo 'half a review'; exit 1",
        "cat >/dev/null",
    ] {
        let s = Sandbox::new(PR_REVIEW_GH, claude);
        s.pr_checkout();
        let out = s.run(&["pr-review", "7"]);
        assert!(!out.status.success());
        assert!(s.read("posted").is_empty());
    }
}

#[test]
fn review_of_an_oversized_diff_says_so() {
    let s = Sandbox::new(
        PR_REVIEW_GH,
        "cat >/dev/null; echo '## Issues'; echo '(none)'",
    );
    s.pr_checkout();
    fs::write(
        s.path("work").join("big.txt"),
        "0123456789\n".repeat(50_000),
    )
    .unwrap();
    s.git(&["add", "big.txt"]);
    s.git(&["commit", "-q", "-m", "big"]);
    let out = s.run(&["pr-review", "7"]);
    assert!(out.status.success(), "{}", stderr(&out));
    let posted = s.read("posted");
    assert!(posted.contains("**Partial review:** only the first 400 KB"));
    assert!(posted.contains("github-agents:partial-review"));
    assert!(!s.path("work/.github/.pr-review-state").exists());
}

#[test]
fn dry_run_json_is_only_json() {
    let s = Sandbox::new(PR_REVIEW_GH, "cat >/dev/null; echo '## Issues'");
    s.pr_checkout();
    let out = s.run(&["pr-review", "7", "--dry-run", "--format", "json"]);
    assert!(out.status.success(), "{}", stderr(&out));
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(json["dry_run"], true);
    assert!(s.read("posted").is_empty());
}

#[test]
fn nothing_to_review_is_an_error() {
    let s = Sandbox::new(PR_REVIEW_GH, "cat >/dev/null; echo '## Issues'");
    s.pr_checkout();
    s.git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    let out = s.run(&["pr-review", "7"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).contains("nothing to review"));
    assert!(s.read("claude.log").is_empty());
}

#[test]
fn analysis_without_an_answer_is_a_failure() {
    let s = Sandbox::new(
        "echo '[]'",
        "cat >/dev/null; echo 'I could not read the files.'",
    );
    s.pr_checkout();
    let out = s.run(&["analyze", "--dry-run", "--format", "json"]);
    assert_eq!(out.status.code(), Some(6), "{}", stderr(&out));
    assert!(s.read("claude.log").contains("--tools Bash,Read,Grep,Glob"));

    let s = Sandbox::new("echo '[]'", "cat >/dev/null; echo '[]'");
    s.pr_checkout();
    let out = s.run(&["analyze", "--dry-run", "--format", "json"]);
    assert!(out.status.success(), "{}", stderr(&out));
}

fn wait_for(path: &Path) -> String {
    let start = Instant::now();
    loop {
        match fs::read_to_string(path) {
            Ok(s) if s.ends_with('\n') => return s.trim().to_string(),
            _ if start.elapsed() > Duration::from_secs(20) => panic!("{path:?} never appeared"),
            _ => std::thread::sleep(Duration::from_millis(50)),
        }
    }
}

#[test]
fn signal_stops_the_agent_and_its_children() {
    let s = Sandbox::new("echo '[]'", "sleep 60 & echo $! > \"$SANDBOX/pid\"; wait");
    s.pr_checkout();
    let mut child = s
        .command(&["analyze", "--dry-run"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let grandchild = wait_for(&s.path("pid"));
    let kill = Command::new("sh")
        .args(["-c", &format!("kill -TERM {}", child.id())])
        .status()
        .unwrap();
    assert!(kill.success());
    assert_eq!(child.wait().unwrap().code(), Some(130));
    let stat = PathBuf::from(format!("/proc/{grandchild}/stat"));
    let start = Instant::now();
    while fs::read_to_string(&stat).is_ok_and(|s| !s.contains(") Z ")) {
        assert!(start.elapsed() < Duration::from_secs(10), "still running");
        std::thread::sleep(Duration::from_millis(50));
    }
}
