//! Subprocess execution with timeouts, bounded output capture, and
//! process-tree cleanup.
//!
//! Every external tool (pdflatex, pdftoppm, manim, ...) goes through [`run`],
//! which guarantees that:
//! - stdin is closed, so a tool that tries to prompt fails instead of hanging;
//! - the process is killed when it exceeds its deadline or the call is
//!   cancelled (on Unix the whole process group is killed, so grandchildren
//!   such as the latex runs started by manim die too);
//! - only the last [`OUTPUT_CAP_BYTES`] of stdout/stderr are kept in memory,
//!   so a runaway `\typeout` loop cannot exhaust the server's memory.

use std::fmt;
use std::process::{ExitStatus, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::process::Command;

/// Maximum bytes of stdout/stderr retained per stream (the tail is kept).
pub const OUTPUT_CAP_BYTES: usize = 64 * 1024;

/// How long to wait for output pipes to drain after the process exits.
const PIPE_DRAIN_TIMEOUT: Duration = Duration::from_secs(5);

/// Captured result of a finished process.
#[derive(Debug)]
pub struct CmdOutput {
    pub status: ExitStatus,
    pub stdout: String,
    pub stderr: String,
}

impl CmdOutput {
    /// The last `max_lines` non-empty lines of stderr (falling back to stdout
    /// when stderr is empty), for use in error messages.
    pub fn diagnostic_tail(&self, max_lines: usize) -> String {
        let source = if self.stderr.trim().is_empty() {
            &self.stdout
        } else {
            &self.stderr
        };
        tail_lines(source, max_lines)
    }
}

/// Why a process could not be run to completion.
#[derive(Debug)]
pub enum CmdError {
    /// The executable does not exist on `PATH`.
    NotFound { program: String },
    /// The process exceeded its deadline and was killed.
    Timeout { program: String, secs: u64 },
    /// Any other spawn/wait failure.
    Io {
        program: String,
        source: std::io::Error,
    },
}

impl fmt::Display for CmdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CmdError::NotFound { program } => write!(
                f,
                "'{}' was not found on PATH ({})",
                program,
                install_hint(program)
            ),
            CmdError::Timeout { program, secs } => write!(
                f,
                "'{}' timed out after {}s and was killed (infinite loop or very large job?)",
                program, secs
            ),
            CmdError::Io { program, source } => {
                write!(f, "failed to run '{}': {}", program, source)
            },
        }
    }
}

impl std::error::Error for CmdError {}

/// Suggest which package provides a missing tool.
pub fn install_hint(program: &str) -> &'static str {
    let name = std::path::Path::new(program)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(program);
    match name {
        "pdflatex" | "latex" => "install texlive-latex-base",
        "dvips" | "bibtex" => "install texlive-binaries",
        "pdfinfo" | "pdftoppm" => "install poppler-utils",
        "pdf2svg" => "install pdf2svg",
        "manim" => "pip install manim",
        "dvisvgm" => "install dvisvgm; manim needs it for Tex and MathTex",
        _ => "install it or use the mcp-content-creation Docker image",
    }
}

/// Run `cmd` to completion with a deadline.
///
/// `program` is only used for error messages. The command's stdin, stdout, and
/// stderr are overridden by this function.
pub async fn run(
    mut cmd: Command,
    program: &str,
    timeout: Duration,
) -> Result<CmdOutput, CmdError> {
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(unix)]
    cmd.process_group(0);

    let mut child = cmd.spawn().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            CmdError::NotFound {
                program: program.to_string(),
            }
        } else {
            CmdError::Io {
                program: program.to_string(),
                source: e,
            }
        }
    })?;

    let group = ProcessGroup::of(&child);
    let stdout = SharedTail::default();
    let stderr = SharedTail::default();
    let mut readers = tokio::task::JoinSet::new();
    readers.spawn(read_tail(child.stdout.take(), stdout.clone()));
    readers.spawn(read_tail(child.stderr.take(), stderr.clone()));

    let status = match tokio::time::timeout(timeout, child.wait()).await {
        Ok(Ok(status)) => status,
        Ok(Err(e)) => {
            return Err(CmdError::Io {
                program: program.to_string(),
                source: e,
            });
        },
        Err(_) => {
            group.kill();
            let _ = child.kill().await;
            return Err(CmdError::Timeout {
                program: program.to_string(),
                secs: timeout.as_secs(),
            });
        },
    };

    // A grandchild that inherited the pipes could keep them open after the
    // main process exits: bound the wait for EOF, then kill the group and keep
    // whatever was read.
    let drain = async { while readers.join_next().await.is_some() {} };
    if tokio::time::timeout(PIPE_DRAIN_TIMEOUT, drain)
        .await
        .is_err()
    {
        group.kill();
        readers.shutdown().await;
    }
    Ok(CmdOutput {
        status,
        stdout: take_tail(&stdout),
        stderr: take_tail(&stderr),
    })
}

/// Output shared with a reader task, so what was read survives aborting it.
type SharedTail = Arc<Mutex<Vec<u8>>>;

/// Read a stream to EOF, keeping (up to twice) the last [`OUTPUT_CAP_BYTES`].
async fn read_tail<R: AsyncRead + Unpin>(reader: Option<R>, kept: SharedTail) {
    let Some(mut reader) = reader else { return };
    let mut buf = vec![0u8; 8192];
    loop {
        match reader.read(&mut buf).await {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                let mut kept = kept.lock().unwrap_or_else(|e| e.into_inner());
                kept.extend_from_slice(&buf[..n]);
                if kept.len() > OUTPUT_CAP_BYTES * 2 {
                    let excess = kept.len() - OUTPUT_CAP_BYTES;
                    kept.drain(..excess);
                }
            },
        }
    }
}

/// The last [`OUTPUT_CAP_BYTES`] of a captured stream.
fn take_tail(kept: &SharedTail) -> String {
    let kept = kept.lock().unwrap_or_else(|e| e.into_inner());
    let start = kept.len().saturating_sub(OUTPUT_CAP_BYTES);
    String::from_utf8_lossy(&kept[start..]).into_owned()
}

/// Kills the child's process group when dropped, which covers every way out of
/// [`run`]: normal exit, timeout, and cancellation of the future (client
/// disconnect). No-op on non-Unix platforms, where `kill_on_drop` still kills
/// the direct child.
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

    fn kill(&self) {
        #[cfg(unix)]
        if let Some(id) = self.id {
            // SAFETY: kill(2) has no memory-safety preconditions. The child was
            // spawned with process_group(0), so -id addresses only its group.
            unsafe {
                libc::kill(-id, libc::SIGKILL);
            }
        }
    }
}

impl Drop for ProcessGroup {
    fn drop(&mut self) {
        self.kill();
    }
}

/// Last `max_lines` non-empty lines of `text`, joined with newlines.
pub fn tail_lines(text: &str, max_lines: usize) -> String {
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    let start = lines.len().saturating_sub(max_lines);
    lines[start..].join("\n")
}

/// Truncate `text` to at most `max_chars` characters, appending a marker.
pub fn truncate_chars(text: &str, max_chars: usize) -> String {
    match text.char_indices().nth(max_chars) {
        Some((idx, _)) => format!("{}... [truncated]", &text[..idx]),
        None => text.to_string(),
    }
}

/// The last `max_chars` characters of `text`. For captured output, where the
/// end (the exception, the fatal error) matters most.
pub fn last_chars(text: &str, max_chars: usize) -> String {
    match text.char_indices().rev().nth(max_chars.saturating_sub(1)) {
        Some((idx, _)) if idx > 0 => format!("[truncated] ...{}", &text[idx..]),
        _ => text.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn missing_binary_reports_not_found_with_hint() {
        let cmd = Command::new("definitely-not-a-real-binary-mcp-xyz");
        let err = run(cmd, "pdflatex", Duration::from_secs(5))
            .await
            .unwrap_err();
        assert!(matches!(err, CmdError::NotFound { .. }));
        assert!(err.to_string().contains("texlive"), "{err}");
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn slow_process_is_killed_on_timeout() {
        let mut cmd = Command::new("sh");
        cmd.args(["-c", "sleep 30"]);
        let start = std::time::Instant::now();
        let err = run(cmd, "sh", Duration::from_millis(300))
            .await
            .unwrap_err();
        assert!(matches!(err, CmdError::Timeout { .. }));
        assert!(start.elapsed() < Duration::from_secs(10));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn output_is_captured_and_capped() {
        let mut cmd = Command::new("sh");
        cmd.args([
            "-c",
            "head -c 300000 /dev/zero | tr '\\0' 'a'; echo tail-marker",
        ]);
        let out = run(cmd, "sh", Duration::from_secs(10)).await.unwrap();
        assert!(out.status.success());
        assert!(out.stdout.len() <= OUTPUT_CAP_BYTES);
        assert!(out.stdout.trim_end().ends_with("tail-marker"));
    }

    /// Is the process whose pid was written to `file` gone? Zombies (killed
    /// but not yet reaped by init) count as gone.
    #[cfg(target_os = "linux")]
    async fn pid_dies(file: &std::path::Path) -> bool {
        let pid = std::fs::read_to_string(file).unwrap().trim().to_string();
        assert!(!pid.is_empty());
        for _ in 0..50 {
            match std::fs::read_to_string(format!("/proc/{pid}/stat")) {
                Err(_) => return true,
                Ok(stat) if stat.contains(") Z ") => return true,
                Ok(_) => tokio::time::sleep(Duration::from_millis(50)).await,
            }
        }
        false
    }

    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn cancelling_kills_grandchildren() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("pid");
        let mut cmd = Command::new("sh");
        cmd.arg("-c")
            .arg(format!("sleep 60 & echo $! > {}; wait", file.display()));
        let cancelled = tokio::time::timeout(
            Duration::from_millis(500),
            run(cmd, "sh", Duration::from_secs(60)),
        )
        .await;
        assert!(cancelled.is_err());
        assert!(pid_dies(&file).await, "grandchild survived cancellation");
    }

    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn lingering_grandchild_keeps_output_and_is_killed() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("pid");
        let mut cmd = Command::new("sh");
        cmd.arg("-c").arg(format!(
            "echo before; sleep 60 & echo $! > {}; exit 3",
            file.display()
        ));
        let out = run(cmd, "sh", Duration::from_secs(60)).await.unwrap();
        assert_eq!(out.status.code(), Some(3));
        assert_eq!(out.stdout.trim(), "before");
        assert!(pid_dies(&file).await, "grandchild survived");
    }

    #[test]
    fn last_chars_keeps_the_end() {
        assert_eq!(last_chars("abc", 3), "abc");
        assert_eq!(last_chars("abc", 5), "abc");
        assert_eq!(last_chars("a\u{00e9}c", 2), "[truncated] ...\u{00e9}c");
        assert_eq!(last_chars("", 2), "");
    }

    #[test]
    fn tail_lines_skips_blank_lines() {
        assert_eq!(tail_lines("a\n\nb\nc\n\n", 2), "b\nc");
        assert_eq!(tail_lines("", 3), "");
    }

    #[test]
    fn truncate_chars_is_utf8_safe() {
        assert_eq!(truncate_chars("abc", 5), "abc");
        assert_eq!(
            truncate_chars("\u{00e9}\u{00e9}\u{00e9}", 2),
            "\u{00e9}\u{00e9}... [truncated]"
        );
    }

    #[test]
    fn install_hint_ignores_directories() {
        assert_eq!(install_hint("/usr/bin/pdftoppm"), "install poppler-utils");
    }
}
