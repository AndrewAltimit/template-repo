//! Subprocess helpers shared by every agent backend.
//!
//! Centralizes the pieces that were previously copy-pasted into each agent:
//! binary discovery, stdin feeding, timeouts that actually kill the child
//! and everything it started, and transient-error classification.

use std::process::{Output, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;

use regex::Regex;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt};
use tokio::process::Command;
use tracing::{debug, warn};

use crate::error::Error;

/// Most bytes kept from each output stream. The rest is read and dropped, so
/// a runaway agent neither exhausts memory nor blocks on a full pipe.
const MAX_OUTPUT_BYTES: usize = 16 * 1024 * 1024;

/// How long to wait for the output pipes to close once the agent has exited.
const DRAIN_GRACE: Duration = Duration::from_secs(5);

/// Set by the signal handler; running agents are killed when it is.
static INTERRUPTED: AtomicBool = AtomicBool::new(false);

/// Ask every running (and future) agent call to stop.
pub fn request_interrupt() {
    INTERRUPTED.store(true, Ordering::SeqCst);
}

/// Resolves once [`request_interrupt`] has been called.
async fn interrupted() {
    while !INTERRUPTED.load(Ordering::SeqCst) {
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}

/// Kills an agent's process group when dropped, so that no exit path
/// (success, timeout, interrupt, cancelled future) leaves tool processes
/// running with the agent's permissions. No-op outside Unix.
struct GroupKiller(Option<u32>);

impl Drop for GroupKiller {
    fn drop(&mut self) {
        if let Some(pid) = self.0.and_then(|p| i32::try_from(p).ok())
            && pid > 0
        {
            kill_group(pid);
        }
    }
}

#[cfg(unix)]
fn kill_group(pid: i32) {
    // SAFETY: kill(2) has no memory-safety preconditions. The child was
    // spawned with process_group(0), so -pid is only its own group.
    unsafe {
        libc::kill(-pid, libc::SIGKILL);
    }
}

#[cfg(not(unix))]
fn kill_group(_pid: i32) {}

/// Collects a stream in the background, keeping the first `limit` bytes.
struct Collector {
    kept: Arc<Mutex<Vec<u8>>>,
    task: tokio::task::JoinHandle<()>,
}

impl Collector {
    fn spawn(mut reader: impl AsyncRead + Unpin + Send + 'static, limit: usize) -> Self {
        let kept = Arc::new(Mutex::new(Vec::new()));
        let sink = kept.clone();
        let task = tokio::spawn(async move {
            let mut buf = vec![0u8; 16 * 1024];
            while let Ok(n) = reader.read(&mut buf).await {
                if n == 0 {
                    break;
                }
                let mut sink = sink.lock().unwrap_or_else(|e| e.into_inner());
                let take = n.min(limit.saturating_sub(sink.len()));
                sink.extend_from_slice(&buf[..take]);
            }
        });
        Self { kept, task }
    }

    /// Everything read so far, waiting at most [`DRAIN_GRACE`] for EOF: a
    /// process that left the group could hold the pipe open indefinitely.
    async fn finish(mut self) -> Vec<u8> {
        if tokio::time::timeout(DRAIN_GRACE, &mut self.task)
            .await
            .is_err()
        {
            self.task.abort();
        }
        std::mem::take(&mut *self.kept.lock().unwrap_or_else(|e| e.into_inner()))
    }
}

/// Run `cmd` to completion, optionally feeding `stdin_input`, and enforce
/// `timeout`.
///
/// Guarantees:
/// - On timeout or Ctrl+C the child's whole process group is killed, so
///   neither a hung agent CLI nor the shells and servers it started outlive
///   the call. Leftover background processes are killed after a normal exit
///   too. (A process that moves itself to another group escapes this.)
/// - At most [`MAX_OUTPUT_BYTES`] of each output stream is kept.
/// - Stdin is written concurrently with output collection, so a child that
///   produces lots of output before reading its input cannot deadlock us,
///   and the timeout covers the stdin write as well.
///
/// Spawn failures are mapped to [`Error::AgentNotAvailable`] when the
/// executable does not exist; timeouts map to [`Error::AgentTimeout`] and
/// Ctrl+C to [`Error::Interrupted`].
/// A non-zero exit status is *not* treated as an error here; callers decide.
pub async fn run_with_timeout(
    name: &str,
    mut cmd: Command,
    stdin_input: Option<&str>,
    timeout: Duration,
) -> Result<Output, Error> {
    cmd.stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .stdin(if stdin_input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .kill_on_drop(true);
    #[cfg(unix)]
    cmd.process_group(0);

    let mut child = cmd.spawn().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            Error::AgentNotAvailable {
                name: name.to_string(),
                reason: "executable not found".to_string(),
            }
        } else {
            Error::Io(e)
        }
    })?;

    let group = GroupKiller(child.id());
    let stdout = child
        .stdout
        .take()
        .map(|s| Collector::spawn(s, MAX_OUTPUT_BYTES));
    let stderr = child
        .stderr
        .take()
        .map(|s| Collector::spawn(s, MAX_OUTPUT_BYTES));

    let stdin_task = match (stdin_input, child.stdin.take()) {
        (Some(input), Some(mut stdin)) => {
            let input = input.as_bytes().to_vec();
            Some(tokio::spawn(async move {
                // A child that exits without reading stdin yields EPIPE; that is
                // not our failure to report, the exit status will tell the story.
                if let Err(e) = stdin.write_all(&input).await {
                    debug!("stdin write ended early: {}", e);
                }
                let _ = stdin.shutdown().await;
            }))
        },
        _ => None,
    };

    let result = tokio::select! {
        status = child.wait() => status.map_err(Error::Io),
        () = tokio::time::sleep(timeout) => {
            warn!("{} timed out after {}s", name, timeout.as_secs());
            Err(Error::AgentTimeout {
                name: name.to_string(),
                timeout: timeout.as_secs(),
                stdout: String::new(),
                stderr: String::new(),
            })
        },
        () = interrupted() => {
            warn!("{} stopped by interrupt", name);
            Err(Error::Interrupted)
        },
    };
    drop(group);
    if let Some(task) = stdin_task {
        task.abort();
    }
    let status = result?;

    Ok(Output {
        status,
        stdout: match stdout {
            Some(c) => c.finish().await,
            None => Vec::new(),
        },
        stderr: match stderr {
            Some(c) => c.finish().await,
            None => Vec::new(),
        },
    })
}

/// Gateway status codes as whole numbers, so `main.rs:502` or `15020 tokens`
/// do not count.
static GATEWAY_STATUS_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:^|[^\w:.]|\W:|status:|code:)50[234]\b").expect("valid status regex")
});

/// Check whether a subprocess error message indicates a transient network or
/// service failure (as opposed to a configuration error).
///
/// Transient failures are reported as `Error::AgentExecutionFailed` with a
/// `service unavailable (transient)` prefix so workflow wrappers can match
/// them and skip gracefully.
pub fn is_transient_error(stderr: &str) -> bool {
    const PATTERNS: &[&str] = &[
        "fetch failed",
        "econnrefused",
        "etimedout",
        "econnreset",
        "enetunreach",
        "enotfound",
        "socket hang up",
        "network error",
        "dns resolution",
        "service unavailable",
        "server error",
        "overloaded",
    ];
    let lower = stderr.to_lowercase();
    PATTERNS.iter().any(|p| lower.contains(p)) || GATEWAY_STATUS_RE.is_match(&lower)
}

/// Verify a binary exists and exits successfully when run with `arg`.
pub fn verify_binary(path: &str, arg: &str) -> bool {
    std::process::Command::new(path)
        .arg(arg)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// Locate an agent CLI binary.
///
/// Search order:
/// 1. The `env_override` environment variable (explicit path)
/// 2. `name` on `PATH`
/// 3. `/usr/local/bin/<name>`, `/usr/bin/<name>`, `~/.local/bin/<name>`,
///    `~/go/bin/<name>`
/// 4. Every `~/.nvm/versions/node/*/bin/<name>` (newest version first)
///
/// Candidates are verified by running `<candidate> --version`, which also
/// avoids depending on `which` (absent in some containers).
pub fn find_binary(env_override: &str, name: &str) -> Option<String> {
    if let Ok(path) = std::env::var(env_override)
        && !path.is_empty()
    {
        if verify_binary(&path, "--version") {
            debug!("Using {} from {}: {}", name, env_override, path);
            return Some(path);
        }
        warn!(
            "{}={} does not point to a working binary, searching defaults",
            env_override, path
        );
    }

    candidate_paths(name, std::env::var("HOME").ok().as_deref())
        .into_iter()
        .find(|c| verify_binary(c, "--version"))
}

/// Build the ordered candidate list used by [`find_binary`].
fn candidate_paths(name: &str, home: Option<&str>) -> Vec<String> {
    let mut candidates = vec![
        name.to_string(),
        format!("/usr/local/bin/{name}"),
        format!("/usr/bin/{name}"),
    ];

    if let Some(home) = home.filter(|h| !h.is_empty()) {
        candidates.push(format!("{home}/.local/bin/{name}"));
        candidates.push(format!("{home}/go/bin/{name}"));

        let nvm_dir = format!("{home}/.nvm/versions/node");
        if let Ok(entries) = std::fs::read_dir(&nvm_dir) {
            let mut versions: Vec<String> = entries
                .filter_map(|e| e.ok())
                .filter(|e| e.path().is_dir())
                .map(|e| e.file_name().to_string_lossy().to_string())
                .collect();
            versions.sort_by(|a, b| compare_node_versions(b, a));
            for version in versions {
                candidates.push(format!("{nvm_dir}/{version}/bin/{name}"));
            }
        }
    }

    candidates
}

/// Compare `vMAJOR.MINOR.PATCH` directory names numerically (so v22 sorts
/// above v8). Unparseable names sort below every parseable version, which
/// keeps this a total order (required by `sort_by`).
fn compare_node_versions(a: &str, b: &str) -> std::cmp::Ordering {
    fn key(v: &str) -> (Option<Vec<u64>>, &str) {
        let parsed = v
            .trim_start_matches('v')
            .split('.')
            .map(|p| p.parse().ok())
            .collect();
        (parsed, v)
    }
    key(a).cmp(&key(b))
}

/// Point OpenCode's session-title generation (`small_model`) at the run's
/// own model.
///
/// Without it, OpenCode 2.x titles every session with a separate model from
/// its built-in catalog: an extra paid OpenRouter request on a model we did
/// not choose. Left alone when the caller already supplies
/// `OPENCODE_CONFIG_CONTENT`.
pub fn set_opencode_title_model(cmd: &mut Command, model: &str) {
    if std::env::var_os("OPENCODE_CONFIG_CONTENT").is_none() {
        let config = serde_json::json!({ "small_model": model });
        cmd.env("OPENCODE_CONFIG_CONTENT", config.to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opencode_title_model_uses_the_run_model() {
        let mut cmd = Command::new("opencode");
        set_opencode_title_model(&mut cmd, "openrouter/particle-ai/particle-1");
        let value = cmd
            .as_std()
            .get_envs()
            .find(|(k, _)| *k == "OPENCODE_CONFIG_CONTENT")
            .and_then(|(_, v)| v)
            .map(|v| v.to_string_lossy().into_owned());
        if std::env::var_os("OPENCODE_CONFIG_CONTENT").is_none() {
            assert_eq!(
                value.as_deref(),
                Some(r#"{"small_model":"openrouter/particle-ai/particle-1"}"#)
            );
        } else {
            assert_eq!(value, None);
        }
    }

    #[test]
    fn transient_error_detection() {
        assert!(is_transient_error("TypeError: fetch failed"));
        assert!(is_transient_error(
            "Error: connect ECONNREFUSED 127.0.0.1:443"
        ));
        assert!(is_transient_error("HTTP 503 Service Unavailable"));
        assert!(is_transient_error("502 Bad Gateway"));
        assert!(is_transient_error("Error: socket hang up"));
        assert!(is_transient_error("getaddrinfo ENOTFOUND api.example.com"));
        assert!(is_transient_error("Internal Server Error"));
        assert!(is_transient_error("FETCH FAILED"));
        assert!(is_transient_error("Network Error"));
        assert!(is_transient_error("API Error: 503 {\"type\":\"error\"}"));
        assert!(is_transient_error("API Error (504)"));
        assert!(is_transient_error("{\"status\":503}"));
        // Digits that are not a status code
        assert!(!is_transient_error("invalid config at settings.json:1503"));
        assert!(!is_transient_error("panicked at src/main.rs:502"));
        assert!(!is_transient_error("prompt has 150200 tokens"));
        assert!(!is_transient_error("Invalid API key"));
        assert!(!is_transient_error("Permission denied"));
        assert!(!is_transient_error("File not found"));
    }

    #[test]
    fn node_versions_sort_numerically() {
        let mut v = vec!["v8.1.0", "v22.16.0", "v20.18.0", "weird"];
        v.sort_by(|a, b| compare_node_versions(b, a));
        assert_eq!(v, vec!["v22.16.0", "v20.18.0", "v8.1.0", "weird"]);
    }

    #[test]
    fn candidate_paths_include_defaults() {
        let c = candidate_paths("claude", None);
        assert_eq!(c[0], "claude");
        assert!(c.contains(&"/usr/local/bin/claude".to_string()));
        let c = candidate_paths("crush", Some("/home/u"));
        assert!(c.contains(&"/home/u/go/bin/crush".to_string()));
    }

    #[tokio::test]
    async fn missing_binary_is_agent_not_available() {
        let cmd = Command::new("definitely-not-a-real-binary-xyz");
        let err = run_with_timeout("x", cmd, None, Duration::from_secs(5))
            .await
            .unwrap_err();
        assert!(matches!(err, Error::AgentNotAvailable { .. }));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn stdin_is_forwarded() {
        let cmd = Command::new("cat");
        let out = run_with_timeout("cat", cmd, Some("hello"), Duration::from_secs(5))
            .await
            .unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout), "hello");
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn timeout_is_enforced() {
        let mut cmd = Command::new("sleep");
        cmd.arg("10");
        let err = run_with_timeout("sleep", cmd, None, Duration::from_millis(200))
            .await
            .unwrap_err();
        assert!(matches!(err, Error::AgentTimeout { .. }));
    }

    /// Whether `pid` is still running (a zombie counts as dead).
    #[cfg(target_os = "linux")]
    fn alive(pid: &str) -> bool {
        std::fs::read_to_string(format!("/proc/{}/stat", pid.trim()))
            .is_ok_and(|s| !s.contains(") Z "))
    }

    #[cfg(target_os = "linux")]
    async fn assert_dies(pid: &str) {
        for _ in 0..50 {
            if !alive(pid) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        panic!("process {pid} is still running");
    }

    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn timeout_kills_grandchildren() {
        let dir = tempfile::tempdir().unwrap();
        let pid_file = dir.path().join("pid");
        let mut cmd = Command::new("sh");
        cmd.args(["-c", "sleep 60 & echo $! > \"$0\"; wait"])
            .arg(&pid_file);
        let err = run_with_timeout("sh", cmd, None, Duration::from_millis(500))
            .await
            .unwrap_err();
        assert!(matches!(err, Error::AgentTimeout { .. }));
        assert_dies(&std::fs::read_to_string(&pid_file).unwrap()).await;
    }

    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn background_process_does_not_block_or_survive() {
        // The background sleep inherits stdout; waiting for EOF would hang
        let mut cmd = Command::new("sh");
        cmd.args(["-c", "sleep 60 & echo $!"]);
        let out = run_with_timeout("sh", cmd, None, Duration::from_secs(20))
            .await
            .unwrap();
        assert!(out.status.success());
        assert_dies(&String::from_utf8_lossy(&out.stdout)).await;
    }

    #[tokio::test]
    async fn collector_caps_what_it_keeps() {
        let c = Collector::spawn(std::io::Cursor::new(vec![b'x'; 100_000]), 50_000);
        assert_eq!(c.finish().await.len(), 50_000);
    }
}
