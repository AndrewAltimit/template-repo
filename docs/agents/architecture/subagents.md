# AI Agent Personas

This directory holds three prompt documents that describe specialized roles:

- [Tech Lead](subagents/tech-lead.md): implementing features from issues
- [QA Reviewer](subagents/qa-reviewer.md): reviewing changes
- [Security Auditor](subagents/security-auditor.md): security-focused review

**No workflow or CLI loads them.** The board worker and the monitors build their own prompts, and pull request reviews use `review-profiles.yaml`. To use a persona, give the file to an agent yourself, for example by asking Claude Code to read it first.

They are guidance for a model, not a control. What limits an agent is described in the [Security Model](../security.md).
