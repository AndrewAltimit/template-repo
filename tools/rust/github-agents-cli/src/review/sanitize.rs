//! Content sanitization for PR review comments.
//!
//! Strips Unicode emojis that gh-validator rejects, replacing them with
//! ASCII equivalents where possible so the review can still be posted.

/// Unicode emoji ranges that gh-validator rejects.
///
/// Must stay in sync with `gh-validator::validation::comments::EMOJI_RANGES`.
const EMOJI_RANGES: &[(u32, u32)] = &[
    (0x1F000, 0x1FAFF), // Mahjong .. Symbols and Pictographs Extended-A
    (0x2600, 0x27BF),   // Misc Symbols, Dingbats (includes check marks)
    (0x2B05, 0x2B07),   // arrows
    (0x2B1B, 0x2B1C),   // large squares
    (0x2B50, 0x2B50),   // star
    (0x2B55, 0x2B55),   // circle
    (0x231A, 0x231B),   // watch, hourglass
    (0x2328, 0x2328),   // keyboard
    (0x23CF, 0x23CF),   // eject
    (0x23E9, 0x23F3),   // media controls, clocks
    (0x23F8, 0x23FA),   // media controls
    (0x25AA, 0x25AB),   // small squares
    (0x25B6, 0x25B6),   // play
    (0x25C0, 0x25C0),   // reverse
    (0x25FB, 0x25FE),   // medium squares
    (0x2934, 0x2935),   // curved arrows
    (0x3030, 0x3030),   // wavy dash
    (0x303D, 0x303D),   // part alternation mark
    (0x3297, 0x3297),   // circled ideograph congratulation
    (0x3299, 0x3299),   // circled ideograph secret
    (0x20E3, 0x20E3),   // combining enclosing keycap
    (0xFE0F, 0xFE0F),   // emoji presentation selector
    (0xE0000, 0xE007F), // tag characters (flag sequences, ASCII smuggling)
];

/// Invisible joiner codepoint that glues emoji sequences together.
///
/// Not in `EMOJI_RANGES` (and not rejected by gh-validator) but if we strip
/// the visible parts of a ZWJ sequence like `\u{1F468}\u{200D}\u{1F4BB}`
/// (man technologist) we'd leave an orphan invisible control in the output.
/// Strip it alongside the visible emoji for clean output.
const ZERO_WIDTH_JOINER: char = '\u{200D}';

fn is_emoji(ch: char) -> bool {
    if ch == ZERO_WIDTH_JOINER {
        return true;
    }
    let cp = ch as u32;
    EMOJI_RANGES
        .iter()
        .any(|(start, end)| cp >= *start && cp <= *end)
}

/// Replace a single emoji with an ASCII approximation.
///
/// Returns a short ASCII replacement that preserves intent for common
/// review glyphs (check/cross/warning). Unknown emojis become an empty
/// string so they simply disappear from the body.
fn replace_emoji(ch: char) -> &'static str {
    match ch {
        '\u{2705}' | '\u{2714}' | '\u{2611}' => "[OK]", // check marks
        '\u{274C}' | '\u{2716}' | '\u{2718}' => "[FAIL]", // crosses
        '\u{26A0}' => "[WARN]",                         // warning sign
        '\u{1F6A8}' => "[ALERT]",                       // rotating light
        '\u{1F4DD}' | '\u{1F4C4}' => "[NOTE]",          // memo / page
        '\u{1F50D}' | '\u{1F50E}' => "[SEARCH]",        // magnifier
        '\u{1F41B}' | '\u{1F41E}' => "[BUG]",           // bug
        '\u{1F389}' | '\u{1F38A}' => "[DONE]",          // party
        '\u{1F4A1}' => "[IDEA]",                        // light bulb
        '\u{1F527}' | '\u{1F528}' => "[FIX]",           // wrench / hammer
        '\u{1F6E1}' => "[SECURITY]",                    // shield
        _ => "",
    }
}

/// Strip Unicode emojis from review text.
///
/// Returns the sanitized text and the number of emoji characters replaced.
/// A non-zero count means the caller should retry posting.
pub fn strip_emojis(text: &str) -> (String, usize) {
    let mut out = String::with_capacity(text.len());
    let mut replaced = 0usize;
    for ch in text.chars() {
        if is_emoji(ch) {
            out.push_str(replace_emoji(ch));
            replaced += 1;
        } else {
            out.push(ch);
        }
    }
    (out, replaced)
}

/// Best-effort detection of a gh-validator rejection in stderr.
///
/// Used to decide whether a failed `gh pr comment` invocation is worth
/// retrying after sanitization. Matches the exact validator error prefix
/// so unrelated errors that happen to mention "emoji" (e.g. a dependency
/// complaining about emoji font parsing) don't trigger a pointless retry.
pub fn is_sanitizable_failure(stderr: &str) -> bool {
    stderr
        .to_ascii_lowercase()
        .contains("unicode emoji detected")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every range literal in a Rust source file, e.g. `(0x2600, 0x27BF)`.
    fn ranges_in(source: &str) -> Vec<(u32, u32)> {
        let hex = |s: &str| u32::from_str_radix(s, 16).unwrap();
        regex::Regex::new(r"\(0x([0-9A-F]+), 0x([0-9A-F]+)\)")
            .unwrap()
            .captures_iter(source)
            .map(|c| (hex(&c[1]), hex(&c[2])))
            .collect()
    }

    #[test]
    fn ranges_match_gh_validator() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../gh-validator/src/validation/comments.rs"
        );
        // Absent when this crate is built outside the repository
        if let Ok(source) = std::fs::read_to_string(path) {
            assert_eq!(ranges_in(&source), EMOJI_RANGES);
        }
    }

    #[test]
    fn strips_checkmark() {
        let (out, n) = strip_emojis("All good \u{2705} now");
        assert_eq!(n, 1);
        assert_eq!(out, "All good [OK] now");
    }

    #[test]
    fn strips_unknown_emoji_to_empty() {
        let (out, n) = strip_emojis("hello \u{1F600} world");
        assert_eq!(n, 1);
        assert_eq!(out, "hello  world");
    }

    #[test]
    fn leaves_plain_text_alone() {
        let (out, n) = strip_emojis("plain ASCII text");
        assert_eq!(n, 0);
        assert_eq!(out, "plain ASCII text");
    }

    #[test]
    fn detects_validator_failure() {
        assert!(is_sanitizable_failure(
            "ERROR: Unicode emoji detected: '\u{2705}' (U+2705)"
        ));
        assert!(!is_sanitizable_failure("network timeout"));
    }

    #[test]
    fn strips_zwj_sequence_cleanly() {
        // Man technologist: man + ZWJ + laptop. We don't have either visible
        // emoji mapped, so both become "", but the ZWJ must also be stripped
        // so no invisible orphan is left behind.
        let input = "author \u{1F468}\u{200D}\u{1F4BB} shipped it";
        let (out, n) = strip_emojis(input);
        assert_eq!(n, 3);
        assert_eq!(out, "author  shipped it");
    }

    #[test]
    fn strips_variation_selector() {
        // Warning sign with VS16 emoji presentation: U+26A0 U+FE0F.
        // U+26A0 maps to "[WARN]"; VS16 must be stripped too.
        let input = "heads up \u{26A0}\u{FE0F} here";
        let (out, n) = strip_emojis(input);
        assert_eq!(n, 2);
        assert_eq!(out, "heads up [WARN] here");
    }

    #[test]
    fn ignores_unrelated_emoji_mentions() {
        // Must not false-positive on errors that merely mention "emoji"
        // but aren't the gh-validator rejection we know how to recover from.
        assert!(!is_sanitizable_failure("custom emoji font missing"));
        assert!(!is_sanitizable_failure(
            "emoji parsing failed in dependency"
        ));
    }
}
