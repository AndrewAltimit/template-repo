//! GitHub-compatible heading anchor generation.
//!
//! Mirrors the [`github-slugger`](https://github.com/Flet/github-slugger)
//! algorithm GitHub uses when rendering markdown.

use std::collections::HashMap;
use std::sync::OnceLock;

use regex::Regex;

/// Convert heading text to a GitHub anchor ID (without duplicate suffixes).
///
/// 1. Lowercase.
/// 2. Drop everything except Unicode word characters, `-` and spaces. Line
///    breaks are dropped too, while invisible characters that are part of an
///    emoji sequence (U+FE0F, U+200D) are word characters and stay.
/// 3. Turn each space into a hyphen.
///
/// The text is not trimmed: `# Tool ![badge](b.svg)` has the text `"Tool "`
/// and becomes `"tool-"`.
///
/// Consecutive hyphens are NOT collapsed: `"Audio & Animation"` becomes
/// `"audio--animation"` because removing `&` leaves two spaces.
pub fn github_slugify(heading: &str) -> String {
    static DROPPED: OnceLock<Regex> = OnceLock::new();
    DROPPED
        .get_or_init(|| Regex::new(r"[^\w\- ]").expect("valid regex"))
        .replace_all(&heading.to_lowercase(), "")
        .replace(' ', "-")
}

/// Stateful slugger that disambiguates duplicate headings in one document.
///
/// Matches github-slugger: the first `Foo` is `foo`, the second `foo-1`, and
/// a later natural `Foo 1` heading (which would also be `foo-1`) becomes
/// `foo-1-1`.
#[derive(Debug, Default)]
pub struct Slugger {
    occurrences: HashMap<String, usize>,
}

impl Slugger {
    /// Create an empty slugger.
    pub fn new() -> Self {
        Self::default()
    }

    /// Return the unique anchor for the next heading with the given text.
    pub fn slug(&mut self, heading: &str) -> String {
        let base = github_slugify(heading);
        let mut slug = base.clone();
        while self.occurrences.contains_key(&slug) {
            let count = self.occurrences.entry(base.clone()).or_insert(0);
            *count += 1;
            slug = format!("{base}-{count}");
        }
        self.occurrences.insert(slug.clone(), 0);
        slug
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugify_matches_github() {
        let cases = [
            ("Introduction", "introduction"),
            (
                "1. Introduction and Methodology",
                "1-introduction-and-methodology",
            ),
            (
                "The Current Technological Landscape (2025)",
                "the-current-technological-landscape-2025",
            ),
            ("Second-Order Effects", "second-order-effects"),
            (
                "What Would Change This Assessment?",
                "what-would-change-this-assessment",
            ),
            (
                "The Insider Threat 2.0: Stasi-in-a-Box",
                "the-insider-threat-20-stasi-in-a-box",
            ),
            ("Audio & Animation Pipeline", "audio--animation-pipeline"),
            ("Monitoring & Alerts", "monitoring--alerts"),
            (
                "Phase 2: First Backend - VRChat OSC",
                "phase-2-first-backend---vrchat-osc",
            ),
            ("snake_case_name", "snake_case_name"),
            ("Caf\u{e9} Men\u{fc}", "caf\u{e9}-men\u{fc}"),
            ("\u{1F680} Launch", "-launch"),
            ("C++ / Rust", "c--rust"),
            // Taken from anchors GitHub generated for public READMEs.
            ("Important Notices ", "important-notices-"),
            ("\u{2764}\u{FE0F} Sponsor", "\u{FE0F}-sponsor"),
            (
                "Code Mode \u{1F468}\u{1F3FD}\u{200D}\u{1F4BB}",
                "code-mode-\u{200D}",
            ),
            ("\n  Ventoy\n", "--ventoy"),
        ];
        for (input, expected) in cases {
            assert_eq!(github_slugify(input), expected, "input: {input}");
        }
    }

    #[test]
    fn slugger_suffixes_duplicates() {
        let mut s = Slugger::new();
        assert_eq!(s.slug("Details"), "details");
        assert_eq!(s.slug("Details"), "details-1");
        assert_eq!(s.slug("Details"), "details-2");
    }

    #[test]
    fn slugger_resolves_natural_collisions() {
        let mut s = Slugger::new();
        assert_eq!(s.slug("Foo"), "foo");
        assert_eq!(s.slug("Foo"), "foo-1");
        assert_eq!(s.slug("Foo 1"), "foo-1-1");
        // And the other order.
        let mut s = Slugger::new();
        assert_eq!(s.slug("Foo 1"), "foo-1");
        assert_eq!(s.slug("Foo"), "foo");
        assert_eq!(s.slug("Foo"), "foo-2");
    }
}
