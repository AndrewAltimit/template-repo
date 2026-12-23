//! Gaea.Swarm.exe automation (Gaea2 2.2.6.0 command line).
//!
//! Builds run as child processes with a hard timeout; on timeout, or when the
//! tool call is cancelled, the whole process tree is killed rather than left
//! running in the background. A semaphore limits concurrent builds because
//! Gaea is GPU/RAM heavy and parallel builds on one machine mostly thrash.

use std::collections::{BTreeMap, HashMap};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::process::Command;
use tokio::sync::Semaphore;

use crate::types::ExecutionResult;

/// Maximum bytes of stdout/stderr kept per stream (tail).
const MAX_CAPTURE: usize = 16 * 1024;
/// Output file extensions Gaea2 writes on build.
const OUTPUT_EXTENSIONS: &[&str] = &[
    "exr",
    "png",
    "tiff",
    "tif",
    "raw",
    "r16",
    "r32",
    "hdr",
    "jpg",
    "jpeg",
    "obj",
    "fbx",
    "glb",
    "mesh",
    "heightfield",
];
/// Limits for scanning the build directory.
const MAX_SCAN_DEPTH: usize = 4;
/// Output files listed in a result; `file_count` still counts all of them.
const MAX_OUTPUT_FILES: usize = 500;
/// How long to wait for the output streams to close once the process is gone.
const STREAM_GRACE: Duration = Duration::from_secs(5);

/// Options for one Gaea.Swarm build.
#[derive(Debug, Clone, Default)]
pub struct RunOptions {
    /// Build resolution (one of 512..8192).
    pub resolution: u32,
    /// Build output directory.
    pub build_path: PathBuf,
    pub profile: Option<String>,
    pub region: Option<String>,
    /// Mutation seed (`--seed <Int32>`).
    pub seed: Option<i32>,
    pub target_node: Option<String>,
    /// Automation variable overrides (`-v name:value`).
    pub variables: BTreeMap<String, String>,
    pub ignore_cache: bool,
    pub verbose: bool,
    pub timeout: Duration,
    /// Accept an exit code of 0 without new output files. Set for validation
    /// builds, whose graph may legitimately have no Export node.
    pub allow_no_output: bool,
}

/// Build the Gaea.Swarm argument list (pure; unit tested).
///
/// The variables come last: Gaea's documentation requires `-v` to follow every
/// other switch.
pub fn build_args(project: &Path, opts: &RunOptions) -> Vec<OsString> {
    let mut args: Vec<OsString> = vec![
        "--Filename".into(),
        project.as_os_str().to_owned(),
        "--resolution".into(),
        opts.resolution.to_string().into(),
        "--buildpath".into(),
        opts.build_path.as_os_str().to_owned(),
        // Required for unattended automation.
        "--silent".into(),
    ];
    if let Some(p) = &opts.profile {
        args.extend(["--profile".into(), p.into()]);
    }
    if let Some(r) = &opts.region {
        args.extend(["--region".into(), r.into()]);
    }
    if let Some(s) = opts.seed {
        args.extend(["--seed".into(), s.to_string().into()]);
    }
    if let Some(n) = &opts.target_node {
        args.extend(["--node".into(), n.into()]);
    }
    if opts.ignore_cache {
        args.push("--ignorecache".into());
    }
    if opts.verbose {
        args.push("--verbose".into());
    }
    for (key, value) in &opts.variables {
        args.extend(["-v".into(), format!("{key}:{value}").into()]);
    }
    args
}

/// Validate a free-form CLI argument value so it cannot be mistaken for a flag.
pub fn check_arg_value(label: &str, value: &str) -> Result<(), String> {
    if value.trim().is_empty() {
        return Err(format!("{label} must not be empty"));
    }
    if value.starts_with('-') {
        return Err(format!("{label} must not start with '-'"));
    }
    if value.chars().any(|c| c.is_control()) {
        return Err(format!("{label} must not contain control characters"));
    }
    Ok(())
}

/// CLI automation for running Gaea2 projects.
pub struct Gaea2CLI {
    gaea_path: PathBuf,
    permits: Arc<Semaphore>,
    inherit_console: bool,
}

impl Gaea2CLI {
    /// Create a new CLI automation instance allowing `max_concurrent` builds.
    pub fn new(gaea_path: PathBuf, max_concurrent: usize) -> Self {
        Self {
            gaea_path,
            permits: Arc::new(Semaphore::new(max_concurrent.max(1))),
            inherit_console: false,
        }
    }

    /// Let builds use this process's own console instead of capturing their
    /// output. Must stay off in stdio mode, where stdout carries MCP messages.
    pub fn with_inherited_console(mut self, inherit: bool) -> Self {
        self.inherit_console = inherit;
        self
    }

    /// Run a Gaea2 project and collect the generated files.
    pub async fn run_project(&self, project_path: &Path, opts: &RunOptions) -> ExecutionResult {
        if !project_path.is_file() {
            return ExecutionResult::failure(format!(
                "Project file not found: {}",
                project_path.display()
            ));
        }
        if let Err(e) = tokio::fs::create_dir_all(&opts.build_path).await {
            return ExecutionResult::failure(format!(
                "Failed to create build directory {}: {e}",
                opts.build_path.display()
            ));
        }

        let Ok(_permit) = self.permits.acquire().await else {
            return ExecutionResult::failure("Build queue closed");
        };

        let args = build_args(project_path, opts);
        tracing::info!("Running Gaea2: {} {:?}", self.gaea_path.display(), args);

        // Files from earlier builds must not be reported as this build's output.
        let before = scan_output_files(&opts.build_path).await;

        let mut cmd = Command::new(&self.gaea_path);
        cmd.args(&args).kill_on_drop(true);
        if self.inherit_console {
            cmd.stdin(Stdio::inherit())
                .stdout(Stdio::inherit())
                .stderr(Stdio::inherit());
        } else {
            cmd.stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
        }
        #[cfg(unix)]
        cmd.process_group(0);

        let start = Instant::now();
        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                return ExecutionResult::failure(format!(
                    "Failed to start {}: {e}",
                    self.gaea_path.display()
                ))
            },
        };
        // Declared after `child`, so on cancellation it runs first, while the
        // direct child still exists and its descendants can be found.
        let mut tree = ProcessTree(child.id());
        let stdout = tokio::spawn(read_tail(child.stdout.take()));
        let stderr = tokio::spawn(read_tail(child.stderr.take()));

        let status = tokio::time::timeout(opts.timeout, child.wait()).await;
        match status {
            Ok(_) => tree.disarm(),
            Err(_) => {
                tree.kill();
                let _ = child.kill().await;
            },
        }
        let mut result = ExecutionResult {
            output_dir: Some(opts.build_path.display().to_string()),
            execution_time: Some(start.elapsed().as_secs_f64()),
            stdout: collect_stream(stdout).await,
            stderr: collect_stream(stderr).await,
            ..Default::default()
        };

        let after = scan_output_files(&opts.build_path).await;
        let mut files: Vec<String> = after
            .iter()
            .filter(|(path, stamp)| before.get(*path) != Some(*stamp))
            .map(|(path, _)| path.display().to_string())
            .collect();
        files.sort();
        result.file_count = files.len();
        files.truncate(MAX_OUTPUT_FILES);
        result.output_files = files;

        match status {
            Ok(Ok(status)) => {
                result.exit_code = status.code();
                if !status.success() {
                    result.error = Some(format!(
                        "Gaea2 exited with code {}{}",
                        status
                            .code()
                            .map_or("unknown".to_string(), |c| c.to_string()),
                        result
                            .stderr
                            .as_deref()
                            .map(|s| format!(": {}", s.trim()))
                            .unwrap_or_default()
                    ));
                } else if result.file_count == 0 && !opts.allow_no_output {
                    result.error = Some(format!(
                        "Gaea2 exited with code 0 but wrote no output files under {}; check that the project has an enabled Export node",
                        opts.build_path.display()
                    ));
                } else {
                    result.success = true;
                }
            },
            Ok(Err(e)) => result.error = Some(format!("Failed while waiting for Gaea2: {e}")),
            Err(_) => {
                result.timed_out = true;
                result.error = Some(format!(
                    "Build timed out after {} seconds and was terminated",
                    opts.timeout.as_secs()
                ));
            },
        }
        result
    }
}

/// Kills a build's process tree when dropped, unless disarmed first.
struct ProcessTree(Option<u32>);

impl ProcessTree {
    /// The process has been reaped; its id may be reused from now on.
    fn disarm(&mut self) {
        self.0 = None;
    }

    fn kill(&mut self) {
        let Some(pid) = self.0.take() else { return };
        #[cfg(unix)]
        // SAFETY: killpg only sends a signal. The child was spawned with
        // process_group(0), so the group holds only it and its descendants.
        unsafe {
            libc::killpg(pid as libc::pid_t, libc::SIGKILL);
        }
        #[cfg(windows)]
        {
            let taskkill = std::env::var_os("SystemRoot")
                .map(|root| PathBuf::from(root).join("System32").join("taskkill.exe"))
                .unwrap_or_else(|| "taskkill.exe".into());
            let killed = std::process::Command::new(taskkill)
                .args(["/T", "/F", "/PID", &pid.to_string()])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
            if !killed.as_ref().is_ok_and(|s| s.success()) {
                tracing::warn!("taskkill for build process {pid} failed: {killed:?}");
            }
        }
    }
}

impl Drop for ProcessTree {
    fn drop(&mut self) {
        self.kill();
    }
}

/// Read a stream to its end, keeping only its last part in memory.
async fn read_tail<R: AsyncRead + Unpin>(stream: Option<R>) -> Option<String> {
    let mut stream = stream?;
    let mut kept: Vec<u8> = Vec::new();
    let mut dropped = 0;
    let mut buf = [0u8; 8192];
    while let Ok(n) = stream.read(&mut buf).await {
        if n == 0 {
            break;
        }
        kept.extend_from_slice(&buf[..n]);
        let excess = kept.len().saturating_sub(MAX_CAPTURE);
        kept.drain(..excess);
        dropped += excess;
    }
    if kept.is_empty() {
        return None;
    }
    let text = String::from_utf8_lossy(&kept);
    Some(if dropped > 0 {
        format!("[... {dropped} bytes truncated ...]\n{text}")
    } else {
        text.into_owned()
    })
}

/// Result of a [`read_tail`] task. A process that outlives the build can hold
/// the stream open, so the wait is bounded.
async fn collect_stream(mut task: tokio::task::JoinHandle<Option<String>>) -> Option<String> {
    match tokio::time::timeout(STREAM_GRACE, &mut task).await {
        Ok(text) => text.ok().flatten(),
        Err(_) => {
            task.abort();
            None
        },
    }
}

/// Modification time and size, used to tell new files from old ones.
type FileStamp = (Option<SystemTime>, u64);

/// Find output files under `dir` (recursively: Gaea organizes build outputs
/// into per-node sub-folders).
async fn scan_output_files(dir: &Path) -> HashMap<PathBuf, FileStamp> {
    let mut files = HashMap::new();
    let mut stack = vec![(dir.to_path_buf(), 0usize)];
    while let Some((current, depth)) = stack.pop() {
        let Ok(mut entries) = tokio::fs::read_dir(&current).await else {
            continue;
        };
        while let Ok(Some(entry)) = entries.next_entry().await {
            let Ok(ft) = entry.file_type().await else {
                continue;
            };
            let path = entry.path();
            if ft.is_dir() {
                if depth < MAX_SCAN_DEPTH {
                    stack.push((path, depth + 1));
                }
            } else if ft.is_file() {
                let is_output = path
                    .extension()
                    .map(|e| e.to_string_lossy().to_lowercase())
                    .is_some_and(|e| OUTPUT_EXTENSIONS.contains(&e.as_str()));
                if is_output {
                    let stamp = match entry.metadata().await {
                        Ok(m) => (m.modified().ok(), m.len()),
                        Err(_) => (None, 0),
                    };
                    files.insert(path, stamp);
                }
            }
        }
    }
    files
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts(dir: &Path) -> RunOptions {
        RunOptions {
            resolution: 1024,
            build_path: dir.join("build"),
            timeout: Duration::from_secs(20),
            ..Default::default()
        }
    }

    #[test]
    fn builds_expected_arguments() {
        let mut o = opts(Path::new("out"));
        o.profile = Some("Final".into());
        o.seed = Some(7);
        o.variables.insert("Height".into(), "0.5".into());
        o.variables.insert("Name".into(), "abc".into());
        o.ignore_cache = true;
        let args: Vec<String> = build_args(Path::new("p.terrain"), &o)
            .into_iter()
            .map(|a| a.to_string_lossy().to_string())
            .collect();
        assert_eq!(&args[..2], &["--Filename", "p.terrain"]);
        assert!(args.windows(2).any(|w| w == ["--resolution", "1024"]));
        assert!(args.contains(&"--silent".to_string()));
        assert!(args.windows(2).any(|w| w == ["--profile", "Final"]));
        assert!(args.windows(2).any(|w| w == ["--seed", "7"]));
        // Variables are raw values, not JSON-quoted.
        assert!(args.windows(2).any(|w| w == ["-v", "Name:abc"]));
        assert!(args.windows(2).any(|w| w == ["-v", "Height:0.5"]));
        assert!(args.contains(&"--ignorecache".to_string()));
        assert!(!args.contains(&"--verbose".to_string()));
        // Gaea requires -v to come after every other switch.
        let first_var = args.iter().position(|a| a == "-v").unwrap();
        assert_eq!(args.len() - first_var, 4, "{args:?}");
    }

    #[test]
    fn arg_values_cannot_inject_flags() {
        assert!(check_arg_value("profile", "Final").is_ok());
        assert!(check_arg_value("profile", "--silent").is_err());
        assert!(check_arg_value("profile", "").is_err());
        assert!(check_arg_value("profile", "a\nb").is_err());
    }

    #[tokio::test]
    async fn read_tail_truncates() {
        assert_eq!(read_tail(Some(&b""[..])).await, None);
        assert_eq!(read_tail(Some(&b"abc"[..])).await.as_deref(), Some("abc"));
        let big = vec![b'x'; MAX_CAPTURE + 10];
        let t = read_tail(Some(&big[..])).await.unwrap();
        assert!(t.starts_with("[... 10 bytes truncated"));
    }

    #[tokio::test]
    async fn scan_output_files_recurses() {
        let dir = tempfile::tempdir().unwrap();
        assert!(scan_output_files(dir.path()).await.is_empty());
        let sub = dir.path().join("Export").join("deep");
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::write(dir.path().join("a.png"), "x").unwrap();
        std::fs::write(sub.join("b.EXR"), "x").unwrap();
        std::fs::write(sub.join("report.json"), "x").unwrap();
        let files = scan_output_files(dir.path()).await;
        assert_eq!(files.len(), 2, "{files:?}");
    }

    /// Write a fake Gaea executable from a shell body (`unix`, `windows`).
    fn fake_gaea(dir: &Path, name: &str, unix: &str, windows: &str) -> PathBuf {
        #[cfg(windows)]
        {
            let _ = unix;
            let p = dir.join(format!("{name}.cmd"));
            std::fs::write(&p, format!("@echo off\r\n{windows}\r\n")).unwrap();
            p
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = windows;
            let p = dir.join(format!("{name}.sh"));
            std::fs::write(&p, format!("#!/bin/sh\n{unix}\n")).unwrap();
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
            p
        }
    }

    /// Temp dir with a project file in it.
    fn project_dir() -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().join("p.terrain");
        std::fs::write(&project, "{}").unwrap();
        (dir, project)
    }

    #[tokio::test]
    async fn runs_fake_gaea_success_and_failure() {
        let (dir, project) = project_dir();
        // $6 / %6 is the value of --buildpath.
        let ok = fake_gaea(
            dir.path(),
            "ok",
            "echo building; echo data > \"$6/new.png\"",
            "echo building\r\necho data > %6\\new.png",
        );
        let o = opts(dir.path());
        std::fs::create_dir_all(&o.build_path).unwrap();
        std::fs::write(o.build_path.join("old.png"), "x").unwrap();
        let r = Gaea2CLI::new(ok, 1).run_project(&project, &o).await;
        assert!(r.success, "{r:?}");
        assert_eq!(r.exit_code, Some(0));
        assert!(r.stdout.unwrap_or_default().contains("building"));
        // old.png existed before the build and is not one of its outputs.
        assert_eq!(r.file_count, 1, "{:?}", r.output_files);
        assert!(r.output_files[0].ends_with("new.png"));

        let bad = fake_gaea(dir.path(), "bad", "exit 3", "exit /b 3");
        let r = Gaea2CLI::new(bad, 1).run_project(&project, &o).await;
        assert!(!r.success);
        assert_eq!(r.exit_code, Some(3));
        assert!(r.error.unwrap().contains("code 3"));
    }

    #[tokio::test]
    async fn exit_zero_without_output_is_a_failure() {
        let (dir, project) = project_dir();
        let cli = Gaea2CLI::new(fake_gaea(dir.path(), "none", "exit 0", "exit /b 0"), 1);
        let mut o = opts(dir.path());
        let r = cli.run_project(&project, &o).await;
        assert!(!r.success);
        assert_eq!(r.exit_code, Some(0));
        assert!(r.error.unwrap().contains("no output files"));

        o.allow_no_output = true;
        assert!(cli.run_project(&project, &o).await.success);
    }

    #[tokio::test]
    async fn times_out_and_keeps_output() {
        let (dir, project) = project_dir();
        let slow = fake_gaea(
            dir.path(),
            "slow",
            "echo started; sleep 30",
            "echo started\r\nping -n 30 127.0.0.1 >nul",
        );
        let mut o = opts(dir.path());
        o.timeout = Duration::from_millis(1500);
        let r = Gaea2CLI::new(slow, 1).run_project(&project, &o).await;
        assert!(!r.success);
        assert!(r.timed_out);
        assert!(r.stdout.unwrap_or_default().contains("started"));
    }

    /// Both a timeout and a dropped (cancelled) call must stop grandchildren.
    #[cfg(unix)]
    #[tokio::test]
    async fn timeout_and_cancellation_kill_the_process_tree() {
        let (dir, project) = project_dir();
        let marker = dir.path().join("survived");
        let body = format!(
            "(sleep 2; touch '{}') >/dev/null 2>&1 &\nsleep 30",
            marker.display()
        );
        let cli = Gaea2CLI::new(fake_gaea(dir.path(), "tree", &body, ""), 1);
        let mut o = opts(dir.path());
        o.timeout = Duration::from_millis(500);
        assert!(cli.run_project(&project, &o).await.timed_out);

        o.timeout = Duration::from_secs(20);
        let call = tokio::time::timeout(Duration::from_millis(500), cli.run_project(&project, &o));
        assert!(call.await.is_err());

        tokio::time::sleep(Duration::from_millis(2500)).await;
        assert!(!marker.exists(), "a grandchild outlived the build");
    }

    #[tokio::test]
    async fn missing_project_or_executable() {
        let dir = tempfile::tempdir().unwrap();
        let cli = Gaea2CLI::new(dir.path().join("missing.exe"), 1);
        let r = cli
            .run_project(&dir.path().join("nope.terrain"), &opts(dir.path()))
            .await;
        assert!(r.error.unwrap().contains("not found"));

        let project = dir.path().join("p.terrain");
        std::fs::write(&project, "{}").unwrap();
        let r = cli.run_project(&project, &opts(dir.path())).await;
        assert!(r.error.unwrap().contains("Failed to start"));
    }
}
