//! Training job lifecycle management.
//!
//! Each started job gets a dedicated monitor task that owns the child process
//! and awaits its exit, so job status is updated (and the process reaped) even
//! if nobody polls. Stop requests are delivered to the monitor task over a
//! channel; on Unix the job runs in its own process group and is stopped with
//! SIGTERM to the whole group (covering dataloader workers), escalating to
//! SIGKILL after a grace period.
//!
//! The job registry is persisted as JSON so history and log locations survive
//! a server restart. Training outlives the server, so a job that was running is
//! re-attached on reload if its process (same pid and start time) still exists:
//! it stays [`JobStatus::Running`], blocks other jobs and can be stopped. Its
//! exit code cannot be observed, so it ends as [`JobStatus::Unknown`].

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;
use sysinfo::{Pid, ProcessRefreshKind, ProcessStatus, ProcessesToUpdate, System};
use tokio::process::{Child, Command};
use tokio::sync::{Mutex, RwLock, mpsc, oneshot};
use tracing::{info, warn};

/// Maximum number of finished jobs kept in the registry.
const MAX_FINISHED_JOBS: usize = 200;

/// How often a re-attached process is checked while it is being stopped.
const DETACHED_POLL: Duration = Duration::from_millis(100);

/// How long to wait for a re-attached process to disappear after SIGKILL.
const DETACHED_KILL_WAIT: Duration = Duration::from_secs(10);

/// Training job status.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum JobStatus {
    Pending,
    Running,
    Completed,
    Failed,
    Stopped,
    /// The job ended while no server was supervising it; outcome unknown.
    Unknown,
}

impl JobStatus {
    /// Whether the job may still be consuming the GPU.
    pub fn is_active(self) -> bool {
        matches!(self, JobStatus::Pending | JobStatus::Running)
    }
}

impl std::fmt::Display for JobStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            JobStatus::Pending => "pending",
            JobStatus::Running => "running",
            JobStatus::Completed => "completed",
            JobStatus::Failed => "failed",
            JobStatus::Stopped => "stopped",
            JobStatus::Unknown => "unknown",
        };
        f.write_str(s)
    }
}

/// Persisted information about a training job.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrainingJob {
    pub job_id: String,
    pub status: JobStatus,
    pub config_name: String,
    pub log_file: Option<String>,
    pub pid: Option<u32>,
    pub exit_code: Option<i32>,
    pub started_at: Option<String>,
    #[serde(default)]
    pub finished_at: Option<String>,
    /// Folder AI Toolkit writes weights and samples to (`<training_folder>/<run>`).
    pub output_folder: Option<String>,
    /// `train.steps` from the config, used to pick the right progress bar.
    #[serde(default)]
    pub total_steps: Option<u32>,
    /// Start time of `pid` (seconds since the epoch), which tells the training
    /// process apart from a later one that got the same pid.
    #[serde(default)]
    pub process_start: Option<u64>,
    /// Re-attached after a server restart: no monitor task owns the process.
    #[serde(skip)]
    pub detached: bool,
}

impl TrainingJob {
    /// Whether the recorded process is still running.
    fn process_alive(&self) -> bool {
        let (Some(pid), Some(recorded)) = (self.pid, self.process_start) else {
            return false;
        };
        // The start time is derived from the boot time, which can shift by a
        // second between readings.
        process_state(pid).is_some_and(|(start, alive)| alive && start.abs_diff(recorded) <= 2)
    }
}

/// Start time of a process, and whether it is still running (not a zombie).
fn process_state(pid: u32) -> Option<(u64, bool)> {
    let pid = Pid::from_u32(pid);
    let mut sys = System::new().ok()?;
    sys.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[pid]),
        true,
        ProcessRefreshKind::nothing(),
    );
    let process = sys.process(pid)?;
    let alive = !matches!(
        process.status(),
        ProcessStatus::Zombie | ProcessStatus::Dead
    );
    Some((process.start_time(), alive))
}

/// Everything needed to launch a training process.
#[derive(Debug, Clone)]
pub struct LaunchSpec {
    pub program: String,
    pub args: Vec<String>,
    pub cwd: PathBuf,
    /// Directory for the job log; the file is named `training_<job_id>.log`.
    pub log_dir: PathBuf,
    pub config_name: String,
    pub output_folder: Option<PathBuf>,
    pub total_steps: Option<u32>,
    /// Extra environment variables for the child.
    pub env: Vec<(String, String)>,
    /// Refuse to start while another job is active.
    pub exclusive: bool,
}

/// Result of a stop request.
#[derive(Debug, Clone, Serialize)]
pub struct StopOutcome {
    pub job_id: String,
    pub status: JobStatus,
    pub exit_code: Option<i32>,
    /// True if the process had to be SIGKILLed after the grace period.
    pub forced: bool,
}

struct StopRequest {
    grace: Duration,
    reply: oneshot::Sender<(Option<i32>, bool)>,
}

/// Registry of training jobs and their live processes.
pub struct JobManager {
    jobs: RwLock<HashMap<String, TrainingJob>>,
    controls: Mutex<HashMap<String, mpsc::Sender<StopRequest>>>,
    state_file: Option<PathBuf>,
    /// Serializes state-file writes.
    persist_lock: Mutex<()>,
    /// Makes "no other job is active" and registering the new job one step.
    start_lock: Mutex<()>,
}

impl JobManager {
    /// Create a manager, loading persisted jobs from `state_file` if present.
    pub fn new(state_file: Option<PathBuf>) -> Self {
        let mut jobs = HashMap::new();
        if let Some(path) = &state_file {
            match std::fs::read_to_string(path) {
                Ok(text) => match serde_json::from_str::<Vec<TrainingJob>>(&text) {
                    Ok(list) => {
                        for mut job in list {
                            if job.status.is_active() {
                                if job.process_alive() {
                                    info!("Re-attached to running job {}", job.job_id);
                                    job.detached = true;
                                } else {
                                    job.status = JobStatus::Unknown;
                                }
                            }
                            jobs.insert(job.job_id.clone(), job);
                        }
                        info!(
                            "Loaded {} training job(s) from {}",
                            jobs.len(),
                            path.display()
                        );
                    },
                    Err(e) => warn!("Ignoring corrupt job state {}: {}", path.display(), e),
                },
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {},
                Err(e) => warn!("Could not read job state {}: {}", path.display(), e),
            }
        }
        Self {
            jobs: RwLock::new(jobs),
            controls: Mutex::new(HashMap::new()),
            state_file,
            persist_lock: Mutex::new(()),
            start_lock: Mutex::new(()),
        }
    }

    /// Notice re-attached jobs whose process has ended since the last look.
    async fn refresh(&self) {
        let ended: Vec<String> = self
            .jobs
            .read()
            .await
            .values()
            .filter(|j| j.detached && j.status.is_active() && !j.process_alive())
            .map(|j| j.job_id.clone())
            .collect();
        if ended.is_empty() {
            return;
        }
        for id in &ended {
            if let Some(job) = self.jobs.write().await.get_mut(id)
                && job.status.is_active()
            {
                job.status = JobStatus::Unknown;
            }
        }
        self.persist().await;
    }

    /// Snapshot of one job.
    pub async fn get(&self, job_id: &str) -> Option<TrainingJob> {
        self.refresh().await;
        self.jobs.read().await.get(job_id).cloned()
    }

    /// Snapshot of all jobs, newest first.
    pub async fn list(&self) -> Vec<TrainingJob> {
        self.refresh().await;
        let mut v: Vec<_> = self.jobs.read().await.values().cloned().collect();
        v.sort_by(|a, b| b.started_at.cmp(&a.started_at));
        v
    }

    /// Jobs that are pending or running.
    pub async fn active(&self) -> Vec<TrainingJob> {
        self.refresh().await;
        self.jobs
            .read()
            .await
            .values()
            .filter(|j| j.status.is_active())
            .cloned()
            .collect()
    }

    /// Spawn a training process and start monitoring it.
    pub async fn start(self: &Arc<Self>, spec: LaunchSpec) -> Result<TrainingJob, String> {
        // Runs as its own task: a caller that goes away (client disconnect)
        // must not leave a spawned process without a monitor.
        let manager = Arc::clone(self);
        tokio::spawn(async move { manager.launch(spec).await })
            .await
            .map_err(|e| format!("Internal task failed: {e}"))?
    }

    async fn launch(self: Arc<Self>, spec: LaunchSpec) -> Result<TrainingJob, String> {
        let _starting = self.start_lock.lock().await;
        if spec.exclusive {
            let active = self.active().await;
            if !active.is_empty() {
                let ids: Vec<_> = active
                    .iter()
                    .map(|j| format!("{} ({})", j.job_id, j.config_name))
                    .collect();
                return Err(format!(
                    "Another training job is running: {}. Stop it first or pass allow_concurrent: true",
                    ids.join(", ")
                ));
            }
        }

        let job_id = uuid::Uuid::new_v4().to_string();
        tokio::fs::create_dir_all(&spec.log_dir)
            .await
            .map_err(|e| format!("Failed to create log directory: {e}"))?;
        let log_file = spec.log_dir.join(format!("training_{job_id}.log"));
        let log = std::fs::File::create(&log_file)
            .map_err(|e| format!("Failed to create log file: {e}"))?;
        let log_err = log
            .try_clone()
            .map_err(|e| format!("Failed to open log file: {e}"))?;

        let mut cmd = Command::new(&spec.program);
        cmd.args(&spec.args)
            .current_dir(&spec.cwd)
            .stdin(Stdio::null())
            .stdout(Stdio::from(log))
            // tqdm progress and Python tracebacks go to stderr.
            .stderr(Stdio::from(log_err))
            .env("PYTHONUNBUFFERED", "1");
        for (k, v) in &spec.env {
            cmd.env(k, v);
        }
        #[cfg(unix)]
        cmd.process_group(0);

        let child = cmd.spawn().map_err(|e| {
            format!(
                "Failed to start '{}' in {}: {e}",
                spec.program,
                spec.cwd.display()
            )
        })?;

        let job = TrainingJob {
            job_id: job_id.clone(),
            status: JobStatus::Running,
            config_name: spec.config_name.clone(),
            log_file: Some(log_file.display().to_string()),
            pid: child.id(),
            exit_code: None,
            started_at: Some(chrono::Utc::now().to_rfc3339()),
            finished_at: None,
            output_folder: spec.output_folder.as_ref().map(|p| p.display().to_string()),
            total_steps: spec.total_steps,
            process_start: child.id().and_then(process_state).map(|(start, _)| start),
            detached: false,
        };

        let (tx, rx) = mpsc::channel(4);
        self.jobs.write().await.insert(job_id.clone(), job.clone());
        self.controls.lock().await.insert(job_id.clone(), tx);
        self.persist().await;

        tokio::spawn(Arc::clone(&self).monitor(job_id, child, rx));

        info!("Started training job {} ({})", job.job_id, job.config_name);
        Ok(job)
    }

    async fn monitor(
        self: Arc<Self>,
        job_id: String,
        mut child: Child,
        mut rx: mpsc::Receiver<StopRequest>,
    ) {
        // Biased: a job that already exited keeps its own outcome.
        let (status, code, reply, forced) = tokio::select! {
            biased;
            res = child.wait() => {
                match res {
                    Ok(s) if s.success() => (JobStatus::Completed, s.code(), None, false),
                    Ok(s) => (JobStatus::Failed, s.code(), None, false),
                    Err(e) => {
                        warn!("Failed waiting on job {}: {}", job_id, e);
                        (JobStatus::Failed, None, None, false)
                    },
                }
            }
            Some(req) = rx.recv() => {
                let (code, forced) = terminate(&mut child, req.grace).await;
                (JobStatus::Stopped, code, Some(req.reply), forced)
            }
        };

        self.controls.lock().await.remove(&job_id);
        {
            let mut jobs = self.jobs.write().await;
            if let Some(job) = jobs.get_mut(&job_id) {
                job.status = status;
                job.exit_code = code;
                job.finished_at = Some(chrono::Utc::now().to_rfc3339());
            }
            prune(&mut jobs);
        }
        self.persist().await;
        info!(
            "Training job {} finished: {} (exit {:?})",
            job_id, status, code
        );
        if let Some(reply) = reply {
            let _ = reply.send((code, forced));
        }
    }

    /// Stop a running job, waiting up to `grace` before force-killing it.
    pub async fn stop(
        self: &Arc<Self>,
        job_id: &str,
        grace: Duration,
    ) -> Result<StopOutcome, String> {
        let tx = self.controls.lock().await.get(job_id).cloned();
        let Some(tx) = tx else {
            return match self.get(job_id).await {
                Some(job) if job.detached && job.status.is_active() => {
                    let manager = Arc::clone(self);
                    tokio::spawn(async move { manager.stop_detached(job, grace).await })
                        .await
                        .map_err(|e| format!("Internal task failed: {e}"))?
                },
                Some(job) => Err(format!(
                    "Job {job_id} is not running (status: {})",
                    job.status
                )),
                None => Err(format!("Job {job_id} not found")),
            };
        };
        let (reply_tx, reply_rx) = oneshot::channel();
        tx.send(StopRequest {
            grace,
            reply: reply_tx,
        })
        .await
        .map_err(|_| format!("Job {job_id} finished before it could be stopped"))?;

        // A dropped reply means the process exited on its own while the request
        // was queued; the job record already holds the real outcome.
        let (reply_code, forced) = tokio::time::timeout(grace + Duration::from_secs(15), reply_rx)
            .await
            .map_err(|_| format!("Timed out waiting for job {job_id} to stop"))?
            .unwrap_or((None, false));

        let job = self.get(job_id).await;
        let status = job.as_ref().map(|j| j.status).unwrap_or(JobStatus::Stopped);
        let exit_code = reply_code.or_else(|| job.and_then(|j| j.exit_code));
        Ok(StopOutcome {
            job_id: job_id.to_string(),
            status,
            exit_code,
            forced,
        })
    }

    /// Stop a re-attached job, which is not a child of this server.
    async fn stop_detached(
        &self,
        job: TrainingJob,
        grace: Duration,
    ) -> Result<StopOutcome, String> {
        let ended_within = async |limit: Duration| {
            let deadline = tokio::time::Instant::now() + limit;
            while job.process_alive() {
                if tokio::time::Instant::now() >= deadline {
                    return false;
                }
                tokio::time::sleep(DETACHED_POLL).await;
            }
            true
        };
        let pid = job.pid.unwrap_or_default();
        #[cfg(unix)]
        let forced = {
            if !grace.is_zero() {
                signal_group(pid, libc::SIGTERM);
            }
            let forced = grace.is_zero() || !ended_within(grace).await;
            signal_group(pid, libc::SIGKILL);
            forced
        };
        #[cfg(not(unix))]
        let forced = {
            let _ = grace;
            let target = Pid::from_u32(pid);
            if let Ok(mut sys) = System::new() {
                sys.refresh_processes(ProcessesToUpdate::Some(&[target]), true);
                if let Some(process) = sys.process(target) {
                    process.kill();
                }
            }
            true
        };
        if !ended_within(DETACHED_KILL_WAIT).await {
            return Err(format!(
                "Job {} (pid {pid}) is still running after a kill signal",
                job.job_id
            ));
        }

        if let Some(job) = self.jobs.write().await.get_mut(&job.job_id) {
            job.status = JobStatus::Stopped;
            job.finished_at = Some(chrono::Utc::now().to_rfc3339());
        }
        self.persist().await;
        Ok(StopOutcome {
            job_id: job.job_id,
            status: JobStatus::Stopped,
            exit_code: None,
            forced,
        })
    }

    /// Write the registry to the state file (best effort, atomic rename).
    async fn persist(&self) {
        let Some(path) = &self.state_file else { return };
        let _guard = self.persist_lock.lock().await;
        let snapshot: Vec<TrainingJob> = self.jobs.read().await.values().cloned().collect();
        let Ok(text) = serde_json::to_string_pretty(&snapshot) else {
            return;
        };
        let tmp = path.with_extension("json.tmp");
        let result = async {
            tokio::fs::write(&tmp, text).await?;
            tokio::fs::rename(&tmp, path).await
        }
        .await;
        if let Err(e) = result {
            warn!("Could not persist job state to {}: {}", path.display(), e);
        }
    }
}

/// Drop the oldest finished jobs beyond [`MAX_FINISHED_JOBS`].
fn prune(jobs: &mut HashMap<String, TrainingJob>) {
    let mut finished: Vec<(String, Option<String>)> = jobs
        .values()
        .filter(|j| !j.status.is_active())
        .map(|j| (j.job_id.clone(), j.started_at.clone()))
        .collect();
    if finished.len() <= MAX_FINISHED_JOBS {
        return;
    }
    finished.sort_by(|a, b| a.1.cmp(&b.1));
    let excess = finished.len() - MAX_FINISHED_JOBS;
    for (id, _) in finished.into_iter().take(excess) {
        jobs.remove(&id);
    }
}

/// Send `signal` to the process group led by `pid`. Jobs are spawned with
/// `process_group(0)`, so their pgid equals their pid.
#[cfg(unix)]
fn signal_group(pid: u32, signal: libc::c_int) {
    // 0 and 1 would address our own group and every process.
    if let Ok(pgid) = i32::try_from(pid)
        && pgid > 1
    {
        // SAFETY: kill(2) has no memory-safety preconditions.
        unsafe {
            libc::kill(-pgid, signal);
        }
    }
}

/// Terminate a child: SIGTERM its process group, then SIGKILL after `grace`.
/// Group members that outlive the child (dataloader workers) are killed too.
/// Returns the exit code (if any) and whether a forced kill was needed.
async fn terminate(child: &mut Child, grace: Duration) -> (Option<i32>, bool) {
    #[cfg(unix)]
    if let Some(pid) = child.id() {
        let mut exited = None;
        if !grace.is_zero() {
            signal_group(pid, libc::SIGTERM);
            if let Ok(Ok(status)) = tokio::time::timeout(grace, child.wait()).await {
                exited = Some(status.code());
            }
        }
        signal_group(pid, libc::SIGKILL);
        if let Some(code) = exited {
            return (code, false);
        }
    }
    #[cfg(not(unix))]
    let _ = grace;

    let _ = child.start_kill();
    let code = child.wait().await.ok().and_then(|s| s.code());
    (code, true)
}

/// Default location of the persisted job registry.
pub fn default_state_file(outputs: &Path) -> PathBuf {
    outputs.join(".mcp_training_jobs.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shell(script: &str) -> (String, Vec<String>) {
        if cfg!(windows) {
            ("cmd".into(), vec!["/C".into(), script.into()])
        } else {
            ("sh".into(), vec!["-c".into(), script.into()])
        }
    }

    fn spec(dir: &Path, script: &str) -> LaunchSpec {
        let (program, args) = shell(script);
        LaunchSpec {
            program,
            args,
            cwd: dir.to_path_buf(),
            log_dir: dir.join("logs"),
            config_name: "cfg".into(),
            output_folder: None,
            total_steps: Some(10),
            env: vec![],
            exclusive: false,
        }
    }

    /// What a server started later sees: the persisted registry only.
    fn restarted(state: &Path) -> Arc<JobManager> {
        Arc::new(JobManager::new(Some(state.to_path_buf())))
    }

    const LONG_JOB: &str = if cfg!(windows) {
        "ping -n 30 127.0.0.1 >NUL"
    } else {
        "sleep 30"
    };

    async fn wait_until_finished(m: &JobManager, id: &str) -> TrainingJob {
        for _ in 0..200 {
            let j = m.get(id).await.unwrap();
            if !j.status.is_active() {
                return j;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("job did not finish");
    }

    #[tokio::test]
    async fn job_completes_and_logs_are_captured() {
        let tmp = tempfile::tempdir().unwrap();
        let state = tmp.path().join("state.json");
        let m = Arc::new(JobManager::new(Some(state.clone())));
        let job = m
            .start(spec(tmp.path(), "echo hello && echo oops 1>&2"))
            .await
            .unwrap();
        assert_eq!(job.status, JobStatus::Running);

        let done = wait_until_finished(&m, &job.job_id).await;
        assert_eq!(done.status, JobStatus::Completed);
        assert_eq!(done.exit_code, Some(0));
        assert!(done.finished_at.is_some());

        let log = std::fs::read_to_string(done.log_file.as_ref().unwrap()).unwrap();
        assert!(log.contains("hello") && log.contains("oops"), "{log}");

        // Persisted (just after the status changes in memory) and reloadable
        let mut reloaded = None;
        for _ in 0..200 {
            let manager = JobManager::new(Some(state.clone()));
            reloaded = manager.get(&job.job_id).await.map(|j| j.status);
            if reloaded == Some(JobStatus::Completed) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        assert_eq!(reloaded, Some(JobStatus::Completed));
        // Stopping a finished job is a clean error
        let err = m
            .stop(&job.job_id, Duration::from_secs(1))
            .await
            .unwrap_err();
        assert!(err.contains("not running"), "{err}");
        assert!(
            m.stop("nope", Duration::ZERO)
                .await
                .unwrap_err()
                .contains("not found")
        );
    }

    #[tokio::test]
    async fn failed_job_reports_exit_code() {
        let tmp = tempfile::tempdir().unwrap();
        let m = Arc::new(JobManager::new(None));
        let job = m.start(spec(tmp.path(), "exit 3")).await.unwrap();
        let done = wait_until_finished(&m, &job.job_id).await;
        assert_eq!(done.status, JobStatus::Failed);
        assert_eq!(done.exit_code, Some(3));
    }

    #[tokio::test]
    async fn stop_running_job() {
        let tmp = tempfile::tempdir().unwrap();
        let m = Arc::new(JobManager::new(None));
        let job = m.start(spec(tmp.path(), LONG_JOB)).await.unwrap();
        assert_eq!(m.active().await.len(), 1);
        let out = m.stop(&job.job_id, Duration::from_secs(5)).await.unwrap();
        assert_eq!(out.status, JobStatus::Stopped);
        assert!(m.active().await.is_empty());
        assert_eq!(m.get(&job.job_id).await.unwrap().status, JobStatus::Stopped);
    }

    #[tokio::test]
    async fn exclusive_starts_do_not_race() {
        let tmp = tempfile::tempdir().unwrap();
        let m = Arc::new(JobManager::new(None));
        let mut s = spec(tmp.path(), LONG_JOB);
        s.exclusive = true;
        let (a, b, c) = tokio::join!(m.start(s.clone()), m.start(s.clone()), m.start(s));
        let results = [a, b, c];
        assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
        for r in results {
            match r {
                Ok(job) => drop(m.stop(&job.job_id, Duration::ZERO).await.unwrap()),
                Err(e) => assert!(e.contains("Another training job is running"), "{e}"),
            }
        }
    }

    #[tokio::test]
    async fn cancelled_start_is_still_monitored() {
        let tmp = tempfile::tempdir().unwrap();
        let m = Arc::new(JobManager::new(None));
        // One poll gets the launch going; then the caller disappears.
        let start = m.start(spec(tmp.path(), "exit 0"));
        assert!(tokio::time::timeout(Duration::ZERO, start).await.is_err());
        for _ in 0..200 {
            if let [job] = m.list().await.as_slice()
                && job.status == JobStatus::Completed
            {
                return;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("job was left without a monitor: {:?}", m.list().await);
    }

    #[tokio::test]
    async fn restarted_server_keeps_guarding_and_can_stop_a_job() {
        let tmp = tempfile::tempdir().unwrap();
        let state = tmp.path().join("state.json");
        let first = restarted(&state);
        let job = first.start(spec(tmp.path(), LONG_JOB)).await.unwrap();

        let second = restarted(&state);
        assert_eq!(
            second.get(&job.job_id).await.unwrap().status,
            JobStatus::Running
        );
        let mut s = spec(tmp.path(), LONG_JOB);
        s.exclusive = true;
        assert!(
            second
                .start(s)
                .await
                .unwrap_err()
                .contains("Another training")
        );

        let out = second
            .stop(&job.job_id, Duration::from_secs(5))
            .await
            .unwrap();
        assert_eq!(out.status, JobStatus::Stopped);
        assert!(second.active().await.is_empty());
        // The process really ended: its first owner sees the exit.
        wait_until_finished(&first, &job.job_id).await;
    }

    #[tokio::test]
    async fn job_that_ends_after_a_restart_becomes_unknown() {
        let tmp = tempfile::tempdir().unwrap();
        let state = tmp.path().join("state.json");
        let first = restarted(&state);
        let job = first.start(spec(tmp.path(), LONG_JOB)).await.unwrap();
        let second = restarted(&state);
        assert_eq!(second.active().await.len(), 1);
        first.stop(&job.job_id, Duration::ZERO).await.unwrap();
        let ended = wait_until_finished(&second, &job.job_id).await;
        assert_eq!(ended.status, JobStatus::Unknown);
    }

    /// `force` must reach the workers, not only the leader, and so must a
    /// graceful stop when a worker ignores SIGTERM.
    #[cfg(unix)]
    #[tokio::test]
    async fn stop_kills_the_whole_process_group() {
        for grace in [Duration::ZERO, Duration::from_secs(5)] {
            let tmp = tempfile::tempdir().unwrap();
            let m = Arc::new(JobManager::new(None));
            let script =
                "(trap '' TERM; echo ready; while :; do sleep 0.1; done) & echo $! > worker; wait";
            let job = m.start(spec(tmp.path(), script)).await.unwrap();
            let log = PathBuf::from(job.log_file.unwrap());
            while !std::fs::read_to_string(&log).unwrap().contains("ready") {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            let worker: u32 = std::fs::read_to_string(tmp.path().join("worker"))
                .unwrap()
                .trim()
                .parse()
                .unwrap();
            assert!(process_state(worker).is_some_and(|(_, alive)| alive));
            m.stop(&job.job_id, grace).await.unwrap();
            let mut alive = true;
            for _ in 0..100 {
                alive = process_state(worker).is_some_and(|(_, alive)| alive);
                if !alive {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
            assert!(!alive, "worker survived a stop with grace {grace:?}");
        }
    }

    #[tokio::test]
    async fn spawn_failure_is_reported() {
        let tmp = tempfile::tempdir().unwrap();
        let m = Arc::new(JobManager::new(None));
        let mut s = spec(tmp.path(), "");
        s.program = "definitely-not-a-real-binary-xyz".into();
        let err = m.start(s).await.unwrap_err();
        assert!(err.contains("Failed to start"), "{err}");
        assert!(m.list().await.is_empty());
    }

    #[tokio::test]
    async fn reload_marks_dead_jobs_unknown_and_ignores_corrupt_state() {
        let tmp = tempfile::tempdir().unwrap();
        let state = tmp.path().join("state.json");
        let job = TrainingJob {
            job_id: "j1".into(),
            status: JobStatus::Running,
            config_name: "c".into(),
            log_file: None,
            pid: Some(std::process::id()),
            exit_code: None,
            started_at: None,
            finished_at: None,
            output_folder: None,
            total_steps: None,
            // Our own pid, but not our start time: the pid was reused.
            process_start: Some(1),
            detached: false,
        };
        std::fs::write(&state, serde_json::to_string(&vec![job]).unwrap()).unwrap();
        let m = JobManager::new(Some(state.clone()));
        assert_eq!(m.get("j1").await.unwrap().status, JobStatus::Unknown);

        std::fs::write(&state, "not json").unwrap();
        assert!(JobManager::new(Some(state)).list().await.is_empty());
    }

    #[test]
    fn prune_keeps_active_and_newest() {
        let mut jobs = HashMap::new();
        for i in 0..(MAX_FINISHED_JOBS + 5) {
            let id = format!("{i:04}");
            jobs.insert(
                id.clone(),
                TrainingJob {
                    job_id: id.clone(),
                    status: JobStatus::Completed,
                    config_name: "c".into(),
                    log_file: None,
                    pid: None,
                    exit_code: Some(0),
                    started_at: Some(id),
                    finished_at: None,
                    output_folder: None,
                    total_steps: None,
                    process_start: None,
                    detached: false,
                },
            );
        }
        prune(&mut jobs);
        assert_eq!(jobs.len(), MAX_FINISHED_JOBS);
        assert!(!jobs.contains_key("0000"));
        assert!(jobs.contains_key(&format!("{:04}", MAX_FINISHED_JOBS + 4)));
    }
}
