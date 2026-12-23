//! CLI-based agent implementation.
//!
//! Each supported agent has its own CLI interface:
//! - Claude: `claude --print --dangerously-skip-permissions [--model M]`, prompt on stdin
//! - OpenCode (2.x): `opencode run --standalone -m openrouter/<model>`, prompt on stdin
//! - Crush: `crush run -q --model openrouter/<model> --small-model
//!   openrouter/<model> <prompt>`
//!
//! Prompts go through stdin wherever the CLI supports it so large issue
//! bodies and diffs never hit the kernel's per-argument size limit.
//!
//! Claude's tools depend on the call ([`ToolAccess`]). Reviews and analysis may
//! run commands to validate a finding; backlog refinement reads issues that
//! nobody approved and gets file reads only. Neither has edit tools or MCP
//! servers. OpenCode and Crush are not restricted.

use async_trait::async_trait;
use std::env;
use std::time::Duration;
use tokio::process::Command;
use tokio::sync::OnceCell;
use tracing::{debug, info};

use super::base::{Agent, AgentCapability, AgentContext, ToolAccess};
use crate::error::Error;
use crate::utils::process::{find_binary, is_transient_error, run_with_timeout};
use crate::utils::text::{strip_ansi_codes, truncate_str};

/// Default OpenRouter model for OpenCode and Crush (matches `.agents.yaml`).
pub const DEFAULT_OPENROUTER_MODEL: &str = "particle-ai/particle-1";

/// Crush receives its prompt as an argument; refuse prompts that would exceed
/// the Linux per-argument limit (128 KiB) rather than failing obscurely.
const MAX_ARG_PROMPT_BYTES: usize = 120 * 1024;

/// Claude flags for calls that report rather than change code (reviews,
/// analysis). It can run commands to check its claims, but gets no edit tools
/// and no MCP servers (`--strict-mcp-config` without a config loads none).
pub(crate) const CLAUDE_REVIEW_ARGS: &[&str] =
    &["--tools", "Bash,Read,Grep,Glob", "--strict-mcp-config"];

/// Claude flags for text that no approver has looked at: no commands either.
const CLAUDE_READ_ONLY_ARGS: &[&str] = &["--tools", "Read,Grep,Glob", "--strict-mcp-config"];

/// `model` with the `openrouter/` provider prefix, which may be left out.
fn openrouter_model_ref(model: &str) -> String {
    let model = model.trim();
    if model.starts_with("openrouter/") {
        model.to_string()
    } else {
        format!("openrouter/{model}")
    }
}

/// Crush flags that select `model` for both of its roles. Its config is not
/// enough: Crush silently replaces a configured model it does not know, and a
/// choice saved by its TUI overrides the config.
pub(crate) fn crush_model_args(model: &str) -> [String; 4] {
    let model = openrouter_model_ref(model);
    [
        "--model".into(),
        model.clone(),
        "--small-model".into(),
        model,
    ]
}

/// Supported CLI agents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CliKind {
    Claude,
    OpenCode,
    Crush,
}

impl CliKind {
    fn name(self) -> &'static str {
        match self {
            CliKind::Claude => "claude",
            CliKind::OpenCode => "opencode",
            CliKind::Crush => "crush",
        }
    }

    fn keyword(self) -> &'static str {
        match self {
            CliKind::Claude => "Claude",
            CliKind::OpenCode => "OpenCode",
            CliKind::Crush => "Crush",
        }
    }

    fn path_env(self) -> &'static str {
        match self {
            CliKind::Claude => "CLAUDE_PATH",
            CliKind::OpenCode => "OPENCODE_PATH",
            CliKind::Crush => "CRUSH_PATH",
        }
    }

    fn priority(self) -> u8 {
        match self {
            CliKind::Claude => 100,
            CliKind::OpenCode => 80,
            CliKind::Crush => 60,
        }
    }

    fn capabilities(self) -> Vec<AgentCapability> {
        use AgentCapability::*;
        match self {
            CliKind::Claude => vec![
                CodeGeneration,
                CodeReview,
                CodeExplanation,
                Refactoring,
                Documentation,
                Debugging,
                TestGeneration,
            ],
            CliKind::OpenCode => vec![CodeGeneration, Refactoring, CodeReview],
            CliKind::Crush => vec![CodeGeneration, CodeReview],
        }
    }

    fn needs_openrouter_key(self) -> bool {
        matches!(self, CliKind::OpenCode | CliKind::Crush)
    }
}

/// A CLI-based agent that executes an external tool.
pub struct CliAgent {
    kind: CliKind,
    timeout: Duration,
    /// Resolved executable path (`None` = unavailable); probed once.
    resolved: OnceCell<Option<String>>,
}

impl CliAgent {
    /// Create an agent of the given kind.
    pub fn new(kind: CliKind, timeout_secs: u64) -> Self {
        Self {
            kind,
            timeout: Duration::from_secs(timeout_secs),
            resolved: OnceCell::new(),
        }
    }

    /// Create a Claude agent.
    pub fn claude(timeout_secs: u64) -> Self {
        Self::new(CliKind::Claude, timeout_secs)
    }

    /// Create an OpenCode agent.
    pub fn opencode(timeout_secs: u64) -> Self {
        Self::new(CliKind::OpenCode, timeout_secs)
    }

    /// Create a Crush agent.
    pub fn crush(timeout_secs: u64) -> Self {
        Self::new(CliKind::Crush, timeout_secs)
    }

    /// Resolve (once) the executable path.
    async fn executable(&self) -> Option<&str> {
        self.resolved
            .get_or_init(|| async {
                let kind = self.kind;
                if kind.needs_openrouter_key() && openrouter_key().is_none() {
                    debug!("Agent {} requires OPENROUTER_API_KEY", kind.name());
                    return None;
                }
                tokio::task::spawn_blocking(move || find_binary(kind.path_env(), kind.name()))
                    .await
                    .ok()
                    .flatten()
            })
            .await
            .as_deref()
    }

    /// Model from `var` (`OPENCODE_MODEL` or `CRUSH_MODEL`), else the default.
    fn openrouter_model(var: &str) -> String {
        env::var(var)
            .ok()
            .filter(|m| !m.trim().is_empty())
            .unwrap_or_else(|| DEFAULT_OPENROUTER_MODEL.to_string())
    }

    /// Build the command and stdin payload for this agent.
    fn build_command(
        &self,
        exe: &str,
        prompt: &str,
        tools: ToolAccess,
    ) -> Result<(Command, Option<String>), Error> {
        let mut cmd = Command::new(exe);
        let stdin = match self.kind {
            CliKind::Claude => {
                cmd.args(["--print", "--dangerously-skip-permissions"]);
                match tools {
                    ToolAccess::Full => {},
                    ToolAccess::Validate => {
                        cmd.args(CLAUDE_REVIEW_ARGS);
                    },
                    ToolAccess::ReadOnly => {
                        cmd.args(CLAUDE_READ_ONLY_ARGS);
                    },
                }
                if let Ok(model) = env::var("CLAUDE_MODEL")
                    && !model.trim().is_empty()
                {
                    cmd.args(["--model", model.trim()]);
                }
                Some(prompt.to_string())
            },
            CliKind::OpenCode => {
                let model = openrouter_model_ref(&Self::openrouter_model("OPENCODE_MODEL"));
                // `--standalone` runs a private server for this invocation
                // instead of the shared background service, so each run sees
                // this process's environment (API key, model) and nothing
                // lingers after it exits.
                cmd.args(["run", "--standalone", "-m", &model]);
                crate::utils::process::set_opencode_title_model(&mut cmd, &model);
                Some(prompt.to_string())
            },
            CliKind::Crush => {
                if prompt.len() > MAX_ARG_PROMPT_BYTES {
                    return Err(Error::AgentExecutionFailed {
                        name: self.kind.name().to_string(),
                        exit_code: -1,
                        stdout: String::new(),
                        stderr: format!(
                            "prompt of {} bytes exceeds the {} byte argument limit",
                            prompt.len(),
                            MAX_ARG_PROMPT_BYTES
                        ),
                    });
                }
                cmd.args(["run", "-q"])
                    .args(crush_model_args(&Self::openrouter_model("CRUSH_MODEL")))
                    .arg(prompt);
                None
            },
        };

        if self.kind.needs_openrouter_key()
            && let Some(key) = openrouter_key()
        {
            cmd.env("OPENROUTER_API_KEY", &key);
            if self.kind == CliKind::Crush {
                // Crush talks to OpenRouter through its OpenAI-compatible provider
                cmd.env("OPENAI_API_KEY", &key);
            }
        }

        Ok((cmd, stdin))
    }

    /// Post-process stdout into the agent's response text.
    fn extract_response(&self, stdout: &str) -> String {
        let output = strip_ansi_codes(stdout);
        let output = output.trim();
        if self.kind == CliKind::OpenCode
            && output.starts_with('{')
            && output.ends_with('}')
            && let Ok(data) = serde_json::from_str::<serde_json::Value>(output)
        {
            for key in ["code", "response"] {
                if let Some(text) = data.get(key).and_then(|v| v.as_str()) {
                    return text.to_string();
                }
            }
        }
        output.to_string()
    }
}

fn openrouter_key() -> Option<String> {
    env::var("OPENROUTER_API_KEY")
        .ok()
        .filter(|k| !k.trim().is_empty())
}

#[async_trait]
impl Agent for CliAgent {
    fn name(&self) -> &str {
        self.kind.name()
    }

    fn trigger_keyword(&self) -> &str {
        self.kind.keyword()
    }

    async fn is_available(&self) -> bool {
        self.executable().await.is_some()
    }

    fn capabilities(&self) -> Vec<AgentCapability> {
        self.kind.capabilities()
    }

    fn priority(&self) -> u8 {
        self.kind.priority()
    }

    async fn generate_code(&self, prompt: &str, context: &AgentContext) -> Result<String, Error> {
        let name = self.kind.name();
        let exe = self
            .executable()
            .await
            .ok_or_else(|| Error::AgentNotAvailable {
                name: name.to_string(),
                reason: "CLI not found or required credentials missing".to_string(),
            })?
            .to_string();

        info!(
            "Agent {} generating (mode: {}, prompt: {} bytes)",
            name,
            context.mode.as_deref().unwrap_or("default"),
            prompt.len()
        );

        let (cmd, stdin) = self.build_command(&exe, prompt, context.tools)?;
        let output = run_with_timeout(name, cmd, stdin.as_deref(), self.timeout).await?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);

        if !output.status.success() {
            let combined = format!("{}\n{}", stderr.trim(), truncate_str(stdout.trim(), 2000));
            let stderr = if is_transient_error(&combined) {
                format!("service unavailable (transient): {}", combined.trim())
            } else {
                combined.trim().to_string()
            };
            return Err(Error::AgentExecutionFailed {
                name: name.to_string(),
                exit_code: output.status.code().unwrap_or(-1),
                stdout: stdout.into_owned(),
                stderr,
            });
        }

        let response = self.extract_response(&stdout);
        if response.is_empty() {
            return Err(Error::AgentExecutionFailed {
                name: name.to_string(),
                exit_code: 0,
                stdout: String::new(),
                stderr: format!(
                    "agent returned an empty response; stderr: {}",
                    stderr.trim()
                ),
            });
        }
        Ok(response)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cli_agent_creation() {
        let agent = CliAgent::claude(300);
        assert_eq!(agent.name(), "claude");
        assert_eq!(agent.trigger_keyword(), "Claude");
        assert_eq!(agent.priority(), 100);
        assert_eq!(CliAgent::opencode(1).trigger_keyword(), "OpenCode");
        assert_eq!(CliAgent::crush(1).name(), "crush");
    }

    #[test]
    fn test_cli_agent_capabilities() {
        let caps = CliAgent::claude(300).capabilities();
        assert!(caps.contains(&AgentCapability::CodeGeneration));
        assert!(caps.contains(&AgentCapability::CodeReview));
        assert!(
            CliAgent::crush(1)
                .capabilities()
                .contains(&AgentCapability::CodeReview)
        );
    }

    #[test]
    fn crush_rejects_oversized_prompt() {
        let agent = CliAgent::crush(1);
        let big = "x".repeat(MAX_ARG_PROMPT_BYTES + 1);
        assert!(
            agent
                .build_command("crush", &big, ToolAccess::Full)
                .is_err()
        );
        assert!(
            agent
                .build_command("crush", "small", ToolAccess::Full)
                .is_ok()
        );
    }

    #[test]
    fn crush_model_is_pinned_for_both_roles() {
        for model in ["x/y", "openrouter/x/y", " x/y\n"] {
            assert_eq!(
                crush_model_args(model),
                [
                    "--model",
                    "openrouter/x/y",
                    "--small-model",
                    "openrouter/x/y"
                ]
            );
        }
    }

    #[test]
    fn claude_prompt_goes_to_stdin() {
        let agent = CliAgent::claude(1);
        let (_cmd, stdin) = agent
            .build_command("claude", "hello", ToolAccess::Full)
            .unwrap();
        assert_eq!(stdin.as_deref(), Some("hello"));
    }

    #[test]
    fn claude_tools_follow_the_access_level() {
        let args = |tools| {
            let (cmd, _) = CliAgent::claude(1)
                .build_command("claude", "x", tools)
                .unwrap();
            cmd.as_std()
                .get_args()
                .map(|a| a.to_string_lossy().into_owned())
                .collect::<Vec<_>>()
        };
        for (access, tools) in [
            (ToolAccess::Validate, "Bash,Read,Grep,Glob"),
            (ToolAccess::ReadOnly, "Read,Grep,Glob"),
        ] {
            assert!(
                args(access)
                    .windows(3)
                    .any(|w| w == ["--tools", tools, "--strict-mcp-config"])
            );
        }
        assert!(!args(ToolAccess::Full).iter().any(|a| a == "--tools"));
    }

    #[test]
    fn opencode_runs_standalone_with_openrouter_model() {
        let agent = CliAgent::opencode(1);
        let (cmd, stdin) = agent
            .build_command("opencode", "hello", ToolAccess::Full)
            .unwrap();
        let args: Vec<String> = cmd
            .as_std()
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert_eq!(&args[..3], ["run", "--standalone", "-m"]);
        assert!(args[3].starts_with("openrouter/"));
        assert_eq!(stdin.as_deref(), Some("hello"));
    }

    #[test]
    fn opencode_json_response_extracted() {
        let agent = CliAgent::opencode(1);
        assert_eq!(agent.extract_response(r#"{"response":"hi"}"#), "hi");
        assert_eq!(agent.extract_response("\x1b[1mplain\x1b[0m\n"), "plain");
        let claude = CliAgent::claude(1);
        assert_eq!(
            claude.extract_response(r#"{"response":"hi"}"#),
            r#"{"response":"hi"}"#
        );
    }
}
