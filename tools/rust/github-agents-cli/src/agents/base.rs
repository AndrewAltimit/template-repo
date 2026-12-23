//! Base traits for AI agents.
//!
//! Defines the core `Agent` trait that all AI agents must implement.

use async_trait::async_trait;

use crate::error::Error;

/// Agent capabilities that determine what an agent can do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AgentCapability {
    /// Can generate code from requirements
    CodeGeneration,
    /// Can review code and provide feedback
    CodeReview,
    /// Can analyze and explain code
    CodeExplanation,
    /// Can refactor existing code
    Refactoring,
    /// Can generate documentation
    Documentation,
    /// Can debug and fix issues
    Debugging,
    /// Can create tests
    TestGeneration,
}

/// Tools a call may use. Only Claude enforces this; OpenCode and Crush always
/// have all of theirs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ToolAccess {
    /// Everything, including edits and MCP servers.
    #[default]
    Full,
    /// Commands and file reads, to check claims about the code. No edit tools
    /// and no MCP servers (commands can still write files).
    Validate,
    /// File reads and searches only. For text that nobody approved.
    ReadOnly,
}

/// Context provided to an agent for code generation or review.
#[derive(Debug, Clone, Default)]
pub struct AgentContext {
    /// Mode of operation for logs (e.g., "review", "implement")
    pub mode: Option<String>,
    /// Tools the call may use.
    pub tools: ToolAccess,
}

impl AgentContext {
    /// Create a context for implementation.
    pub fn for_implementation() -> Self {
        Self {
            mode: Some("implement".to_string()),
            ..Default::default()
        }
    }

    /// Create a context for reviews and analysis: the agent answers in text and
    /// can run commands to validate its findings.
    pub fn for_review() -> Self {
        Self {
            mode: Some("review".to_string()),
            tools: ToolAccess::Validate,
        }
    }

    /// Create a context for reading text written by strangers that no approver
    /// has looked at: no commands.
    pub fn for_unapproved_text() -> Self {
        Self {
            mode: Some("refinement".to_string()),
            tools: ToolAccess::ReadOnly,
        }
    }
}

/// Base trait for all AI agents.
///
/// Agents are responsible for generating code, reviewing code,
/// and interacting with the codebase to implement changes.
#[async_trait]
pub trait Agent: Send + Sync {
    /// Get the agent's name.
    fn name(&self) -> &str;

    /// Get the keyword used to trigger this agent (e.g., "Claude", "OpenCode").
    fn trigger_keyword(&self) -> &str;

    /// Check if the agent is available for use.
    ///
    /// This may check for required executables, API keys, or other dependencies.
    async fn is_available(&self) -> bool;

    /// Get the agent's capabilities.
    fn capabilities(&self) -> Vec<AgentCapability> {
        vec![AgentCapability::CodeGeneration]
    }

    /// Get the agent's priority for selection.
    ///
    /// Higher priority agents are preferred when multiple are available.
    /// Default priority is 50 (range: 0-100).
    fn priority(&self) -> u8 {
        50
    }

    /// Generate code based on a prompt and context.
    ///
    /// # Arguments
    ///
    /// * `prompt` - The task or question to process
    /// * `context` - Additional context for code generation
    ///
    /// # Returns
    ///
    /// Generated code or response as a string.
    ///
    /// Callers that only want text pass [`AgentContext::for_review`] or
    /// [`AgentContext::for_unapproved_text`].
    async fn generate_code(&self, prompt: &str, context: &AgentContext) -> Result<String, Error>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_agent_context_for_implementation() {
        let ctx = AgentContext::for_implementation();
        assert_eq!(ctx.mode, Some("implement".to_string()));
        assert_eq!(ctx.tools, ToolAccess::Full);
    }

    #[test]
    fn test_agent_context_for_review() {
        let ctx = AgentContext::for_review();
        assert_eq!(ctx.mode, Some("review".to_string()));
        assert_eq!(ctx.tools, ToolAccess::Validate);
    }
}
