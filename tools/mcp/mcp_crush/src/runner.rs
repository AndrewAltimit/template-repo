//! Subprocess execution boundary.
//!
//! [`CommandRunner`] is the seam between the Crush backend and the operating
//! system, so tests can substitute a fake runner and never spawn processes.
//! [`TokioRunner`] is the real implementation: prompt via stdin (no argv
//! length limits, prompt not visible in `ps`), bounded output capture, and
//! a hard timeout that kills the child and everything it started.

use std::fmt;
use std::io::ErrorKind;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use async_trait::async_trait;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt};
use tokio::process::Command;

/// Maximum captured stderr bytes (the last ones: errors come at the end).
const MAX_STDERR_BYTES: usize = 64 * 1024;
/// How long to wait for the pipes to close once the child has exited. A
/// background process it left behind can hold them open indefinitely.
const PIPE_DRAIN_TIMEOUT: Duration = Duration::from_secs(2);

/// A fully specified command invocation.
#[derive(Clone, Default)]
pub struct CommandSpec {
    /// Program name or path.
    pub program: String,
    /// Arguments (never contain secrets).
    pub args: Vec<String>,
    /// Environment variables to set (values may be secret; never logged).
    pub env: Vec<(String, String)>,
    /// Environment variables to remove from the inherited environment.
    pub env_remove: Vec<String>,
    /// Working directory.
    pub cwd: Option<PathBuf>,
    /// Data written to stdin (then stdin is closed).
    pub stdin: String,
    /// Hard deadline; the child is killed when it elapses.
    pub timeout: Duration,
    /// Maximum captured stdout bytes; the rest is drained and discarded.
    pub max_output_bytes: usize,
}

impl fmt::Debug for CommandSpec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Deliberately omits env values and stdin (may contain secrets/prompts).
        f.debug_struct("CommandSpec")
            .field("program", &self.program)
            .field("args", &self.args)
            .field(
                "env_keys",
                &self.env.iter().map(|(k, _)| k).collect::<Vec<_>>(),
            )
            .field("env_remove", &self.env_remove)
            .field("cwd", &self.cwd)
            .field("stdin_bytes", &self.stdin.len())
            .field("timeout", &self.timeout)
            .finish()
    }
}

/// Result of running a command.
#[derive(Debug, Clone, PartialEq)]
pub enum RunResult {
    /// The process exited (successfully or not).
    Completed {
        /// Whether the exit status was success.
        success: bool,
        /// Exit code, if the process was not killed by a signal.
        code: Option<i32>,
        /// Captured stdout (lossy UTF-8, possibly truncated).
        stdout: String,
        /// Captured stderr (lossy UTF-8, possibly truncated).
        stderr: String,
        /// Whether stdout exceeded `max_output_bytes`.
        stdout_truncated: bool,
    },
    /// The process could not be started.
    SpawnFailed {
        /// OS error kind (`NotFound` means the executable is missing).
        kind: ErrorKind,
        /// OS error message.
        message: String,
    },
    /// The deadline elapsed; the process was killed.
    TimedOut,
    /// Waiting on the process failed.
    Failed(String),
}

/// Executes [`CommandSpec`]s.
#[async_trait]
pub trait CommandRunner: Send + Sync + 'static {
    /// Run the command to completion (or timeout).
    async fn run(&self, spec: CommandSpec) -> RunResult;

    /// Start the command and return at once, ignoring its output. Works
    /// outside an async context and lets the command outlive this process, for
    /// cleanup when a consultation is cancelled.
    fn run_detached(&self, spec: CommandSpec);
}

/// Real runner backed by `tokio::process`.
#[derive(Debug, Default, Clone, Copy)]
pub struct TokioRunner;

/// Which end of an oversized stream to keep.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Keep {
    Head,
    Tail,
}

/// Bounded output of one stream, shared with its reader so that what was read
/// survives giving up on the rest.
#[derive(Debug, Clone)]
struct Capture {
    keep: Keep,
    cap: usize,
    /// Bytes kept so far and whether any were dropped.
    data: Arc<Mutex<(Vec<u8>, bool)>>,
}

impl Capture {
    fn new(keep: Keep, cap: usize) -> Self {
        Self {
            keep,
            cap,
            data: Arc::default(),
        }
    }

    fn push(&self, chunk: &[u8]) {
        let mut guard = self.data.lock().unwrap_or_else(PoisonError::into_inner);
        let (kept, truncated) = &mut *guard;
        match self.keep {
            Keep::Head => {
                let room = self.cap.saturating_sub(kept.len());
                *truncated |= chunk.len() > room;
                kept.extend_from_slice(&chunk[..chunk.len().min(room)]);
            },
            Keep::Tail => {
                kept.extend_from_slice(chunk);
                if kept.len() > self.cap {
                    *truncated = true;
                    let excess = kept.len() - self.cap;
                    kept.drain(..excess);
                }
            },
        }
    }

    /// Read a stream to EOF. Continues draining past the cap so the child
    /// never blocks on a full pipe.
    async fn read<R: AsyncRead + Unpin>(self, reader: Option<R>) {
        let Some(mut reader) = reader else { return };
        let mut buf = [0u8; 8192];
        loop {
            match reader.read(&mut buf).await {
                Ok(0) | Err(_) => break,
                Ok(n) => self.push(&buf[..n]),
            }
        }
    }

    fn text(&self) -> (String, bool) {
        let guard = self.data.lock().unwrap_or_else(PoisonError::into_inner);
        (String::from_utf8_lossy(&guard.0).into_owned(), guard.1)
    }
}

/// Kills the child's process group when dropped, which covers every way out of
/// [`TokioRunner::run`]: normal exit, timeout, and cancellation of the future.
/// Crush runs shell commands, and killing only crush would orphan them. No-op
/// on non-Unix platforms, where only the direct child is killed.
struct ProcessGroup {
    #[cfg(unix)]
    id: Option<libc::pid_t>,
}

impl ProcessGroup {
    #[cfg(unix)]
    fn of(child: &tokio::process::Child) -> Self {
        Self {
            id: child
                .id()
                .and_then(|p| libc::pid_t::try_from(p).ok())
                .filter(|p| *p > 0),
        }
    }

    #[cfg(not(unix))]
    fn of(_child: &tokio::process::Child) -> Self {
        Self {}
    }
}

impl Drop for ProcessGroup {
    fn drop(&mut self) {
        #[cfg(unix)]
        if let Some(id) = self.id {
            // SAFETY: killpg only sends a signal. The child was spawned with
            // process_group(0), so the group holds only it and its descendants.
            unsafe {
                libc::killpg(id, libc::SIGKILL);
            }
        }
    }
}

/// The parts of a [`CommandSpec`] shared by both ways of running it.
fn std_command(spec: &CommandSpec) -> std::process::Command {
    let mut cmd = std::process::Command::new(&spec.program);
    cmd.args(&spec.args);
    for key in &spec.env_remove {
        cmd.env_remove(key);
    }
    for (key, value) in &spec.env {
        cmd.env(key, value);
    }
    if let Some(cwd) = &spec.cwd {
        cmd.current_dir(cwd);
    }
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut cmd, 0);
    cmd
}

#[async_trait]
impl CommandRunner for TokioRunner {
    async fn run(&self, spec: CommandSpec) -> RunResult {
        let mut cmd = Command::from(std_command(&spec));
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            // Dropping the child (e.g. on timeout or cancellation) kills it
            // instead of leaking an orphaned process.
            .kill_on_drop(true);

        let mut child = match cmd.spawn() {
            Ok(child) => child,
            Err(e) => {
                return RunResult::SpawnFailed {
                    kind: e.kind(),
                    message: e.to_string(),
                };
            },
        };
        let _group = ProcessGroup::of(&child);

        let stdin = child.stdin.take();
        let input = spec.stdin;
        let writer = async move {
            if let Some(mut pipe) = stdin {
                // A broken pipe just means the child exited early.
                let _ = pipe.write_all(input.as_bytes()).await;
                let _ = pipe.shutdown().await;
            }
        };
        let stdout = Capture::new(Keep::Head, spec.max_output_bytes);
        let stderr = Capture::new(Keep::Tail, MAX_STDERR_BYTES);
        let io = drive_pipes(
            writer,
            stdout.clone().read(child.stdout.take()),
            stderr.clone().read(child.stderr.take()),
        );
        tokio::pin!(io);

        let work = async {
            let mut io_done = false;
            let status = loop {
                tokio::select! {
                    status = child.wait() => break status,
                    () = &mut io, if !io_done => io_done = true,
                }
            };
            if !io_done {
                let _ = tokio::time::timeout(PIPE_DRAIN_TIMEOUT, &mut io).await;
            }
            status
        };
        let status = match tokio::time::timeout(spec.timeout, work).await {
            Ok(Ok(status)) => status,
            Ok(Err(e)) => return RunResult::Failed(format!("Failed to wait for process: {e}")),
            Err(_) => {
                let _ = child.kill().await;
                return RunResult::TimedOut;
            },
        };
        let (stdout, stdout_truncated) = stdout.text();
        RunResult::Completed {
            success: status.success(),
            code: status.code(),
            stdout,
            stderr: stderr.text().0,
            stdout_truncated,
        }
    }

    fn run_detached(&self, spec: CommandSpec) {
        let spawned = std_command(&spec)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        match spawned {
            // Reap it, so a long-running server collects no zombies.
            Ok(mut child) => drop(std::thread::spawn(move || child.wait())),
            Err(e) => tracing::warn!("Could not start {}: {e}", spec.program),
        }
    }
}

/// Drive the three pipes of a child to completion.
async fn drive_pipes(
    stdin: impl Future<Output = ()>,
    stdout: impl Future<Output = ()>,
    stderr: impl Future<Output = ()>,
) {
    tokio::join!(stdin, stdout, stderr);
}

/// Locate an executable the way a shell would, without spawning `which`.
///
/// Names containing a path separator are checked directly. On Windows the
/// `PATHEXT` extensions are tried first: npm installs an extensionless shell
/// script, which Windows cannot run, next to the `.cmd` file.
pub fn find_executable(name: &str) -> Option<PathBuf> {
    let candidate = PathBuf::from(name);
    if candidate.components().count() > 1 || candidate.is_absolute() {
        return candidate.is_file().then_some(candidate);
    }
    let path = std::env::var_os("PATH")?;
    let extensions: Vec<String> = if cfg!(windows) {
        let pathext = std::env::var("PATHEXT").unwrap_or_else(|_| ".EXE;.CMD;.BAT;.COM".into());
        pathext
            .split(';')
            .filter(|e| !e.is_empty())
            .map(str::to_string)
            .chain(std::iter::once(String::new()))
            .collect()
    } else {
        vec![String::new()]
    };
    std::env::split_paths(&path).find_map(|dir| {
        extensions.iter().find_map(|ext| {
            let full = dir.join(format!("{name}{ext}"));
            full.is_file().then_some(full)
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn capture_is_bounded_but_drains() {
        let data: Vec<u8> = (0..20_000u32).map(|i| b'a' + (i % 26) as u8).collect();
        for (keep, expected) in [(Keep::Head, &data[..100]), (Keep::Tail, &data[19_900..])] {
            let capture = Capture::new(keep, 100);
            capture.clone().read(Some(&data[..])).await;
            let (text, truncated) = capture.text();
            assert_eq!(text.as_bytes(), expected, "{keep:?}");
            assert!(truncated);

            let capture = Capture::new(keep, 100);
            capture.clone().read(Some(&b"short"[..])).await;
            assert_eq!(capture.text(), ("short".to_string(), false));

            let capture = Capture::new(keep, 100);
            capture.clone().read(None::<&[u8]>).await;
            assert_eq!(capture.text(), (String::new(), false));
        }
    }

    #[cfg(unix)]
    fn sh(script: &str, timeout: Duration) -> CommandSpec {
        CommandSpec {
            program: "sh".into(),
            args: vec!["-c".into(), script.into()],
            timeout,
            max_output_bytes: 1024,
            ..Default::default()
        }
    }

    /// Wait until `pid` is gone (or a zombie nobody reaps in a container).
    #[cfg(unix)]
    async fn assert_dies(pid: &str) {
        for _ in 0..100 {
            let stat = std::fs::read_to_string(format!("/proc/{}/stat", pid.trim()));
            match stat {
                Err(_) => return,
                Ok(s) if s.contains(") Z ") => return,
                Ok(_) => tokio::time::sleep(Duration::from_millis(20)).await,
            }
        }
        panic!("process {pid} is still running");
    }

    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn timeout_and_cancellation_kill_grandchildren() {
        let dir = std::env::temp_dir().join(format!("mcp-crush-tree-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for cancel in [false, true] {
            let pidfile = dir.join(format!("pid-{cancel}"));
            let script = format!("sleep 300 & echo $! > '{}'; wait", pidfile.display());
            if cancel {
                let run = tokio::spawn(async move {
                    TokioRunner.run(sh(&script, Duration::from_secs(60))).await
                });
                tokio::time::sleep(Duration::from_millis(500)).await;
                run.abort();
                assert!(run.await.is_err());
            } else {
                let result = TokioRunner
                    .run(sh(&script, Duration::from_millis(500)))
                    .await;
                assert_eq!(result, RunResult::TimedOut);
            }
            assert_dies(&std::fs::read_to_string(&pidfile).unwrap()).await;
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn leftover_background_process_does_not_lose_the_answer() {
        // The background sleep inherits stdout and keeps the pipe open.
        let spec = sh("sleep 300 & echo $!", Duration::from_secs(20));
        match TokioRunner.run(spec).await {
            RunResult::Completed {
                success, stdout, ..
            } => {
                assert!(success);
                assert_dies(&stdout).await;
            },
            other => panic!("unexpected {other:?}"),
        }
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn long_stderr_keeps_the_final_error() {
        let script = "yes noise | head -c 200000 >&2; echo 'the real error' >&2; exit 3";
        match TokioRunner.run(sh(script, Duration::from_secs(20))).await {
            RunResult::Completed { code, stderr, .. } => {
                assert_eq!(code, Some(3));
                assert!(stderr.ends_with("the real error\n"));
                assert!(stderr.len() <= MAX_STDERR_BYTES);
            },
            other => panic!("unexpected {other:?}"),
        }
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn large_stdin_is_delivered_even_if_ignored() {
        // Far beyond ARG_MAX for one argument and the pipe buffer.
        let mut spec = sh("wc -c", Duration::from_secs(20));
        spec.stdin = "x".repeat(3_000_000);
        match TokioRunner.run(spec.clone()).await {
            RunResult::Completed { stdout, .. } => assert_eq!(stdout.trim(), "3000000"),
            other => panic!("unexpected {other:?}"),
        }
        spec.args[1] = "exit 0".into();
        assert!(matches!(
            TokioRunner.run(spec).await,
            RunResult::Completed { success: true, .. }
        ));
    }

    #[tokio::test]
    async fn missing_executable_reports_not_found() {
        let result = TokioRunner
            .run(CommandSpec {
                program: "definitely-not-a-real-binary-mcp-crush".into(),
                timeout: Duration::from_secs(5),
                max_output_bytes: 1024,
                ..Default::default()
            })
            .await;
        match result {
            RunResult::SpawnFailed { kind, .. } => assert_eq!(kind, ErrorKind::NotFound),
            other => panic!("expected SpawnFailed, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn real_process_output_is_captured() {
        // `rustc` is always present where these tests run (cargo test).
        let Some(rustc) = find_executable("rustc") else {
            return;
        };
        let result = TokioRunner
            .run(CommandSpec {
                program: rustc.to_string_lossy().into_owned(),
                args: vec!["--version".into()],
                stdin: "ignored".into(),
                timeout: Duration::from_secs(30),
                max_output_bytes: 1024,
                ..Default::default()
            })
            .await;
        match result {
            RunResult::Completed {
                success, stdout, ..
            } => {
                assert!(success);
                assert!(stdout.starts_with("rustc "), "{stdout}");
            },
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn debug_hides_env_values_and_stdin() {
        let spec = CommandSpec {
            program: "crush".into(),
            env: vec![("OPENROUTER_API_KEY".into(), "sk-or-v1-secret".into())],
            stdin: "private prompt".into(),
            ..Default::default()
        };
        let dbg = format!("{spec:?}");
        assert!(dbg.contains("OPENROUTER_API_KEY"));
        assert!(!dbg.contains("sk-or-v1-secret"));
        assert!(!dbg.contains("private prompt"));
    }

    #[test]
    fn find_executable_handles_missing_and_paths() {
        assert!(find_executable("definitely-not-a-real-binary-mcp-crush").is_none());
        assert!(find_executable("/definitely/not/here/crush").is_none());
        // The test binary itself is a real file reachable by absolute path.
        let me = std::env::current_exe().unwrap();
        assert_eq!(find_executable(me.to_str().unwrap()), Some(me));
    }
}
