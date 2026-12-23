//! The agent's work summary: the format it is asked for, how it is read back,
//! and the PR comment and commit subject built from it.
//!
//! Everything here is pure, so the text posted to a PR is unit-tested.

use gh_validator::SecretMasker;

/// Summary template, shared by the first prompt and the retry prompt.
pub const SUMMARY_FORMAT: &str = "\
---AGENT-SUMMARY-START---
Read the <reviews> of commit `<sha>`.

### Accepted
1. <what changed, as a short imperative phrase>. <why the finding was right>

### Not changed
- <finding>: <why no change was made>

### Needs a human
- <question or decision>

### Verification
- <command run and its result, or \"not run\">
---AGENT-SUMMARY-END---
";

/// Rules that go with [`SUMMARY_FORMAT`].
pub const SUMMARY_RULES: &str = "\
The summary is posted on the PR as your reply to the reviewers, so write it as \
a response, not as another review.
- Open with one line naming the reviews you read and the commit they covered.
- `Accepted`: a numbered list of what you changed and why. Write \"None\" if you changed nothing.
- `Not changed`: every finding you did not act on, each with its reason. Write \"None\" if there are none.
- `Needs a human`: leave the whole section out unless a person has to decide something.
- `Verification`: only commands you actually ran, with their result. If you ran none, write \"not run\".
";

/// Headings of the section listing applied fixes: the current name and the
/// one used before the summary format changed.
const ACCEPTED_HEADINGS: [&str; 2] = ["accepted", "fixed issues"];

/// Longest model-written part of a commit subject.
const MAX_SUBJECT_TEXT: usize = 60;

/// Level and normalized name of a markdown heading line.
fn heading(line: &str) -> Option<(usize, String)> {
    let line = line.trim();
    let level = line.bytes().take_while(|b| *b == b'#').count();
    if !(1..=6).contains(&level) || !line[level..].starts_with([' ', '\t']) {
        return None;
    }
    let mut name = line[level..].trim_matches([' ', '\t', '#', '*', ':']);
    // "Accepted (2)"
    if name.ends_with(')')
        && let Some(open) = name.rfind('(')
    {
        name = name[..open].trim_matches([' ', '*', ':']);
    }
    Some((level, name.to_lowercase()))
}

/// Non-blank lines of every accepted-fixes section, one list per section.
/// Deeper headings (`#### 1. ...`) belong to the section they are in.
fn accepted_sections(summary: &str) -> Vec<Vec<&str>> {
    let mut sections: Vec<Vec<&str>> = Vec::new();
    let mut open_level = None;
    for line in summary.lines() {
        if let Some((level, name)) = heading(line)
            && open_level.is_none_or(|open| level <= open)
        {
            open_level = None;
            if ACCEPTED_HEADINGS.contains(&name.as_str()) {
                open_level = Some(level);
                sections.push(Vec::new());
            }
            continue;
        }
        if open_level.is_some()
            && !line.trim().is_empty()
            && let Some(section) = sections.last_mut()
        {
            section.push(line);
        }
    }
    sections
}

/// Text of a list item without its `-`, `*`, `+`, `1.`, `1)` or `#` prefix.
fn item_text(line: &str) -> &str {
    let line = line.trim().trim_start_matches('#').trim_start();
    if let Some(rest) = ["- ", "* ", "+ "].iter().find_map(|m| line.strip_prefix(m)) {
        return rest.trim();
    }
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    if digits > 0
        && let Some(rest) = line[digits..].strip_prefix(['.', ')'])
        && rest.starts_with(' ')
    {
        return rest.trim();
    }
    line
}

/// Whether an item says that the section is empty ("None", "(none)", "N/A",
/// "None - reason") rather than naming a fix ("None check added").
fn is_none_item(line: &str) -> bool {
    let text = item_text(line)
        .trim_matches(['*', '_', '(', ')', ' ', '.'])
        .to_lowercase();
    if text.is_empty() {
        return true;
    }
    let Some(rest) = ["none", "n/a", "nothing"]
        .iter()
        .find_map(|w| text.strip_prefix(w))
    else {
        return false;
    };
    let boundary = rest.trim_start().chars().next().is_none_or(|c| {
        // A hyphen only separates when spaced: "None-check" is a word.
        matches!(
            c,
            '.' | ',' | ';' | ':' | ')' | '(' | '\u{2013}' | '\u{2014}'
        ) || (c == '-' && rest.starts_with(' '))
    });
    boundary
        || [
            " of the ",
            " needed",
            " required",
            " to ",
            " was ",
            " were ",
        ]
        .iter()
        .any(|w| format!("{rest} ").starts_with(w))
}

/// Whether the summary claims that fixes were applied: a non-empty `Accepted`
/// (or, from older prompts, `Fixed Issues`) section.
pub fn claims_fixes(summary: &str) -> bool {
    accepted_sections(summary)
        .iter()
        .any(|s| s.first().is_some_and(|first| !is_none_item(first)))
}

/// Commit subject for a review-fix commit: the first accepted item when it can
/// be used safely, otherwise a fixed message.
///
/// The text comes from a model and is pushed without passing through the `gh`
/// wrapper, so it is used only if `masker` is available and finds no secret.
pub fn commit_subject(summary: &str, iteration: u32, masker: Option<&SecretMasker>) -> String {
    accepted_sections(summary)
        .iter()
        .find_map(|s| s.first().filter(|first| !is_none_item(first)))
        .filter(|item| masker.is_some_and(|m| !m.contains_secret(item)))
        .and_then(|item| subject_text(item_text(item)))
        .map(|text| format!("fix: {text} (review iteration {iteration})"))
        .unwrap_or_else(|| format!("fix: address AI review feedback (iteration {iteration})"))
}

/// Reduce model text to one bounded line of plain characters. Everything with
/// a meaning to git, GitHub (`@name`, `#1`, `[skip ci]`), Markdown or a shell
/// is dropped. Returns None if too little is left to describe a change.
fn subject_text(item: &str) -> Option<String> {
    // Dropping letters would garble the words, so give up instead.
    if item.chars().any(|c| !c.is_ascii() && c.is_alphabetic()) {
        return None;
    }
    let words: Vec<String> = item
        .split_whitespace()
        // URLs and GH-12 can close an issue just as #12 can.
        .filter(|w| !w.contains("://") && !w.to_ascii_lowercase().contains("gh-"))
        .map(|w| {
            w.chars()
                .filter(|c| c.is_ascii_alphanumeric() || ".,:/_-+=%()".contains(*c))
                .collect::<String>()
        })
        .filter(|w| w.contains(|c: char| c.is_ascii_alphanumeric()))
        .collect();

    // First sentence, without a "fix:" prefix of its own.
    let mut text = String::new();
    for word in &words {
        if text.is_empty() && matches!(word.to_ascii_lowercase().as_str(), "fix:" | "fixed:") {
            continue;
        }
        if !text.is_empty() {
            if text.len() + 1 + word.len() > MAX_SUBJECT_TEXT {
                break;
            }
            text.push(' ');
        }
        text.push_str(word);
        if word.ends_with('.') {
            break;
        }
    }
    let text = text.trim_matches(['.', ',', ':', '-', ' ']);
    (text.len() <= MAX_SUBJECT_TEXT && text.len() >= 10 && text.contains(' '))
        .then(|| text.to_string())
}

/// What a run produced, as far as the PR comment is concerned.
pub enum Outcome<'a> {
    /// Changes were committed as this (short) SHA. Posted before the push.
    Committed(&'a str),
    /// No file changed.
    NoChanges,
    /// The Claude CLI is not installed, so nothing was evaluated. Formatter
    /// changes may still have been committed as this SHA.
    AgentMissing(Option<&'a str>),
}

/// Body of the PR comment for one review-response run.
pub fn decision_comment(iteration: u32, outcome: &Outcome, summary: &str) -> String {
    let headline = match outcome {
        Outcome::Committed(sha) => format!("## Review feedback addressed in {sha}"),
        Outcome::NoChanges => "## Review feedback: no changes made".to_string(),
        Outcome::AgentMissing(_) => "## Review feedback: not evaluated".to_string(),
    };
    // pr-monitor takes a plain `review-fix` comment as the answer to a review,
    // and each one uses up an iteration. A run that did nothing is neither; one
    // that commits must count, so that the loop stays bounded.
    let kind = match outcome {
        Outcome::AgentMissing(None) => "review-fix-not-run",
        _ => "review-fix",
    };
    let text = match (outcome, summary.trim()) {
        (Outcome::AgentMissing(sha), _) => {
            let formatted = sha
                .map(|s| format!(" Commit `{s}` contains formatter changes only."))
                .unwrap_or_default();
            format!("The Claude CLI was not found on the runner.{formatted}")
        },
        (_, "") => "The agent produced no summary.".to_string(),
        (Outcome::NoChanges, s) if claims_fixes(s) => format!(
            "> **Warning:** The summary below claims fixes were applied, but no \
             files were actually modified. These claimed fixes were NOT committed.\n\n{s}"
        ),
        (_, s) => s.to_string(),
    };
    format!(
        "{headline}\n\
         <!-- agent-metadata:type={kind}:iteration={iteration} -->\n\n\
         {text}\n\n---\n\
         *Automated response to the AI reviews, iteration {iteration}.*"
    )
}

/// Body of the comment for a run that claimed fixes twice without changing a
/// file, with a pointer to the stream-json log artifact.
pub fn hallucination_comment(iteration: u32, summary: &str, stream_log: Option<&str>) -> String {
    let log_note = stream_log
        .map(|p| {
            format!(
                "\n\n**Stream log:** `{p}`  \n\
                 _Uploaded as the `review-agent-claude-logs` workflow artifact._"
            )
        })
        .unwrap_or_default();
    format!(
        "## Review feedback: no changes made\n\
         <!-- agent-metadata:type=review-fix-hallucination:iteration={iteration} -->\n\n\
         > **Warning:** The summary below claims fixes were applied, but `git diff` \
         stayed empty, both on the first attempt and on a retry that showed the agent \
         the prior iteration's diff. The claimed fixes were either never written (no \
         `Edit` / `Write` / `MultiEdit` / `NotebookEdit` calls) or were no-op edits. \
         Nothing was committed.{log_note}\n\n\
         {summary}\n\n---\n\
         *Automated response to the AI reviews, iteration {iteration}.*"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const SUMMARY: &str = "Read the Claude Security Review of commit `abc1234`.\n\n\
        ### Accepted\n1. Bound the retry loop in `push()`. It could spin forever.\n\
        2. Mask the token.\n\n\
        ### Not changed\n- Rename `x`: style only.\n\n\
        ### Verification\n- not run";

    fn masker() -> SecretMasker {
        SecretMasker::from_env(&gh_validator::Config::default(), [])
    }

    fn subject(item: &str) -> String {
        commit_subject(&format!("### Accepted\n1. {item}"), 2, Some(&masker()))
    }

    const GENERIC: &str = "fix: address AI review feedback (iteration 2)";

    #[test]
    fn claims_fixes_accepts_both_section_names() {
        assert!(claims_fixes(SUMMARY));
        for heading in [
            "### Accepted",
            "## accepted",
            "### Accepted:",
            "### **Accepted**",
            "### Accepted (2)",
            "### Fixed Issues",
            "## fixed issues",
        ] {
            assert!(claims_fixes(&format!("{heading}\n- a bug")), "{heading}");
            assert!(!claims_fixes(&format!("{heading}\n- None")), "{heading}");
        }
        assert!(!claims_fixes("### Not changed\n- a bug"));
        assert!(!claims_fixes("### Accepted risks\n- a bug"));
        assert!(claims_fixes("### Accepted\n#### 1. Guard the index\nWhy."));
    }

    #[test]
    fn claims_fixes_empty_section_before_next_heading() {
        assert!(!claims_fixes("### Accepted\n### Not changed\n- x"));
        assert!(!claims_fixes("### Fixed Issues\n\n### Ignored Issues\n- x"));
    }

    #[test]
    fn claims_fixes_none_variants() {
        for none in [
            "(none)",
            "- (none)",
            "None",
            "- None.",
            "1. None",
            "* N/A",
            "- **None**",
            "- None: all findings were already fixed",
            "- None - already fixed in prior iteration",
            "- (none -- no review feedback was generated)",
            "- (none \u{2014} no review feedback was generated)",
            "None of the findings needed a change",
            "None\n\nEverything was already fixed.",
        ] {
            let s = format!("### Accepted\n{none}\n\n### Not changed\n- x");
            assert!(!claims_fixes(&s), "{none}");
        }
        for real in ["- None check added to `parse`", "- None-check added"] {
            assert!(claims_fixes(&format!("### Accepted\n{real}")), "{real}");
        }
    }

    #[test]
    fn commit_subject_uses_first_accepted_item() {
        assert_eq!(
            commit_subject(SUMMARY, 3, Some(&masker())),
            "fix: Bound the retry loop in push() (review iteration 3)"
        );
    }

    #[test]
    fn commit_subject_drops_active_text() {
        assert_eq!(
            subject("Guard index @someone [skip ci] closes #12 $(rm) `x` <!-- a -->"),
            "fix: Guard index someone skip ci closes 12 (rm) x a (review iteration 2)"
        );
        assert_eq!(
            subject("Close the file handle, fixes GH-12 https://github.com/a/b/issues/1"),
            "fix: Close the file handle, fixes (review iteration 2)"
        );
    }

    #[test]
    fn commit_subject_is_one_bounded_line() {
        let s = subject(&"word ".repeat(200));
        assert!(s.len() <= MAX_SUBJECT_TEXT + 30, "{s}");
        assert!(!s.contains('\n'));
        assert_eq!(subject(&"x".repeat(500)), GENERIC);
        assert_eq!(
            subject("Bound the loop\rCo-Authored-By: someone"),
            "fix: Bound the loop Co-Authored-By: someone (review iteration 2)"
        );
    }

    #[test]
    fn commit_subject_falls_back_to_generic_message() {
        for item in ["None", "ok", "```", "pr\u{fc}fe die Grenzen genau", ""] {
            assert_eq!(subject(item), GENERIC, "{item:?}");
        }
        assert_eq!(commit_subject("no sections", 2, Some(&masker())), GENERIC);
        // Fail closed: no masker, or a secret in the item.
        assert_eq!(commit_subject(SUMMARY, 2, None), GENERIC);
        let token = format!("ghp_{}", "a1B2".repeat(9));
        assert_eq!(
            subject(&format!("Remove the leaked {token} value")),
            GENERIC
        );
    }

    #[test]
    fn committed_comment_reads_as_a_response() {
        let body = decision_comment(2, &Outcome::Committed("abc1234"), SUMMARY);
        assert!(body.starts_with(
            "## Review feedback addressed in abc1234\n\
             <!-- agent-metadata:type=review-fix:iteration=2 -->\n\n\
             Read the Claude Security Review of commit `abc1234`.\n\n### Accepted\n1. "
        ));
        assert!(body.ends_with("iteration 2.*"), "{body}");
        // Posted before the push, so it must not talk about pushing.
        for absent in ["**Status:**", "pushing", "pushed", "Warning"] {
            assert!(!body.contains(absent), "{absent}: {body}");
        }
    }

    #[test]
    fn no_change_comments() {
        let marker = "<!-- agent-metadata:type=review-fix:iteration=1 -->";
        let clean = "### Accepted\nNone\n\n### Not changed\n- x: already fixed";
        let body = decision_comment(1, &Outcome::NoChanges, clean);
        assert!(body.starts_with("## Review feedback: no changes made\n"));
        assert!(body.contains(marker) && !body.contains("Warning"), "{body}");

        let claimed = decision_comment(1, &Outcome::NoChanges, SUMMARY);
        assert!(claimed.contains("NOT committed"), "{claimed}");

        let empty = decision_comment(1, &Outcome::NoChanges, "");
        assert!(empty.contains("produced no summary"), "{empty}");

        let missing = decision_comment(1, &Outcome::AgentMissing(None), "");
        assert!(missing.starts_with("## Review feedback: not evaluated\n"));
        assert!(missing.contains("type=review-fix-not-run:iteration=1 "));
        let formatted = decision_comment(1, &Outcome::AgentMissing(Some("abc1234")), "");
        assert!(formatted.contains("`abc1234` contains formatter changes only"));
        assert!(formatted.contains(marker), "{formatted}");
    }

    #[test]
    fn hallucination_comment_keeps_its_marker() {
        let body = hallucination_comment(2, SUMMARY, Some("/tmp/a.jsonl"));
        assert!(body.starts_with("## Review feedback: no changes made\n"));
        assert!(body.contains("<!-- agent-metadata:type=review-fix-hallucination:iteration=2 -->"));
        assert!(body.contains("`/tmp/a.jsonl`"));
    }

    #[test]
    fn prompt_template_parses_with_the_detector() {
        assert_eq!(accepted_sections(SUMMARY_FORMAT).len(), 1);
    }
}
