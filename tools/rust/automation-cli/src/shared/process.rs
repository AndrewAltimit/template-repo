//! Thin, consistent wrappers around `std::process::Command`.
//!
//! Every helper closes stdin (so a child never blocks waiting for a TTY) and
//! produces an `anyhow` error that names the full command line on failure.

use std::ffi::OsStr;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Output, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail};

/// How long to wait for more output from a child that has already exited, per
/// chunk and in total.
const DRAIN_IDLE: Duration = Duration::from_secs(3);
const DRAIN_LIMIT: Duration = Duration::from_secs(30);

/// Run a command, inheriting stdout/stderr so the user sees output in real time.
/// Returns Ok(()) if the command exits 0, Err otherwise.
pub fn run(cmd: &str, args: &[&str]) -> Result<()> {
    run_with_env(cmd, args, &[])
}

/// Like [`run`], but with extra environment variables set on the child only.
pub fn run_with_env(cmd: &str, args: &[&str], env: &[(&str, &str)]) -> Result<()> {
    let status = Command::new(cmd)
        .args(args)
        .envs(env.iter().copied())
        .stdin(Stdio::null())
        .status()
        .with_context(|| format!("failed to execute: {}", display_cmd(cmd, args)))?;
    check_status(cmd, args, status)
}

/// Run a command in a specific working directory.
pub fn run_in(dir: &Path, cmd: &str, args: &[&str]) -> Result<()> {
    let status = Command::new(cmd)
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::null())
        .status()
        .with_context(|| {
            format!(
                "failed to execute in {}: {}",
                dir.display(),
                display_cmd(cmd, args)
            )
        })?;
    check_status(cmd, args, status)
}

/// Run a command and capture its stdout as a string (stderr is inherited).
pub fn run_capture(cmd: &str, args: &[&str]) -> Result<String> {
    let output = Command::new(cmd)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::inherit())
        .output()
        .with_context(|| format!("failed to execute: {}", display_cmd(cmd, args)))?;
    check_status(cmd, args, output.status)?;
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Run a command capturing both stdout and stderr, without judging the exit
/// status. Use this when the caller needs to inspect stderr (e.g. to classify
/// a `git push` rejection).
pub fn run_output(cmd: &str, args: &[&str]) -> Result<Output> {
    Command::new(cmd)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .with_context(|| format!("failed to execute: {}", display_cmd(cmd, args)))
}

/// Run a command silently, returning Ok(true) if exit 0, Ok(false) if non-zero,
/// Err only when the process could not be spawned.
pub fn run_check(cmd: &str, args: &[&str]) -> Result<bool> {
    let status = Command::new(cmd)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .with_context(|| format!("failed to execute: {}", display_cmd(cmd, args)))?;
    Ok(status.success())
}

/// Run a command with retries and exponential backoff
/// (`initial_delay_secs`, then doubling).
/// Returns Ok(()) if any attempt succeeds, Err with the last error otherwise.
pub fn run_with_retries(
    cmd: &str,
    args: &[&str],
    max_retries: u32,
    initial_delay_secs: u64,
) -> Result<()> {
    let mut attempt = 0;
    loop {
        match run(cmd, args) {
            Ok(()) => return Ok(()),
            Err(e) if attempt >= max_retries => return Err(e),
            Err(e) => {
                let delay = backoff_secs(initial_delay_secs, attempt);
                eprintln!(
                    "[retry] {cmd} failed (attempt {}/{}), retrying in {delay}s: {e}",
                    attempt + 1,
                    max_retries + 1,
                );
                std::thread::sleep(Duration::from_secs(delay));
                attempt += 1;
            },
        }
    }
}

/// Exponential backoff: `initial * 2^attempt`, saturating instead of overflowing.
pub fn backoff_secs(initial: u64, attempt: u32) -> u64 {
    initial.saturating_mul(2u64.saturating_pow(attempt))
}

/// Run a command with stdin from a file, capture stdout, and enforce a timeout.
/// Returns the captured stdout on success. Kills the process on timeout (on
/// Linux with everything it started, so nothing keeps editing files after we
/// give up on it).
///
/// Stdout is drained in a separate thread to prevent deadlocks when the child
/// writes more than the OS pipe buffer capacity (~64KB). A background process
/// that inherited stdout does not hold up the result.
pub fn run_capture_with_timeout(
    cmd: &str,
    args: &[&str],
    stdin_path: &Path,
    timeout: Duration,
) -> Result<String> {
    let stdin_file = std::fs::File::open(stdin_path)
        .with_context(|| format!("failed to open stdin file: {}", stdin_path.display()))?;

    let mut command = Command::new(cmd);
    command
        .args(args)
        .stdin(stdin_file)
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit());
    #[cfg(target_os = "linux")]
    isolate_process_group(&mut command);
    let mut child = command
        .spawn()
        .with_context(|| format!("failed to spawn: {}", display_cmd(cmd, args)))?;

    let mut stdout_pipe = child
        .stdout
        .take()
        .ok_or_else(|| anyhow!("child stdout was not captured"))?;
    let (sender, receiver) = mpsc::channel::<Vec<u8>>();
    std::thread::spawn(move || {
        let mut chunk = [0u8; 8192];
        while let Ok(n) = stdout_pipe.read(&mut chunk) {
            if n == 0 || sender.send(chunk[..n].to_vec()).is_err() {
                break;
            }
        }
    });

    let waited = wait_timeout(&mut child, timeout);
    if !matches!(waited, Ok(Some(_))) {
        #[cfg(target_os = "linux")]
        kill_process_group(&child);
        let _ = child.kill();
        let _ = child.wait();
    }
    // Everything the child wrote is in the pipe by now. Stop at end of file, or
    // once a leftover process holding the pipe open has been silent for a while
    // (or keeps writing past the drain limit).
    let mut stdout = Vec::new();
    let drain_start = Instant::now();
    while drain_start.elapsed() < DRAIN_LIMIT {
        match receiver.recv_timeout(DRAIN_IDLE) {
            Ok(chunk) => stdout.extend(chunk),
            Err(_) => break,
        }
    }

    match waited {
        Ok(Some(status)) => {
            check_status(cmd, args, status)?;
            Ok(String::from_utf8_lossy(&stdout).into_owned())
        },
        Ok(None) => bail!("{cmd} timed out after {}s", timeout.as_secs()),
        Err(e) => bail!("error waiting for {cmd}: {e}"),
    }
}

/// Start the child in its own process group, so a timeout can kill its
/// descendants too. A separate group no longer gets the terminal's Ctrl-C, so
/// the child is also set to die with this process.
#[cfg(target_os = "linux")]
fn isolate_process_group(command: &mut Command) {
    use std::os::unix::process::CommandExt;
    command.process_group(0);
    // SAFETY: prctl is async-signal-safe and touches no memory of ours.
    unsafe {
        command.pre_exec(|| {
            if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL) == -1 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
}

#[cfg(target_os = "linux")]
fn kill_process_group(child: &std::process::Child) {
    if let Ok(pgid) = libc::pid_t::try_from(child.id()) {
        // SAFETY: plain syscall. The child is not reaped yet when this is
        // called after a timeout, so its group ID cannot have been reused.
        unsafe {
            libc::killpg(pgid, libc::SIGKILL);
        }
    }
}

/// Check if an executable exists on `PATH` (no subprocess spawned).
pub fn command_exists(cmd: &str) -> bool {
    find_on_path(cmd).is_some()
}

/// Locate an executable on `PATH`, honouring `PATHEXT` on Windows.
pub fn find_on_path(cmd: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    find_in_dirs(cmd, std::env::split_paths(&path_var))
}

fn find_in_dirs(cmd: &str, dirs: impl Iterator<Item = PathBuf>) -> Option<PathBuf> {
    // A path with a separator is checked directly rather than searched for.
    if Path::new(cmd).components().count() > 1 {
        let p = PathBuf::from(cmd);
        return is_executable(&p).then_some(p);
    }
    let exts = executable_extensions();
    for dir in dirs {
        for ext in &exts {
            let mut candidate = dir.join(cmd);
            if !ext.is_empty() {
                let mut name = candidate.into_os_string();
                name.push(ext);
                candidate = PathBuf::from(name);
            }
            if is_executable(&candidate) {
                return Some(candidate);
            }
        }
    }
    None
}

#[cfg(windows)]
fn executable_extensions() -> Vec<String> {
    let mut exts = vec![String::new()];
    let pathext = std::env::var("PATHEXT").unwrap_or_else(|_| ".EXE;.CMD;.BAT;.COM".into());
    exts.extend(
        pathext
            .split(';')
            .filter(|e| !e.is_empty())
            .map(str::to_string),
    );
    exts
}

#[cfg(not(windows))]
fn executable_extensions() -> Vec<String> {
    vec![String::new()]
}

#[cfg(unix)]
fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    path.metadata()
        .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn is_executable(path: &Path) -> bool {
    path.is_file()
}

/// A `Command` that re-invokes this very binary. Used to run CI stages from
/// the review commands without depending on any shell wrapper being present.
pub fn self_command() -> Result<Command> {
    let exe = std::env::current_exe().context("cannot locate the automation-cli executable")?;
    Ok(Command::new(exe))
}

/// Wait for a child with a deadline. Returns Ok(None) on timeout.
pub fn wait_timeout(
    child: &mut std::process::Child,
    timeout: Duration,
) -> std::io::Result<Option<ExitStatus>> {
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(Some(status));
        }
        if start.elapsed() >= timeout {
            return Ok(None);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Replace the `user:token` part of every `scheme://user:token@host` URL.
pub fn redact_url_credentials(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find("://") {
        let (head, tail) = rest.split_at(i + 3);
        out.push_str(head);
        let authority = tail
            .find(|c: char| c == '/' || c.is_whitespace() || matches!(c, '\'' | '"'))
            .unwrap_or(tail.len());
        rest = match tail[..authority].rfind('@') {
            Some(at) => {
                out.push_str("***");
                &tail[at..]
            },
            None => tail,
        };
    }
    out.push_str(rest);
    out
}

/// Command line for error messages, without URL credentials.
fn display_cmd<S: AsRef<OsStr>>(cmd: &str, args: &[S]) -> String {
    let mut s = cmd.to_string();
    for a in args {
        s.push(' ');
        s.push_str(&a.as_ref().to_string_lossy());
    }
    redact_url_credentials(&s)
}

fn check_status(cmd: &str, args: &[&str], status: ExitStatus) -> Result<()> {
    if status.success() {
        Ok(())
    } else {
        bail!("{} exited with {status}", display_cmd(cmd, args));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_doubles_and_saturates() {
        assert_eq!(backoff_secs(2, 0), 2);
        assert_eq!(backoff_secs(2, 1), 4);
        assert_eq!(backoff_secs(2, 3), 16);
        assert_eq!(backoff_secs(2, 200), u64::MAX);
    }

    #[test]
    fn find_in_dirs_locates_executable() {
        let dir = tempfile::tempdir().unwrap();
        let name = if cfg!(windows) { "tool.exe" } else { "tool" };
        let path = dir.path().join(name);
        std::fs::write(&path, "#!/bin/sh\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let found = find_in_dirs("tool", std::iter::once(dir.path().to_path_buf()));
        assert_eq!(found.as_deref(), Some(path.as_path()));
        assert!(find_in_dirs("missing-tool", std::iter::once(dir.path().to_path_buf())).is_none());
    }

    #[cfg(unix)]
    #[test]
    fn find_in_dirs_skips_non_executable() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("plain"), "data").unwrap();
        assert!(find_in_dirs("plain", std::iter::once(dir.path().to_path_buf())).is_none());
    }

    #[test]
    fn run_check_reports_spawn_failure_as_error() {
        assert!(run_check("definitely-not-a-real-binary-xyz", &[]).is_err());
    }

    #[test]
    fn errors_do_not_show_url_credentials() {
        let url = "https://x-access-token:TOKEN@github.com/a/b.git";
        assert_eq!(
            display_cmd("git", &["remote", "set-url", "origin", url]),
            "git remote set-url origin https://***@github.com/a/b.git"
        );
        assert_eq!(
            redact_url_credentials(&format!("fatal: '{url}' and {url}: no")),
            "fatal: 'https://***@github.com/a/b.git' and https://***@github.com/a/b.git: no"
        );
        for plain in ["https://github.com/a/@b", "a@b.c", "x://", ""] {
            assert_eq!(redact_url_credentials(plain), plain);
        }
    }

    #[cfg(target_os = "linux")]
    fn capture_sh(script: &str, timeout: Duration) -> Result<String> {
        let stdin = tempfile::NamedTempFile::new().unwrap();
        run_capture_with_timeout("sh", &["-c", script], stdin.path(), timeout)
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn leftover_background_process_does_not_block_capture() {
        let start = Instant::now();
        // stderr is closed so the leftover does not hold the test output open.
        let out = capture_sh("echo hi; sleep 30 2>/dev/null &", Duration::from_secs(60)).unwrap();
        assert_eq!(out, "hi\n");
        assert!(start.elapsed() < Duration::from_secs(20));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn large_output_is_captured_whole() {
        let out = capture_sh("head -c 1000000 /dev/zero", Duration::from_secs(30)).unwrap();
        assert_eq!(out.len(), 1_000_000);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn timeout_kills_descendants() {
        let dir = tempfile::tempdir().unwrap();
        let late = dir.path().join("late");
        let script = format!("(sleep 10; touch '{}') & wait", late.display());
        let start = Instant::now();
        let err = capture_sh(&script, Duration::from_secs(1)).unwrap_err();
        assert!(err.to_string().contains("timed out"), "{err}");
        std::thread::sleep(Duration::from_secs(12).saturating_sub(start.elapsed()));
        assert!(!late.exists(), "a descendant survived the timeout");
    }

    #[test]
    fn display_cmd_joins_args() {
        assert_eq!(display_cmd("git", &["push", "origin"]), "git push origin");
    }
}
