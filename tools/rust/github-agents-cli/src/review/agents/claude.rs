//! Claude Code CLI agent for PR reviews.
//!
//! Uses Claude Code (claude CLI) for code reviews. The reviewer can read files
//! and run commands to validate a finding; it gets no edit tools and no MCP
//! servers.

use std::time::Duration;

use async_trait::async_trait;
use tokio::process::Command;

use super::{ReviewAgent, run_review_cli};
use crate::agents::CLAUDE_REVIEW_ARGS;
use crate::error::{Error, Result};
use crate::utils::process::find_binary;

/// Claude can be thorough; allow 15 minutes per call.
const CLAUDE_TIMEOUT: Duration = Duration::from_secs(900);

/// Claude Code CLI agent for PR reviews
pub struct ClaudeAgent {
    claude_path: Option<String>,
    model: String,
}

impl ClaudeAgent {
    /// Create a new Claude agent (default model: `claude-opus-5-6`)
    pub fn new() -> Self {
        let claude_path = find_binary("CLAUDE_PATH", "claude");
        if claude_path.is_none() {
            tracing::warn!("Claude Code CLI not found in PATH");
        }
        Self {
            claude_path,
            model: "claude-opus-5-6".to_string(),
        }
    }

    /// Create with custom model
    pub fn with_model(model: String) -> Self {
        let mut agent = Self::new();
        tracing::info!("Using Claude model: {}", model);
        agent.model = model;
        agent
    }

    async fn call_cli(&self, prompt: &str) -> Result<String> {
        let claude_path = self
            .claude_path
            .as_ref()
            .ok_or_else(|| Error::EnvNotSet("Claude Code CLI not found in PATH".to_string()))?;

        tracing::info!("Calling Claude Code CLI with model: {}", self.model);

        // --print: non-interactive; --dangerously-skip-permissions: auto-approve
        // tool use (there is no sandbox, see docs/agents/security.md);
        // prompt goes via stdin.
        let mut cmd = Command::new(claude_path);
        cmd.args(["--print", "--dangerously-skip-permissions", "--model"])
            .arg(&self.model);
        cmd.args(CLAUDE_REVIEW_ARGS);

        run_review_cli("claude", cmd, Some(prompt), CLAUDE_TIMEOUT).await
    }
}

impl Default for ClaudeAgent {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl ReviewAgent for ClaudeAgent {
    fn name(&self) -> &str {
        "claude"
    }

    fn model(&self) -> &str {
        &self.model
    }

    async fn is_available(&self) -> bool {
        self.claude_path.is_some()
    }

    async fn review(&self, prompt: &str) -> Result<String> {
        self.call_cli(prompt).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_with_model() {
        let agent = ClaudeAgent::with_model("haiku".to_string());
        assert_eq!(agent.model(), "haiku");
        assert_eq!(agent.name(), "claude");
    }
}
