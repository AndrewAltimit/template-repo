//! `automation-cli review respond`: feed AI reviewer feedback (and trusted
//! PR discussion) to Claude, verify it actually edited files, commit, and
//! push with remote verification.
//!
//! GitHub outputs: `made_changes`, `pushed`, `commit_sha`.

use std::collections::HashSet;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Result, bail};
use clap::Args;
use gh_validator::{SecretMasker, load_config as load_secrets_config};

use super::common::{self, CLAUDE_TIMEOUT, post_comment, truncate_in_place};
use super::summary::{self, Outcome, SUMMARY_FORMAT, SUMMARY_RULES};
use super::trust::{self, TrustLevel};
use crate::shared::{output, process, project};

/// Prompt size limits (Claude ~200k token window, ~4 chars/token)
const MAX_REVIEW_CONTENT_CHARS: usize = 80_000;
const MAX_CLAUDE_MD_CHARS: usize = 8_000;
const MAX_PR_COMMENTS_CHARS: usize = 20_000;
const MAX_TOTAL_PROMPT_CHARS: usize = 150_000;

#[derive(Args)]
pub struct RespondArgs {
    /// PR number
    pub pr_number: u64,
    /// Branch name
    pub branch: String,
    /// Current iteration count
    #[arg(default_value = "1")]
    pub iteration: u32,
    /// Maximum iterations
    #[arg(default_value = "5")]
    pub max_iterations: u32,
}

pub fn run(args: RespondArgs) -> Result<()> {
    let root = project::enter_project_root()?;

    output::header("Agent Review Response");
    output::info(&format!("PR Number: {}", args.pr_number));
    output::info(&format!("Branch: {}", args.branch));
    output::info(&format!(
        "Iteration: {} / {}",
        args.iteration, args.max_iterations
    ));

    // Safety check: git repository
    if !Path::new(".git").exists() {
        bail!("not in a git repository");
    }

    // Fetch and categorize PR comments
    output::step("Fetching PR comments with trust categorization...");
    let pr_comments = fetch_categorized_comments(args.pr_number, &root)?;

    // Collect review feedback BEFORE git operations
    let mut reviews = collect_reviews(|k| std::env::var(k).ok());

    common::configure_git("AI Review Agent", "ai-review-agent@localhost")?;
    common::checkout_branch(&args.branch)?;
    reviews.drop_unrelated(|sha| {
        process::run_check("git", &["merge-base", "--is-ancestor", sha, "HEAD"]).unwrap_or(false)
    });
    for (name, reason) in &reviews.missing {
        output::warn(&format!("{name}: not available ({reason})"));
    }

    let mut review_content = reviews.content();
    if review_content.is_empty() {
        output::warn("No review feedback found, nothing to do");
        post_comment(
            args.pr_number,
            &format!(
                "No review feedback found to process.{}\n\n\
                 <!-- agent-metadata:type=review-fix-no-feedback -->",
                reviews.missing_note()
            ),
        )?;
        report_no_commit();
        return Ok(());
    }

    // Truncate review content if needed
    truncate_in_place(&mut review_content, MAX_REVIEW_CONTENT_CHARS);
    output::info(&format!("Review content: {} chars", review_content.len()));
    // Without a marker in the review files they cover the checked-out commit.
    let commit = reviews
        .commit()
        .or_else(|| common::head_sha().ok().map(|(_, short)| short));
    let opening_line_hint = reviews.opening_line_hint(commit.as_deref());
    let missing_note = reviews.missing_note();

    // Step 1: Run precommit autoformat (formats + restages changed files)
    output::header("Step 1: Running precommit autoformat");
    run_precommit_autoformat();

    // Step 2: Invoke Claude
    output::header("Step 2: Invoking Claude for review feedback");

    let claude_md_context = load_claude_md(MAX_CLAUDE_MD_CHARS);
    let prompt = build_prompt(
        &args,
        &review_content,
        &opening_line_hint,
        &claude_md_context,
        &pr_comments,
    );

    // Validate prompt size
    if prompt.len() > MAX_TOTAL_PROMPT_CHARS {
        output::warn(&format!(
            "Prompt exceeds recommended limit ({} > {MAX_TOTAL_PROMPT_CHARS})",
            prompt.len()
        ));
    }

    let claude_outcome = run_claude_streamed(&prompt, args.iteration)?;
    let claude_output = claude_outcome.text.clone();

    // Step 3: Run precommit checks (autoformat + lint)
    output::header("Step 3: Running precommit checks");
    run_precommit_autoformat();

    // Capture lint failures so we can feed them back to Claude if needed
    let lint_failures = run_precommit_lint_capture();
    if !lint_failures.is_empty() {
        output::warn("Precommit lint check found issues; invoking Claude to fix");
        let lint_fix_prompt = format!(
            "The following lint/format issues were found after your changes. \
             Please fix them. Make only the minimal changes needed to resolve these errors.\n\n\
             ## Lint Failures\n\n{lint_failures}\n\n\
             Fix these issues now using the Edit tool. Do NOT add comments explaining \
             the fixes; just apply the minimal correction."
        );
        let _ = run_claude_streamed(&lint_fix_prompt, args.iteration);

        // Re-run autoformat + restage after lint fixes
        run_precommit_autoformat();

        // Verify lint fixes resolved the issues
        let remaining = run_precommit_lint_capture();
        if !remaining.is_empty() {
            output::warn("Lint issues remain after fix attempt; will be caught in next iteration");
        }
    }

    // Stage modifications to tracked files (avoid staging untracked temp files/artifacts)
    output::header("Step 4: Checking for changes");
    let has_changes = common::stage_tracked_changes()?;

    let agent_summary = extract_agent_summary(&claude_output);

    if !has_changes && summary::claims_fixes(&agent_summary) {
        // Claude claimed fixes but produced no git diff. Two scenarios:
        // (a) Hard hallucination: zero file-mutating tool calls; Claude
        //     didn't even try to edit files.
        // (b) Soft hallucination: Claude called Edit but the content was
        //     identical (e.g., a prior iteration already applied the fix).
        //
        // In both cases, retry with concrete context: show Claude the diff
        // from the prior iteration so it can distinguish "already fixed"
        // from "still needs work." This is much more effective than the
        // generic "you didn't modify files" prompt.
        let is_hard = claude_outcome.edited_files.is_empty();
        let label = if is_hard { "hard" } else { "soft" };
        output::warn(&format!(
            "Agent {label} hallucination: claimed accepted fixes but git diff is empty \
             ({} file-mutating tool calls); retrying with prior-diff context",
            claude_outcome.edited_files.len()
        ));

        // Get the diff from the prior iteration commit so Claude can see
        // what was already changed. This is the key context that prevents
        // the agent from re-claiming fixes it didn't make.
        let prior_diff = get_prior_iteration_diff();

        let retry_prompt = format!(
            "## IMPORTANT: Your previous attempt produced NO file changes\n\n\
             Your summary claimed to fix issues, but `git diff` shows zero changes. \
             This means either:\n\
             1. The issues were **already fixed** by a prior iteration (most likely)\n\
             2. Your Edit calls wrote identical content (a no-op)\n\
             3. You forgot to call Edit\n\n\
             {prior_diff}\n\n\
             ## What you must do now\n\n\
             1. Read each file mentioned in the review feedback\n\
             2. Check if the issue ALREADY exists in the current code or was already fixed\n\
             3. If already fixed: list under **Not changed** as \"already fixed in prior iteration\"\n\
             4. If still present: fix it with the Edit tool\n\
             5. Do NOT list anything under **Accepted** unless you made an Edit call \
                that actually changes the file content\n\
             6. Do NOT invent commit SHAs; the tooling handles git\n\n\
             ## Review Feedback\n\n{review_content}\n\n\
             ## REQUIRED: Output Summary Format\n\n\
             {SUMMARY_RULES}{opening_line_hint}\n{SUMMARY_FORMAT}"
        );

        let retry_outcome = run_claude_streamed(&retry_prompt, args.iteration)?;
        let retry_has_changes = common::stage_tracked_changes()?;
        let retry_summary = extract_agent_summary(&retry_outcome.text);

        if retry_has_changes {
            output::info("Retry produced actual file changes");
            return commit_and_push(
                &args,
                &if retry_summary.is_empty() {
                    agent_summary
                } else {
                    retry_summary
                },
                &missing_note,
                true,
            );
        }

        // Still no changes after retry. If the retry summary no longer
        // claims fixes (i.e., Claude correctly categorized everything as
        // "Not changed"), that's actually a success: post a clean
        // "no changes needed" comment instead of the hallucination warning.
        let final_summary = if retry_summary.is_empty() {
            agent_summary.clone()
        } else {
            retry_summary.clone()
        };

        if !retry_summary.is_empty() && !summary::claims_fixes(&retry_summary) {
            output::info("Retry correctly identified no changes needed");
            post_decision_comment(&args, &Outcome::NoChanges, &final_summary, &missing_note)?;
            report_no_commit();
            return Ok(());
        }

        // Retry still hallucinating: post warning.
        output::warn("Retry still produced no file changes with claimed fixes");
        post_comment(
            args.pr_number,
            &(summary::hallucination_comment(
                args.iteration + 1,
                &final_summary,
                retry_outcome
                    .stream_log_path
                    .as_deref()
                    .or(claude_outcome.stream_log_path.as_deref()),
            ) + &missing_note),
        )?;
        report_no_commit();
        return Ok(());
    }

    if !has_changes {
        output::info("No changes to commit");
        let outcome = if claude_outcome.ran {
            Outcome::NoChanges
        } else {
            Outcome::AgentMissing(None)
        };
        post_decision_comment(&args, &outcome, &agent_summary, &missing_note)?;
        report_no_commit();
        return Ok(());
    }

    commit_and_push(&args, &agent_summary, &missing_note, claude_outcome.ran)
}

fn commit_and_push(
    args: &RespondArgs,
    summary: &str,
    missing_note: &str,
    agent_ran: bool,
) -> Result<()> {
    output::step("Changes detected, creating commit...");
    let display_iter = args.iteration + 1;
    // Without a masker the subject is the generic one (see commit_subject).
    let masker = load_secret_masker().ok();
    let commit_msg = format!(
        "{}\n\n\
         Automated fix by Claude in response to AI review feedback.\n\n\
         Iteration: {}/{}\n\n\
         Co-Authored-By: AI Review Agent <noreply@anthropic.com>",
        summary::commit_subject(summary, display_iter, masker.as_ref()),
        display_iter,
        args.max_iterations
    );
    common::commit(&commit_msg)?;

    // Verify the commit actually contains changes (not an empty commit).
    let diff_stat = process::run_capture("git", &["diff", "--stat", "HEAD~1..HEAD"])?;
    if diff_stat.trim().is_empty() {
        output::warn("Commit appears empty: no file changes in diff");
        post_decision_comment(args, &Outcome::NoChanges, summary, missing_note)?;
        report_no_commit();
        return Ok(());
    }

    let (commit_full, commit_short) = common::head_sha()?;

    // Post comment BEFORE pushing: pushing triggers a new pipeline
    // run which cancels this one, so the comment must go first.
    let outcome = if agent_ran {
        Outcome::Committed(&commit_short)
    } else {
        Outcome::AgentMissing(Some(&commit_short))
    };
    post_decision_comment(args, &outcome, summary, missing_note)?;

    // Push with verification: git push alone is unreliable (can exit 0 while the
    // remote ref is unchanged). push_and_verify confirms via ls-remote that the
    // commit actually landed, handles non-fast-forward by rebasing, and retries.
    output::header("Step 5: Pushing changes");
    let branch = args.branch.clone();
    let initial_sha = commit_full.clone();
    let push_result = common::push_and_verify(&branch, &initial_sha);

    match push_result {
        Ok(final_sha) => {
            output::success(&format!(
                "Push verified: origin/{} = {}",
                args.branch, final_sha
            ));
            project::set_github_output("made_changes", "true");
            project::set_github_output("pushed", "true");
            project::set_github_output("commit_sha", &final_sha);
            Ok(())
        },
        Err(e) => {
            // Re-read HEAD in case a rebase inside push_and_verify rewrote it.
            let (current_full, current_short) =
                common::head_sha().unwrap_or((commit_full, commit_short));

            // The commit exists locally but did not reach the remote. Save a
            // format-patch so the workflow can upload it as an artifact and a
            // human (or a later iteration) can recover the lost work.
            let patch_note = match save_commit_patch(&current_full) {
                Ok(path) => {
                    output::warn(&format!("Saved unpushed commit as patch: {path}"));
                    format!(
                        "\n\nThe commit was saved as `{path}` for recovery; \
                         this file is uploaded as the `unpushed-review-commit` workflow artifact."
                    )
                },
                Err(pe) => {
                    output::warn(&format!("Failed to save commit patch: {pe}"));
                    String::new()
                },
            };

            let _ = post_comment(
                args.pr_number,
                &format!(
                    "## Review feedback: push failed\n\
                     <!-- agent-metadata:type=review-fix-push-failure -->\n\n\
                     Commit `{current_short}` was created locally but did **not** reach the \
                     remote after multiple verified retries.\n\n\
                     **Error:**\n\n```\n{e}\n```\n\n\
                     Manual intervention required. This comment supersedes the earlier \
                     \"Review feedback addressed\" comment.{patch_note}"
                ),
            );

            // Still report made_changes=true (the commit was created) but pushed=false
            // so downstream steps can distinguish "in flight" from "actually landed".
            project::set_github_output("made_changes", "true");
            project::set_github_output("pushed", "false");
            project::set_github_output("commit_sha", &current_full);
            Err(e)
        },
    }
}

/// Get the diff from the most recent agent commit (prior iteration) so the
/// retry prompt can show Claude what was already changed. Returns a formatted
/// string suitable for embedding in the prompt, or an empty string if no
/// prior agent commit is found.
fn get_prior_iteration_diff() -> String {
    // Check if the current HEAD is an agent commit.
    let author = process::run_capture("git", &["log", "-1", "--format=%an"]).unwrap_or_default();
    let author = author.trim();
    let is_agent = ["AI Review Agent", "AI Pipeline Agent", "AI Agent Bot"]
        .iter()
        .any(|a| a.eq_ignore_ascii_case(author));

    if !is_agent {
        return String::new();
    }

    // Verify HEAD~1 exists (shallow clones may not have it).
    if !process::run_check("git", &["rev-parse", "--verify", "HEAD~1"]).unwrap_or(false) {
        output::warn("Prior iteration diff unavailable (shallow clone or initial commit)");
        return String::new();
    }

    // Get the diff of the prior iteration's commit.
    let diff = match process::run_capture("git", &["diff", "--stat", "HEAD~1..HEAD"]) {
        Ok(d) => d,
        Err(e) => {
            output::warn(&format!("Failed to get prior iteration diff --stat: {e}"));
            return String::new();
        },
    };
    let diff = diff.trim();
    if diff.is_empty() {
        return String::new();
    }

    // Also get the full diff (truncated) so Claude can see actual changes.
    let full_diff = match process::run_capture("git", &["diff", "HEAD~1..HEAD"]) {
        Ok(d) => d,
        Err(e) => {
            output::warn(&format!("Failed to get prior iteration full diff: {e}"));
            String::new()
        },
    };
    let mut full_diff = full_diff.trim().to_string();
    if full_diff.len() > 4000 {
        let safe = full_diff.floor_char_boundary(4000);
        full_diff.truncate(safe);
        full_diff.push_str("\n... (truncated)");
    }

    format!(
        "## Prior iteration already made these changes\n\n\
         The previous agent iteration (HEAD commit by `{author}`) modified:\n\
         ```\n{diff}\n```\n\n\
         Full diff:\n```diff\n{full_diff}\n```\n\n\
         If an issue from the review feedback was addressed by these changes, \
         it is **already fixed**; list it under `Not changed`, not `Accepted`.\n"
    )
}

/// Mark the "no commit produced" state unambiguously in GitHub Actions outputs.
fn report_no_commit() {
    project::set_github_output("made_changes", "false");
    project::set_github_output("pushed", "false");
    project::set_github_output("commit_sha", "");
}

/// Persist the unpushed commit as a `.patch` file in `$RUNNER_TEMP/review-agent-patches/`
/// so the workflow can upload it as an artifact for manual recovery.
///
/// The patch is masked through `gh-validator`'s `SecretMasker` (same `.secrets.yaml`
/// as PR-comment masking) before hitting disk. We do NOT structurally redact the
/// patch the way we do the stream log: the patch *is* the work to recover, and
/// stripping its content would make it un-applicable. Pattern-based masking
/// handles known secret formats without breaking the diff format.
///
/// Fail-closed: if `.secrets.yaml` is missing or unparseable, no patch is written.
fn save_commit_patch(sha: &str) -> Result<String> {
    let masker = load_secret_masker()?;
    let raw_patch = process::run_capture("git", &["format-patch", "-1", "HEAD", "--stdout"])?;
    let (masked_patch, _modified) = masker.mask(&raw_patch);

    let base = std::env::var("RUNNER_TEMP")
        .ok()
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let dir = base.join("review-agent-patches");
    std::fs::create_dir_all(&dir)?;
    let short_end = sha.len().min(12);
    let path = dir.join(format!("unpushed-{}.patch", &sha[..short_end]));
    std::fs::write(&path, masked_patch)?;
    Ok(path.to_string_lossy().to_string())
}

/// One reviewer's feedback.
#[derive(Debug)]
struct Review {
    name: &'static str,
    text: String,
}

/// What the reviewers said, and which reviews there are none of.
#[derive(Debug, Default)]
struct Reviews {
    found: Vec<Review>,
    /// Display name and reason. Reported on the PR and to the agent, so that a
    /// review that did not happen does not pass for one without findings.
    missing: Vec<(&'static str, String)>,
}

impl Reviews {
    /// All feedback as one markdown document (empty without any review).
    fn content(&self) -> String {
        self.found
            .iter()
            .map(|r| format!("## {} Feedback\n\n{}\n\n", r.name, r.text))
            .collect()
    }

    /// Short SHA of the reviewed commit, if a review names it.
    fn commit(&self) -> Option<String> {
        self.found
            .iter()
            .find_map(|r| reviewed_commit(&r.text))
            .map(|sha| sha[..7].to_string())
    }

    /// Set aside reviews of commits for which `on_branch` is false. The files
    /// are untracked, so a reused workspace can hold those of another PR.
    fn drop_unrelated(&mut self, on_branch: impl Fn(&str) -> bool) {
        for review in std::mem::take(&mut self.found) {
            match reviewed_commit(&review.text) {
                Some(sha) if !on_branch(&sha) => self.missing.push((
                    review.name,
                    format!("the file is about `{}`, not this branch", &sha[..7]),
                )),
                _ => self.found.push(review),
            }
        }
    }

    fn missing_list(&self) -> String {
        self.missing
            .iter()
            .map(|(name, reason)| format!("{name} ({reason})"))
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// The facts for the summary's opening line, so the agent need not guess.
    fn opening_line_hint(&self, commit: Option<&str>) -> String {
        let names: Vec<_> = self.found.iter().map(|r| r.name).collect();
        let commit = commit
            .map(|c| format!(" of commit `{c}`"))
            .unwrap_or_default();
        let mut hint = format!(
            "You were given: {}{commit}. Name exactly these in the opening line.\n",
            names.join(", ")
        );
        if !self.missing.is_empty() {
            hint.push_str(&format!(
                "Not available: {}. Do not say or imply that these found nothing.\n",
                self.missing_list()
            ));
        }
        hint
    }

    /// Paragraph for PR comments naming the missing reviews (empty if none).
    fn missing_note(&self) -> String {
        if self.missing.is_empty() {
            return String::new();
        }
        format!(
            "\n\n> **Reviews not available:** {}. Their findings, if any, are unknown.",
            self.missing_list()
        )
    }
}

/// Full SHA from a `<!-- NAME-review-marker:commit:SHA -->` reviewer marker.
fn reviewed_commit(review: &str) -> Option<String> {
    let (_, rest) = review.split_once("-review-marker:commit:")?;
    let sha: String = rest.chars().take_while(char::is_ascii_hexdigit).collect();
    (sha.len() >= 7).then_some(sha)
}

/// Why there is no review, if `text` is the
/// `<!-- github-agents:no-review:STATUS -->` note that the review actions save
/// in place of one.
fn no_review_reason(text: &str) -> Option<&'static str> {
    let status = text
        .trim_start()
        .strip_prefix("<!-- github-agents:no-review:")?;
    Some(match status.split_once(" -->").map(|(s, _)| s) {
        Some("rate_limited") => "skipped: API rate or usage limit",
        Some("unavailable") => "skipped: API unavailable",
        Some("nothing_to_review") => "no changes to review",
        Some("failure") => "review failed",
        _ => "no review was made",
    })
}

/// Read every reviewer's saved feedback file (env var path override, else the
/// default path).
fn collect_reviews(env: impl Fn(&str) -> Option<String>) -> Reviews {
    // (env var, default path, display name)
    const SOURCES: [(&str, &str, &str); 3] = [
        (
            "CLAUDE_SECURITY_REVIEW_PATH",
            "claude-security-review.md",
            "Claude Security Review",
        ),
        (
            "CLAUDE_QUALITY_REVIEW_PATH",
            "claude-quality-review.md",
            "Claude Quality Review",
        ),
        (
            "OPENROUTER_REVIEW_PATH",
            "openrouter-review.md",
            "OpenRouter Review",
        ),
    ];

    let mut reviews = Reviews::default();
    for (env_var, default_path, name) in SOURCES {
        let path = env(env_var).unwrap_or_else(|| default_path.to_string());
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        if text.trim().is_empty() {
            reviews.missing.push((name, "no output found".to_string()));
        } else if let Some(reason) = no_review_reason(&text) {
            reviews.missing.push((name, reason.to_string()));
        } else {
            output::info(&format!("Found {name} at: {path}"));
            reviews.found.push(Review { name, text });
        }
    }
    reviews
}

fn fetch_categorized_comments(pr_number: u64, root: &Path) -> Result<String> {
    let repo = std::env::var("GITHUB_REPOSITORY").unwrap_or_default();
    if repo.is_empty() || !process::command_exists("gh") {
        return Ok(String::new());
    }

    let policy = trust::load(root);

    let json = match process::run_capture(
        "gh",
        &[
            "api",
            &format!("repos/{repo}/issues/{pr_number}/comments"),
            "--paginate",
        ],
    ) {
        Ok(j) => j,
        Err(e) => {
            output::warn(&format!("Could not fetch PR comments: {e}"));
            return Ok(String::new());
        },
    };

    let comments = match parse_paginated_array(&json) {
        Ok(c) => c,
        Err(e) => {
            output::warn(&format!("Could not parse PR comments JSON: {e}"));
            return Ok(String::new());
        },
    };

    let mut admin_comments = Vec::new();
    let mut trusted_comments = Vec::new();
    let mut other_comments = Vec::new();

    for c in &comments {
        let author = c["user"]["login"].as_str().unwrap_or("");
        let body = c["body"].as_str().unwrap_or("").trim().to_string();

        // Skip AI reviews (all carry <!-- NAME-review-marker:commit:SHA -->): the
        // current ones come from the review files, older ones are out of date.
        if body.contains("-review-marker:commit:") {
            continue;
        }
        if body.len() < 10 {
            continue;
        }

        let level = policy.comment_level(author, &body);
        let body = if body.len() > 2000 {
            let safe_end = body.floor_char_boundary(2000);
            format!("{}... (truncated)", &body[..safe_end])
        } else {
            body
        };

        let formatted = format!("**@{author}**: {body}");

        match level {
            TrustLevel::Admin => admin_comments.push(formatted),
            TrustLevel::Trusted => trusted_comments.push(formatted),
            TrustLevel::Community => other_comments.push(formatted),
        }
    }

    let mut result = String::new();

    if !admin_comments.is_empty() {
        result.push_str(trust::header(TrustLevel::Admin));
        result.push('\n');
        for c in &admin_comments {
            result.push_str(c);
            result.push('\n');
        }
        result.push('\n');
    }
    if !trusted_comments.is_empty() {
        result.push_str(trust::header(TrustLevel::Trusted));
        result.push('\n');
        for c in &trusted_comments {
            result.push_str(c);
            result.push('\n');
        }
        result.push('\n');
    }
    if !other_comments.is_empty() {
        result.push_str(trust::header(TrustLevel::Community));
        result.push('\n');
        // Only include last 5 untrusted comments
        for c in other_comments.iter().rev().take(5).rev() {
            result.push_str(c);
            result.push('\n');
        }
        result.push('\n');
    }

    if !result.is_empty() {
        result = format!("## PR Discussion Context\n\n{result}");
    }

    // Truncate if needed
    truncate_in_place(&mut result, MAX_PR_COMMENTS_CHARS);
    Ok(result)
}

/// Parse `gh api --paginate` output, which is one JSON array *per page*
/// written back to back (`[...][...]`), into a single list.
fn parse_paginated_array(json: &str) -> Result<Vec<serde_json::Value>> {
    let mut all = Vec::new();
    for page in serde_json::Deserializer::from_str(json).into_iter::<Vec<serde_json::Value>>() {
        all.extend(page?);
    }
    Ok(all)
}

fn build_prompt(
    args: &RespondArgs,
    review_content: &str,
    opening_line_hint: &str,
    claude_md: &str,
    pr_comments: &str,
) -> String {
    let mut prompt = format!(
        "You are addressing AI code review feedback for a pull request.\n\n\
         ## Iteration Status: {} of {}\n\n",
        args.iteration, args.max_iterations
    );

    if args.iteration >= 4 {
        prompt.push_str(
            "**IMPORTANT: This PR has already been through many review cycles.**\n\
             At this point, only fix issues that meet the HIGH SEVERITY threshold:\n\
             - Security vulnerabilities (injection, auth bypass, data exposure)\n\
             - Crashes or data corruption bugs\n\
             - Build/test failures\n\n\
             Do NOT fix: minor style issues, speculative edge cases, theoretical improvements.\n\n",
        );
    } else if args.iteration >= 3 {
        prompt.push_str(
            "**NOTE: This PR has been through several review cycles.**\n\
             Focus on issues with clear, demonstrable impact:\n\
             - Security vulnerabilities and correctness bugs\n\
             - Build/test failures\n\
             - Logic errors that produce wrong results\n\
             - Resource leaks or error-handling gaps at trust boundaries\n\n\
             Skip: style preferences, speculative edge cases, theoretical improvements \
             with no concrete failure scenario.\n\n",
        );
    }

    prompt.push_str(
        "## Your Task\n\
         Review the feedback from the AI reviewers below, and fix legitimate issues.\n\n\
         ## How to Work\n\
         1. **Read the files first** - Use the Read tool to examine any file mentioned\n\
         2. **Verify claims** - Check if the reported issue actually exists in the current code\n\
         3. **Check prior fixes** - A previous iteration may have already fixed an issue. \
         If the code already contains the fix, list it under \"Not changed\" with \
         \"already fixed in prior iteration\", do NOT list it under \"Accepted\"\n\
         4. **Assess severity** - Is this a real bug or speculative?\n\
         5. **Fix or skip** - Fix real issues; skip theoretical ones\n\n\
         ## CRITICAL: You MUST Actually Edit Files\n\
         If you decide to fix an issue, you MUST use the Edit or Write tool to modify \
         the source files. Do NOT just describe or plan changes; apply them. \
         If you list something under \"Accepted\" in your summary, the corresponding \
         file MUST have been modified by an Edit or Write tool call. \
         If you cannot or choose not to modify a file, list that issue under \
         \"Not changed\" or \"Needs a human\" instead.\n\
         Do NOT fabricate commit SHAs or claim commits exist; the tooling handles \
         git operations. Your job is only to edit files and produce the summary.\n\n",
    );

    if !claude_md.is_empty() {
        prompt.push_str(&format!(
            "\n## Codebase Context (from CLAUDE.md)\n{claude_md}\n"
        ));
    }

    if !pr_comments.is_empty() {
        prompt.push_str(&format!(
            "\n{pr_comments}\n\n\
             **IMPORTANT:** If an ADMIN comment explains a technical limitation, \
             that overrides any reviewer suggestion to the contrary.\n\n"
        ));
    }

    prompt.push_str(&format!(
        "\n## Review Feedback to Address\n\n{review_content}\n\n---\n\n\
         Please analyze the feedback above, verify each issue, and fix what's actually broken.\n\n\
         ## REQUIRED: Output Summary Format\n\n\
         After completing your work, output a summary between these markers.\n\
         {SUMMARY_RULES}{opening_line_hint}\n{SUMMARY_FORMAT}"
    ));

    prompt
}

/// `CLAUDE.md` with `@AGENTS.md`-style import lines inlined (one level,
/// confined to the repository root). Read through the PR trust layer: a PR
/// that edits it (or an imported file) gets the base-branch version.
fn load_claude_md(max_chars: usize) -> String {
    match trust_common::source::read_trusted_file_with_imports(
        std::path::Path::new("CLAUDE.md"),
        &mut |m: &str| output::warn(m),
    ) {
        Ok(mut content) => {
            truncate_in_place(&mut content, max_chars);
            content
        },
        Err(_) => String::new(),
    }
}

/// Tool names that mutate files on disk. If Claude claims to have fixed
/// issues but called none of these, the claim is a hallucination.
const FILE_MUTATING_TOOLS: &[&str] = &["Edit", "Write", "MultiEdit", "NotebookEdit"];

/// Result of a Claude invocation: extracted text plus the set of files that
/// Claude actually mutated via tool_use events, plus the on-disk path of the
/// raw stream-json log (for artifact upload / post-mortem).
struct ClaudeOutcome {
    /// False when the Claude CLI is not installed.
    ran: bool,
    text: String,
    edited_files: HashSet<String>,
    stream_log_path: Option<String>,
}

/// Invoke Claude in non-interactive print mode with stream-json output, save
/// the raw stream as a JSONL log file, and parse it into a ClaudeOutcome.
///
/// stream-json gives us structured `tool_use` events that we can cross-check
/// against Claude's free-text summary; without this, we cannot tell whether
/// Claude actually edited files or just generated a plausible-sounding summary.
fn run_claude_streamed(prompt: &str, iteration: u32) -> Result<ClaudeOutcome> {
    let Some(claude_cmd) = common::find_claude_cli() else {
        output::warn("Claude CLI not found, skipping AI-assisted fixes");
        return Ok(ClaudeOutcome {
            ran: false,
            text: String::new(),
            edited_files: HashSet::new(),
            stream_log_path: None,
        });
    };

    output::step("Running Claude (-p stream-json, 20 min timeout)...");
    let prompt_file = common::write_temp(prompt)?;
    let raw = process::run_capture_with_timeout(
        claude_cmd,
        &[
            "-p",
            "--output-format",
            "stream-json",
            "--verbose",
            "--dangerously-skip-permissions",
        ],
        prompt_file.path(),
        CLAUDE_TIMEOUT,
    )?;

    let (text, edited_files) = parse_claude_stream(&raw);
    let stream_log_path = match save_claude_stream_log(iteration, &raw) {
        Ok(p) => Some(p),
        Err(e) => {
            output::warn(&format!("Claude stream log not saved: {e}"));
            None
        },
    };

    if let Some(ref p) = stream_log_path {
        output::info(&format!("Claude stream log saved: {p}"));
    }
    output::info(&format!(
        "Claude tool_use touched {} file(s){}",
        edited_files.len(),
        if edited_files.is_empty() {
            String::new()
        } else {
            format!(
                " ({})",
                edited_files.iter().cloned().collect::<Vec<_>>().join(", ")
            )
        }
    ));

    Ok(ClaudeOutcome {
        ran: true,
        text,
        edited_files,
        stream_log_path,
    })
}

/// Parse stream-json output from Claude CLI. Returns concatenated assistant
/// text plus the set of file paths touched by mutating tool calls.
///
/// Claude Code emits one JSON object per line. Assistant messages carry an
/// inner `message.content` array of blocks; we walk those for `text` and
/// `tool_use` blocks. Malformed lines are skipped silently; the CLI sometimes
/// emits non-JSON warnings on stderr and we want to be robust.
fn parse_claude_stream(stream: &str) -> (String, HashSet<String>) {
    let mut text = String::new();
    let mut edited: HashSet<String> = HashSet::new();

    for line in stream.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let Ok(event) = serde_json::from_str::<serde_json::Value>(line) else {
            continue;
        };

        match event["type"].as_str() {
            Some("assistant") => {
                if let Some(blocks) = event["message"]["content"].as_array() {
                    for block in blocks {
                        match block["type"].as_str() {
                            Some("text") => {
                                if let Some(t) = block["text"].as_str() {
                                    text.push_str(t);
                                    text.push('\n');
                                }
                            },
                            Some("tool_use") => {
                                let name = block["name"].as_str().unwrap_or("");
                                if FILE_MUTATING_TOOLS.contains(&name) {
                                    let path = block["input"]["file_path"]
                                        .as_str()
                                        .or_else(|| block["input"]["notebook_path"].as_str());
                                    if let Some(p) = path {
                                        edited.insert(p.to_string());
                                    }
                                }
                            },
                            _ => {},
                        }
                    }
                }
            },
            // Some CLI versions emit a final {"type":"result","result":"..."}
            // event with the model's last response. Include it so the summary
            // marker extraction still works if the assistant text was empty.
            Some("result") => {
                if let Some(r) = event["result"].as_str() {
                    text.push_str(r);
                    text.push('\n');
                }
            },
            _ => {},
        }
    }

    (text, edited)
}

/// Save the raw Claude stream-json output to a JSONL file under
/// `$RUNNER_TEMP/review-agent-logs/`. The pr-review-fix workflow uploads this
/// directory as the `review-agent-claude-logs` artifact.
///
/// Stream content is sanitized in two passes before hitting disk:
/// 1. **Structural redaction** (`redact_tool_payloads`): strips `Edit`/`Write`/
///    `MultiEdit` content fields and `tool_result` content bodies entirely,
///    keeping only metadata (tool name, file_path, byte counts) so we can still
///    see *what* Claude was trying to do.
/// 2. **Pattern masking** via `gh-validator`'s `SecretMasker`, loaded from
///    `.secrets.yaml`. Catches anything the structural pass missed (e.g. tokens
///    in Bash command strings or assistant text).
///
/// Fail-closed: if `.secrets.yaml` is missing or unparseable, no log is written.
fn save_claude_stream_log(iteration: u32, content: &str) -> Result<String> {
    let masker = load_secret_masker()?;
    let redacted = redact_tool_payloads(content);
    let (sanitized, _modified) = masker.mask(&redacted);

    let base = std::env::var("RUNNER_TEMP")
        .ok()
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let dir = base.join("review-agent-logs");
    std::fs::create_dir_all(&dir)?;
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let path = dir.join(format!("claude-stream-iter{iteration}-{ts}.jsonl"));
    std::fs::write(&path, sanitized)?;
    Ok(path.to_string_lossy().to_string())
}

/// Load the shared `SecretMasker` from `.secrets.yaml` (same config the
/// gh-validator wrapper uses for `gh pr comment` masking). Fail-closed: if the
/// config is missing or invalid, return an error and let the caller skip the
/// artifact rather than write an unmasked file.
fn load_secret_masker() -> Result<SecretMasker> {
    let config = load_secrets_config().map_err(|e| {
        anyhow::anyhow!(
            "fail-closed: cannot load .secrets.yaml for artifact masking ({e}); \
             skipping artifact write to avoid leaking unmasked content"
        )
    })?;
    Ok(SecretMasker::new(&config))
}

/// Walk a stream-json string line-by-line and strip content payloads from
/// `tool_use` and `tool_result` blocks while preserving structure and
/// identifying metadata. The result is still valid JSONL: every line either
/// stays as-is (non-JSON, system events, etc.) or is re-serialized after
/// in-place mutation.
///
/// Fields redacted:
/// - `tool_use.input.old_string` / `new_string` / `content` / `new_source` → `<redacted: N chars>`
/// - `tool_use.input.edits[].old_string` / `new_string` (MultiEdit) → same
/// - top-level `tool_use_result` on user events → same
/// - `tool_result.content` (string form OR array of `{type:"text",text:"..."}`)
///
/// Fields kept:
/// - `tool_use.name`, `id`, `input.file_path`, `input.command`, `input.pattern`,
///   `input.url`, etc. (anything that describes *what* Claude was doing).
/// - `text` blocks (assistant reasoning / summary marker)
/// - `system` / `result` events
fn redact_tool_payloads(stream: &str) -> String {
    let mut out = String::with_capacity(stream.len());
    for line in stream.lines() {
        if line.trim().is_empty() {
            out.push('\n');
            continue;
        }
        match serde_json::from_str::<serde_json::Value>(line) {
            Ok(mut event) => {
                redact_event_in_place(&mut event);
                match serde_json::to_string(&event) {
                    Ok(s) => out.push_str(&s),
                    Err(_) => out.push_str(line),
                }
            },
            Err(_) => out.push_str(line),
        }
        out.push('\n');
    }
    out
}

/// Mutate a single parsed JSON event to strip content payloads from any
/// `tool_use` / `tool_result` blocks it contains.
fn redact_event_in_place(event: &mut serde_json::Value) {
    // User events repeat the tool's structured result (whole files, command
    // output) next to `message`.
    if let Some(v) = event.get_mut("tool_use_result") {
        *v = serde_json::Value::String(redacted_marker(v));
    }
    let Some(content) = event
        .get_mut("message")
        .and_then(|m| m.get_mut("content"))
        .and_then(|c| c.as_array_mut())
    else {
        return;
    };
    for block in content.iter_mut() {
        let Some(block_type) = block.get("type").and_then(|t| t.as_str()) else {
            continue;
        };
        match block_type {
            "tool_use" => redact_tool_use_input(block),
            "tool_result" => redact_tool_result(block),
            _ => {},
        }
    }
}

fn redact_tool_use_input(block: &mut serde_json::Value) {
    let Some(input) = block.get_mut("input").and_then(|i| i.as_object_mut()) else {
        return;
    };
    for key in ["old_string", "new_string", "content", "new_source"] {
        if let Some(v) = input.get_mut(key) {
            *v = serde_json::Value::String(redacted_marker(v));
        }
    }
    // MultiEdit nests an array of {old_string, new_string} edit specs.
    if let Some(edits) = input.get_mut("edits").and_then(|e| e.as_array_mut()) {
        for edit in edits.iter_mut() {
            if let Some(obj) = edit.as_object_mut() {
                for key in ["old_string", "new_string"] {
                    if let Some(v) = obj.get_mut(key) {
                        *v = serde_json::Value::String(redacted_marker(v));
                    }
                }
            }
        }
    }
}

fn redact_tool_result(block: &mut serde_json::Value) {
    let Some(content) = block.get_mut("content") else {
        return;
    };
    match content {
        // String form: replace whole string with marker.
        serde_json::Value::String(_) => {
            *content = serde_json::Value::String(redacted_marker(content));
        },
        // Array of content blocks (each may carry a `text` field). Replace
        // each block's `text` with a marker so the structure is preserved.
        serde_json::Value::Array(blocks) => {
            for b in blocks.iter_mut() {
                if let Some(obj) = b.as_object_mut()
                    && let Some(text) = obj.get_mut("text")
                {
                    *text = serde_json::Value::String(redacted_marker(text));
                }
            }
        },
        _ => {},
    }
}

/// Build a `<redacted: N chars>` marker that records the size of what was
/// stripped, so debugging can still tell whether the field was empty or large.
fn redacted_marker(value: &serde_json::Value) -> String {
    let len = match value {
        serde_json::Value::String(s) => s.len(),
        other => other.to_string().len(),
    };
    format!("<redacted: {len} chars>")
}

fn extract_agent_summary(output: &str) -> String {
    let start_marker = "---AGENT-SUMMARY-START---";
    let end_marker = "---AGENT-SUMMARY-END---";

    // Use the LAST start marker: the model may quote the format earlier in
    // its reasoning, and the final summary is what matters.
    if let Some(start) = output.rfind(start_marker)
        && let Some(end) = output[start..].find(end_marker)
    {
        let summary = &output[start + start_marker.len()..start + end];
        return summary.trim().to_string();
    }

    // Fallback: last 20 meaningful lines
    output
        .lines()
        .rev()
        .filter(|l| !l.trim().is_empty())
        .take(20)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect::<Vec<_>>()
        .join("\n")
}

fn post_decision_comment(
    args: &RespondArgs,
    outcome: &Outcome,
    summary: &str,
    missing_note: &str,
) -> Result<()> {
    post_comment(
        args.pr_number,
        &(summary::decision_comment(args.iteration + 1, outcome, summary) + missing_note),
    )
}

/// Run autoformat via the precommit module and restage changed files.
/// Errors are logged but not fatal; formatting is best-effort.
fn run_precommit_autoformat() {
    if let Err(e) = super::precommit::run_autoformat_and_restage() {
        output::warn(&format!("Autoformat/restage failed (non-fatal): {e}"));
    }
}

/// Run the lint gate (`AGENT_LINT_CMD`, default the `lint-basic` CI stage)
/// and capture error output for agent feedback. Returns the error output
/// (empty if all checks pass, are skipped, or cannot run in this repo).
fn run_precommit_lint_capture() -> String {
    use super::precommit::{Gate, LINT_CMD_ENV};

    let gate = Gate::from_process_env(LINT_CMD_ENV, &["lint-basic"]);
    if gate == Gate::Skip {
        output::info(&format!("Lint gate skipped ({LINT_CMD_ENV} is empty)"));
    }
    lint_failures_text(&gate.run_captured())
}

/// Format failed lint checks for the agent. Checks that could not run at all
/// are logged and left out: they are not code problems the agent can fix.
fn lint_failures_text(checks: &[super::precommit::CheckResult]) -> String {
    let mut errors = String::new();
    for check in checks.iter().filter(|c| !c.passed) {
        if check.unavailable {
            output::warn(&format!(
                "lint stage '{}' is not available in this repository; skipping. Set \
                 {} to this repo's lint command (or to an empty string to skip)",
                check.name,
                super::precommit::LINT_CMD_ENV
            ));
            continue;
        }
        if !errors.is_empty() {
            errors.push('\n');
        }
        errors.push_str(&format!("### {} failures:\n", check.name));
        errors.push_str(&check.error_output);
        errors.push('\n');
    }
    errors
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lint_failures_text_skips_unavailable_checks() {
        use super::super::precommit::CheckResult;
        let check = |name: &str, passed: bool, unavailable: bool, err: &str| CheckResult {
            name: name.to_string(),
            passed,
            unavailable,
            error_output: err.to_string(),
            raw_output: String::new(),
        };
        // A repo without template-repo's compose services: nothing for Claude.
        let only_unavailable = [check(
            "lint-basic",
            false,
            true,
            "no such service: python-ci",
        )];
        assert!(lint_failures_text(&only_unavailable).is_empty());

        let mixed = [
            check("lint-basic", false, true, "no such service: python-ci"),
            check("cargo clippy", false, false, "error: unused import"),
            check("fmt", true, false, ""),
        ];
        let text = lint_failures_text(&mixed);
        assert!(text.contains("### cargo clippy failures:"), "{text}");
        assert!(text.contains("unused import"), "{text}");
        assert!(!text.contains("python-ci"), "{text}");
        assert!(!text.contains("fmt failures"), "{text}");
    }

    #[test]
    fn extract_agent_summary_parses_markers() {
        let output = "Some preamble\n\
                       ---AGENT-SUMMARY-START---\n\
                       ### Fixed Issues\n- a bug\n\
                       ---AGENT-SUMMARY-END---\n\
                       trailing text";
        let summary = extract_agent_summary(output);
        assert!(summary.contains("### Fixed Issues"));
        assert!(summary.contains("- a bug"));
        assert!(!summary.contains("preamble"));
    }

    #[test]
    fn parse_claude_stream_extracts_text_and_edits() {
        let stream = r#"{"type":"system","subtype":"init","session_id":"abc"}
{"type":"assistant","message":{"content":[{"type":"text","text":"Reading the file."}]}}
{"type":"assistant","message":{"content":[{"type":"tool_use","id":"t1","name":"Edit","input":{"file_path":"src/foo.rs","old_string":"a","new_string":"b"}}]}}
{"type":"assistant","message":{"content":[{"type":"tool_use","id":"t2","name":"Write","input":{"file_path":"src/bar.rs","content":"hi"}}]}}
{"type":"assistant","message":{"content":[{"type":"tool_use","id":"t3","name":"MultiEdit","input":{"file_path":"src/baz.rs","edits":[]}}]}}
{"type":"result","result":"---AGENT-SUMMARY-START---\n### Fixed Issues\n- foo\n---AGENT-SUMMARY-END---"}
"#;
        let (text, edited) = parse_claude_stream(stream);
        assert!(text.contains("Reading the file."));
        assert!(text.contains("---AGENT-SUMMARY-START---"));
        assert_eq!(edited.len(), 3);
        assert!(edited.contains("src/foo.rs"));
        assert!(edited.contains("src/bar.rs"));
        assert!(edited.contains("src/baz.rs"));
    }

    #[test]
    fn parse_claude_stream_ignores_non_mutating_tools() {
        let stream = r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"r1","name":"Read","input":{"file_path":"src/foo.rs"}}]}}
{"type":"assistant","message":{"content":[{"type":"tool_use","id":"b1","name":"Bash","input":{"command":"ls"}}]}}
{"type":"assistant","message":{"content":[{"type":"tool_use","id":"g1","name":"Grep","input":{"pattern":"x"}}]}}
"#;
        let (_, edited) = parse_claude_stream(stream);
        assert!(
            edited.is_empty(),
            "Read/Bash/Grep should not count as mutations: {edited:?}"
        );
    }

    #[test]
    fn parse_claude_stream_skips_malformed_lines() {
        let stream = "{not json\n\n{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"text\",\"text\":\"ok\"}]}}\ngarbage trailer\n";
        let (text, edited) = parse_claude_stream(stream);
        assert!(text.contains("ok"));
        assert!(edited.is_empty());
    }

    #[test]
    fn parse_claude_stream_handles_empty_input() {
        let (text, edited) = parse_claude_stream("");
        assert!(text.is_empty());
        assert!(edited.is_empty());
    }

    #[test]
    fn redact_tool_payloads_strips_edit_strings_keeps_metadata() {
        let stream = r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"t1","name":"Edit","input":{"file_path":"src/foo.rs","old_string":"SECRET=ghp_abcdefghijklmnopqrstuvwxyz0123456789","new_string":"SECRET=redacted"}}]}}"#;
        let out = redact_tool_payloads(stream);
        assert!(out.contains("\"file_path\":\"src/foo.rs\""));
        assert!(out.contains("\"name\":\"Edit\""));
        assert!(out.contains("<redacted:"));
        assert!(!out.contains("ghp_abcdefghijklmnopqrstuvwxyz0123456789"));
        assert!(!out.contains("SECRET=redacted"));
    }

    #[test]
    fn redact_tool_payloads_strips_write_content() {
        let stream = r#"{"type":"assistant","message":{"content":[{"type":"tool_use","name":"Write","input":{"file_path":"out.txt","content":"line1\nline2\nsecret-here"}}]}}"#;
        let out = redact_tool_payloads(stream);
        assert!(out.contains("\"file_path\":\"out.txt\""));
        assert!(!out.contains("secret-here"));
        assert!(!out.contains("line1"));
        assert!(out.contains("<redacted:"));
    }

    #[test]
    fn redact_tool_payloads_strips_multiedit_array() {
        let stream = r#"{"type":"assistant","message":{"content":[{"type":"tool_use","name":"MultiEdit","input":{"file_path":"a.rs","edits":[{"old_string":"FOO","new_string":"BAR"},{"old_string":"BAZ","new_string":"QUX"}]}}]}}"#;
        let out = redact_tool_payloads(stream);
        assert!(out.contains("\"file_path\":\"a.rs\""));
        // Both edit specs should be present (structure preserved) but content stripped
        assert!(!out.contains("\"FOO\""));
        assert!(!out.contains("\"BAR\""));
        assert!(!out.contains("\"BAZ\""));
        assert!(!out.contains("\"QUX\""));
        // Two redacted markers per edit, two edits = 4 markers minimum
        assert_eq!(out.matches("<redacted:").count(), 4);
    }

    #[test]
    fn redact_tool_payloads_strips_tool_result_string() {
        let stream = r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"t1","content":"file contents with token=ghp_secrettoken1234567890"}]}}"#;
        let out = redact_tool_payloads(stream);
        assert!(out.contains("\"tool_use_id\":\"t1\""));
        assert!(!out.contains("ghp_secrettoken1234567890"));
        assert!(!out.contains("file contents"));
        assert!(out.contains("<redacted:"));
    }

    #[test]
    fn redact_tool_payloads_strips_tool_result_array_text() {
        let stream = r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"t1","content":[{"type":"text","text":"sensitive output"}]}]}}"#;
        let out = redact_tool_payloads(stream);
        assert!(out.contains("\"tool_use_id\":\"t1\""));
        assert!(!out.contains("sensitive output"));
        assert!(out.contains("<redacted:"));
    }

    #[test]
    fn redact_tool_payloads_keeps_text_blocks_and_bash_command() {
        let stream = r#"{"type":"assistant","message":{"content":[{"type":"text","text":"I will run a command"},{"type":"tool_use","name":"Bash","input":{"command":"ls -la","description":"list"}}]}}"#;
        let out = redact_tool_payloads(stream);
        assert!(out.contains("I will run a command"));
        assert!(out.contains("\"command\":\"ls -la\""));
        // Bash inputs are NOT structurally redacted; SecretMasker handles
        // pattern-based secret redaction afterward.
        assert!(!out.contains("<redacted:"));
    }

    #[test]
    fn redact_tool_payloads_passes_through_non_json_lines() {
        let stream =
            "not json line\n{\"type\":\"system\",\"subtype\":\"init\"}\nanother garbage line";
        let out = redact_tool_payloads(stream);
        assert!(out.contains("not json line"));
        assert!(out.contains("\"system\""));
        assert!(out.contains("another garbage line"));
    }

    #[test]
    fn redact_tool_payloads_preserves_assistant_text_for_summary_extraction() {
        // The summary marker lives in assistant text blocks; it MUST survive
        // redaction so extract_agent_summary still works on the saved log.
        let stream = r#"{"type":"assistant","message":{"content":[{"type":"text","text":"---AGENT-SUMMARY-START---\n### Fixed Issues\n- foo\n---AGENT-SUMMARY-END---"}]}}"#;
        let out = redact_tool_payloads(stream);
        assert!(out.contains("---AGENT-SUMMARY-START---"));
        assert!(out.contains("---AGENT-SUMMARY-END---"));
    }

    #[test]
    fn redacted_marker_records_size() {
        let v = serde_json::Value::String("12345".to_string());
        assert_eq!(redacted_marker(&v), "<redacted: 5 chars>");
    }

    #[test]
    fn parse_claude_stream_dedupes_repeated_edits() {
        let stream = r#"{"type":"assistant","message":{"content":[{"type":"tool_use","name":"Edit","input":{"file_path":"a.rs"}}]}}
{"type":"assistant","message":{"content":[{"type":"tool_use","name":"Edit","input":{"file_path":"a.rs"}}]}}
"#;
        let (_, edited) = parse_claude_stream(stream);
        assert_eq!(edited.len(), 1);
        assert!(edited.contains("a.rs"));
    }

    #[test]
    fn extract_agent_summary_uses_last_block() {
        let output = "I will print ---AGENT-SUMMARY-START--- x ---AGENT-SUMMARY-END--- later.\n\
                      ---AGENT-SUMMARY-START---\n### Fixed Issues\n- real\n---AGENT-SUMMARY-END---";
        let summary = extract_agent_summary(output);
        assert!(summary.contains("- real"));
        assert!(!summary.contains(" x "));
    }

    #[test]
    fn reviews_name_their_sources_and_commit() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("sec.md");
        std::fs::write(
            &file,
            "## Review\n<!-- claude-review-marker:commit:abcdef1234567 -->\nA bug",
        )
        .unwrap();
        let mut reviews = collect_reviews(|k| {
            Some(match k {
                "CLAUDE_SECURITY_REVIEW_PATH" => file.to_string_lossy().into_owned(),
                _ => dir.path().join("absent.md").to_string_lossy().into_owned(),
            })
        });
        let commit = reviews.commit();
        assert_eq!(commit.as_deref(), Some("abcdef1"));
        let hint = reviews.opening_line_hint(commit.as_deref());

        let args = RespondArgs {
            pr_number: 1,
            branch: "b".into(),
            iteration: 1,
            max_iterations: 5,
        };
        let prompt = build_prompt(&args, &reviews.content(), &hint, "", "");
        assert!(prompt.contains("Claude Security Review of commit `abcdef1`"));
        assert!(prompt.contains("A bug"));
        assert!(prompt.contains("Not available: Claude Quality Review (no output found)"));
        for name in [
            "### Accepted",
            "### Not changed",
            "### Needs a human",
            "### Verification",
        ] {
            assert!(prompt.contains(name), "{name}");
        }
        assert!(!prompt.contains("Fixed Issues") && !prompt.contains("Ignored Issues"));
        assert_eq!(reviewed_commit("x-review-marker:commit:--output"), None);

        // Left over from another branch: not this PR's review
        reviews.drop_unrelated(|sha| {
            assert_eq!(sha, "abcdef1234567");
            false
        });
        assert!(reviews.content().is_empty());
        assert!(reviews.missing_note().contains("Claude Security Review"));
    }

    #[test]
    fn a_review_that_did_not_happen_is_not_feedback() {
        let dir = tempfile::tempdir().unwrap();
        let path = |k: &str| dir.path().join(k).to_string_lossy().into_owned();
        for (file, text) in [
            (
                "CLAUDE_SECURITY_REVIEW_PATH",
                "<!-- github-agents:no-review:unavailable -->\n",
            ),
            (
                "CLAUDE_QUALITY_REVIEW_PATH",
                "<!-- github-agents:no-review:failure -->\n",
            ),
            // What `pr-review --output-file` leaves behind when it fails
            ("OPENROUTER_REVIEW_PATH", ""),
        ] {
            std::fs::write(path(file), text).unwrap();
        }
        let reviews = collect_reviews(|k| Some(path(k)));
        assert!(reviews.content().is_empty());
        let note = reviews.missing_note();
        for expected in [
            "Claude Security Review (skipped: API unavailable)",
            "Claude Quality Review (review failed)",
            "OpenRouter Review (no output found)",
        ] {
            assert!(note.contains(expected), "{note}");
        }

        for (status, expected) in [
            ("rate_limited", "limit"),
            ("nothing_to_review", "no changes"),
            ("new_status", "no review was made"),
        ] {
            let text = format!("<!-- github-agents:no-review:{status} -->");
            assert!(no_review_reason(&text).unwrap().contains(expected));
        }
        // A review that quotes the marker is still a review
        assert_eq!(
            no_review_reason("## Issues\n<!-- github-agents:no-review:failure -->"),
            None
        );
    }

    #[test]
    fn redact_tool_payloads_strips_notebook_source_and_structured_result() {
        let stream = r#"{"type":"assistant","message":{"content":[{"type":"tool_use","name":"NotebookEdit","input":{"notebook_path":"a.ipynb","new_source":"cell-secret"}}]}}
{"type":"user","message":{"content":[]},"tool_use_result":{"file":{"content":"file-secret"}}}"#;
        let out = redact_tool_payloads(stream);
        assert!(out.contains("a.ipynb"));
        assert!(!out.contains("cell-secret"), "{out}");
        assert!(!out.contains("file-secret"), "{out}");
    }

    #[test]
    fn parse_paginated_array_merges_pages() {
        let json = r#"[{"id":1},{"id":2}]
[{"id":3}]"#;
        let all = parse_paginated_array(json).unwrap();
        assert_eq!(all.len(), 3);
        assert_eq!(all[2]["id"], 3);
        assert!(parse_paginated_array("").unwrap().is_empty());
        assert!(parse_paginated_array("[1,").is_err());
    }

    #[test]
    fn extract_agent_summary_fallback() {
        let output = "line 1\nline 2\nline 3\n";
        let summary = extract_agent_summary(output);
        assert!(summary.contains("line 1"));
    }
}
