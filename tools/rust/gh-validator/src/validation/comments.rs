//! Content checks for text posted to GitHub.
//!
//! - **Unicode emoji** are rejected: repository policy is ASCII-only
//!   comments (GitHub `:shortcodes:` are fine). Detection covers the emoji
//!   blocks, emoji-presentation selectors, keycaps, and Unicode *tag*
//!   characters (also used for invisible "ASCII smuggling" of instructions).
//! - **Escaped emoji** (`\ud83d\ude00`, `\u{1F600}`) are rejected in raw
//!   API payloads, where JSON/GraphQL would decode them server-side.
//! - **Reaction images passed inline** (`--body '![Reaction](...)'`) are
//!   rejected: shells mangle `!` so these must go through `--body-file`.
//! - **@mentions** of anyone but the allow-listed maintainer are neutralized
//!   by wrapping them in backticks, or in `<code>` tags where backticks would
//!   not work (no notification is sent). Code spans, fenced code blocks,
//!   e-mail addresses, and URLs are left alone.

use crate::validation::markdown::{Blocks, LineKind, is_table_delimiter, split_lines};
use regex::Regex;
use std::sync::LazyLock;

/// Code points (inclusive ranges) treated as emoji.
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

/// Handles that may be @mentioned when no config overrides the list.
pub const DEFAULT_ALLOWED_MENTIONS: &[&str] = &["AndrewAltimit"];

static REACTION_IMAGE_PATTERNS: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    [
        r"(?i)\\?!\[[^\]]*\]\([^)]*reaction[^)]*\)",
        r"(?i)\\?!\[[^\]]*\]\([^)]*githubusercontent\.com/AndrewAltimit/Media[^)]*\)",
        r"(?i)\\?!\[Reaction\]",
    ]
    .iter()
    .map(|p| Regex::new(p).expect("static regex"))
    .collect()
});

/// Whether a code point is treated as an emoji.
pub fn is_emoji(c: char) -> bool {
    let cp = c as u32;
    EMOJI_RANGES.iter().any(|&(lo, hi)| (lo..=hi).contains(&cp))
}

/// First emoji in `text`, if any.
pub fn find_emoji(text: &str) -> Option<char> {
    text.chars().find(|&c| is_emoji(c))
}

/// First emoji in any argument.
pub fn find_emoji_in_args(args: &[String]) -> Option<char> {
    args.iter().find_map(|a| find_emoji(a))
}

/// First emoji written as an escape sequence: `\uXXXX` (with UTF-16
/// surrogate pairs, as in JSON) or `\u{XXXXX}` (GraphQL / JS style).
pub fn find_escaped_emoji(text: &str) -> Option<char> {
    let bytes = text.as_bytes();
    let mut i = 0;
    let mut pending_high: Option<u32> = None;
    while i + 1 < bytes.len() {
        if bytes[i] != b'\\' || bytes[i + 1] != b'u' {
            i += 1;
            pending_high = None;
            continue;
        }
        let start = i + 2;
        let (cp, next) = if bytes.get(start) == Some(&b'{') {
            let Some(end) = text[start + 1..].find('}') else {
                break;
            };
            let hex = &text[start + 1..start + 1 + end];
            (u32::from_str_radix(hex, 16).ok(), start + 2 + end)
        } else {
            let hex = text.get(start..start + 4).unwrap_or("");
            (
                (hex.len() == 4)
                    .then(|| u32::from_str_radix(hex, 16).ok())
                    .flatten(),
                start + 4,
            )
        };
        i = next.max(i + 2);
        let Some(cp) = cp else {
            pending_high = None;
            continue;
        };
        let cp = match (pending_high.take(), cp) {
            (_, 0xD800..=0xDBFF) => {
                pending_high = Some(cp);
                continue;
            },
            (Some(hi), 0xDC00..=0xDFFF) => 0x10000 + ((hi - 0xD800) << 10) + (cp - 0xDC00),
            (_, cp) => cp,
        };
        if let Some(c) = char::from_u32(cp)
            && is_emoji(c)
        {
            return Some(c);
        }
    }
    None
}

/// Whether text contains a markdown reaction image.
pub fn has_reaction_image(text: &str) -> bool {
    REACTION_IMAGE_PATTERNS.iter().any(|r| r.is_match(text))
}

/// Turn @mentions of non-allowed handles into code so GitHub sends no
/// notification.
///
/// Returns the new text and the neutralized mentions (empty if unchanged).
pub fn neutralize_mentions(text: &str, allowed: &[String]) -> (String, Vec<String>) {
    let mut out = String::with_capacity(text.len());
    let mut found = Vec::new();
    let mut blocks = Blocks::new();
    // The paragraph has a backtick that may pair up with a later one.
    let mut open_tick = false;

    let mut lines = split_lines(text).peekable();
    while let Some(line) = lines.next() {
        match blocks.next(line) {
            LineKind::Code => {
                open_tick = false;
                out.push_str(line);
            },
            LineKind::Html => {
                open_tick = false;
                neutralize_line(line, allowed, true, &mut out, &mut found);
            },
            LineKind::Text { continues } => {
                open_tick &= continues;
                // A `|` separates table cells even between backticks.
                let header = lines.peek().is_some_and(|next| {
                    is_table_delimiter(next.trim_start_matches(['>', ' ', '\t']).trim_end())
                });
                open_tick |= (header || blocks.in_table()) && ticks_across_cells(line, allowed);
                open_tick |= neutralize_line(line, allowed, open_tick, &mut out, &mut found);
            },
        }
    }
    (out, found)
}

/// Neutralize the mentions of one line. With `no_spans`, backticks do not
/// say what is code: in raw HTML, or after an unpaired backtick in the same
/// paragraph. Returns whether that is the case for the next line.
fn neutralize_line(
    line: &str,
    allowed: &[String],
    no_spans: bool,
    out: &mut String,
    found: &mut Vec<String>,
) -> bool {
    let chars: Vec<(usize, char)> = line.char_indices().collect();
    let mut k = 0;
    let mut copied_to = 0;
    let mut open_tick = false;
    while k < chars.len() {
        let (pos, c) = chars[k];
        // A backslash-escaped backtick does not open a code span.
        if c == '\\' && matches!(chars.get(k + 1), Some((_, '`' | '\\'))) {
            k += 2;
            continue;
        }
        // `\@` is a plain `@`. The backslash has to go with the mention, or
        // it would escape what is put in front of it.
        let start = pos;
        let (at, pos, c) = match (c, chars.get(k + 1)) {
            ('\\', Some(&(pos, '@'))) => (k + 1, pos, '@'),
            _ => (k, pos, c),
        };
        // Skip inline code spans: a run of N backticks up to the next run
        // of exactly N backticks.
        if c == '`' && !no_spans && !open_tick && in_inline_html(&line[..pos]) {
            open_tick = true;
        }
        if c == '`' && !no_spans && !open_tick {
            let run = tick_run(&chars[k..]);
            let mut j = k + run;
            let mut closed = None;
            while j < chars.len() {
                if chars[j].1 == '`' {
                    let r = tick_run(&chars[j..]);
                    if r == run {
                        closed = Some(j + r);
                        break;
                    }
                    j += r;
                } else {
                    j += 1;
                }
            }
            open_tick |= closed.is_none();
            k = closed.unwrap_or(k + run);
            continue;
        }
        // Text directly after a neutralized mention starts anew.
        let after_code = start > 0 && start == copied_to;
        if c == '@' && (after_code || mention_boundary(&line[..pos])) {
            let end = mention_end(&chars, at + 1);
            if end > at + 1 {
                let handle_end = chars.get(end).map_or(line.len(), |(p, _)| *p);
                let mention = &line[pos..handle_end];
                let (before, after) = (&line[..start], &line[handle_end..]);
                let user = mention[1..].split('/').next().unwrap_or("");
                let in_tags = before.ends_with("<code>") && after.starts_with("</code>");
                if !in_tags && !allowed.iter().any(|a| a.eq_ignore_ascii_case(user)) {
                    // Backticks next to another backtick would pair up with
                    // that one and leave the mention live.
                    let tags = after_code
                        || no_spans
                        || open_tick
                        || before.ends_with('`')
                        || after.starts_with('`');
                    let (open, close) = if tags {
                        ("<code>", "</code>")
                    } else {
                        ("`", "`")
                    };
                    out.push_str(&line[copied_to..start]);
                    out.push_str(open);
                    out.push_str(mention);
                    out.push_str(close);
                    copied_to = handle_end;
                    found.push(mention.to_string());
                }
                k = end;
                continue;
            }
        }
        k = at + 1;
    }
    out.push_str(&line[copied_to..]);
    open_tick || in_inline_html(line)
}

/// Whether a table row has a cell with an unpaired backtick.
fn ticks_across_cells(line: &str, allowed: &[String]) -> bool {
    line.split('|')
        .any(|cell| neutralize_line(cell, allowed, false, &mut String::new(), &mut Vec::new()))
}

/// Whether a backtick after `before` may be part of an HTML tag or comment,
/// where it opens no code span.
fn in_inline_html(before: &str) -> bool {
    before.match_indices('<').any(|(pos, _)| {
        let rest = &before[pos + 1..];
        match rest.chars().next() {
            Some('!' | '?') => true,
            Some(c) if c == '/' || c.is_ascii_alphabetic() => match rest.split_once('>') {
                Some((tag, _)) => tag.contains(['"', '\'']),
                None => true,
            },
            _ => false,
        }
    })
}

fn tick_run(chars: &[(usize, char)]) -> usize {
    chars.iter().take_while(|(_, c)| *c == '`').count()
}

/// Whether an `@` after `before` can start a mention. GitHub links one after
/// any character outside `[A-Za-z0-9_]` (including CJK and accented letters).
/// Left alone: `/@` (paths such as `some/@scope`), and an `@` inside a URL.
fn mention_boundary(before: &str) -> bool {
    match before.chars().next_back() {
        None => true,
        Some(c) if c.is_ascii_alphanumeric() || "_@/".contains(c) => false,
        Some('.' | '-' | '+' | '=') => {
            let token = before.rsplit(char::is_whitespace).next().unwrap_or("");
            !token.contains("://")
        },
        Some(_) => true,
    }
}

/// End (exclusive char index) of `user` or `org/team` starting at `start`.
fn mention_end(chars: &[(usize, char)], start: usize) -> usize {
    let is_handle = |c: char| c.is_ascii_alphanumeric() || c == '-';
    let mut j = start;
    if !chars.get(j).is_some_and(|(_, c)| c.is_ascii_alphanumeric()) {
        return start;
    }
    while j < chars.len() && is_handle(chars[j].1) && j - start < 39 {
        j += 1;
    }
    // Trailing hyphens are not part of a handle.
    while j > start && chars[j - 1].1 == '-' {
        j -= 1;
    }
    // Team mention: @org/team
    if chars.get(j).is_some_and(|(_, c)| *c == '/') {
        let mut t = j + 1;
        while t < chars.len()
            && (chars[t].1.is_ascii_alphanumeric() || matches!(chars[t].1, '-' | '_' | '.'))
        {
            t += 1;
        }
        if t > j + 1 {
            j = t;
        }
    }
    j
}

#[cfg(test)]
mod tests {
    use super::*;

    fn allowed() -> Vec<String> {
        DEFAULT_ALLOWED_MENTIONS
            .iter()
            .map(|s| s.to_string())
            .collect()
    }

    #[test]
    fn emoji_ranges() {
        for c in [
            '\u{1F600}',
            '\u{1F300}',
            '\u{1F680}',
            '\u{1F916}',
            '\u{2600}',
            '\u{2705}',
            '\u{2714}',
            '\u{2B50}',
            '\u{23F3}',
            '\u{1F7E2}',
            '\u{1FA77}',
            '\u{1F1FA}',
            '\u{FE0F}',
            '\u{E0041}',
            '\u{1F004}',
        ] {
            assert!(is_emoji(c), "U+{:04X}", c as u32);
        }
        for c in [
            'a', '-', '>', '\u{2192}', '\u{00E9}', '\u{4E2D}', '\u{2014}', '\u{00A9}',
        ] {
            assert!(!is_emoji(c), "U+{:04X}", c as u32);
        }
    }

    #[test]
    fn emoji_in_args_and_text() {
        let args: Vec<String> = ["pr", "comment", "--body", "Hello \u{1F600}"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(find_emoji_in_args(&args), Some('\u{1F600}'));
        assert!(find_emoji("Check :white_check_mark: -> done").is_none());
        assert!(find_emoji("## Summary\n\n\u{1F916} Generated with Claude Code\n").is_some());
    }

    #[test]
    fn escaped_emoji() {
        assert_eq!(
            find_escaped_emoji(r#"{"body":"hi \ud83d\ude00"}"#),
            Some('\u{1F600}')
        );
        assert_eq!(
            find_escaped_emoji(r#"{"body":"\ud83e\udd16"}"#),
            Some('\u{1F916}')
        );
        assert_eq!(find_escaped_emoji(r"body: \u{2705}"), Some('\u{2705}'));
        assert_eq!(find_escaped_emoji(r#"{"a":"\u00e9\u2192\n"}"#), None);
        assert_eq!(find_escaped_emoji(r"\u12"), None);
        assert_eq!(find_escaped_emoji(r"\u{zz} \u"), None);
        assert_eq!(find_escaped_emoji("\\u{1F600"), None);
    }

    #[test]
    fn reaction_images() {
        assert!(has_reaction_image(
            "![Reaction](https://raw.githubusercontent.com/AndrewAltimit/Media/refs/heads/main/reaction/x.webp)"
        ));
        assert!(has_reaction_image(
            r"\![Reaction](https://example.com/a.png)"
        ));
        assert!(!has_reaction_image("![diagram](https://example.com/a.png)"));
        assert!(!has_reaction_image("plain text"));
    }

    fn neutral(text: &str) -> (String, Vec<String>) {
        neutralize_mentions(text, &allowed())
    }

    #[test]
    fn mentions_are_neutralized() {
        let (t, f) = neutral("Thanks @octocat and @some-org/team!");
        assert_eq!(t, "Thanks `@octocat` and `@some-org/team`!");
        assert_eq!(f, vec!["@octocat", "@some-org/team"]);

        let (t, _) = neutral("@octocat: see (cc @hubot)");
        assert_eq!(t, "`@octocat`: see (cc `@hubot`)");
    }

    #[test]
    fn allowed_mentions_kept() {
        let (t, f) = neutral("cc @AndrewAltimit and @andrewaltimit");
        assert_eq!(t, "cc @AndrewAltimit and @andrewaltimit");
        assert!(f.is_empty());
    }

    #[test]
    fn non_mentions_untouched() {
        for text in [
            "mail me at user@example.com",
            "see https://medium.com/@author/post",
            "npm i some/@scope",
            "already `@octocat` quoted",
            "``code with `@x` inside``",
            "https://example.com/?user=@name",
            "a lone @ sign",
            "@-dash",
        ] {
            let (t, f) = neutral(text);
            assert_eq!(t, text);
            assert!(f.is_empty(), "{text}");
        }
    }

    #[test]
    fn fenced_code_is_untouched() {
        let text =
            "Before @one\n```python\n@decorator\ndef f(): pass\n```\nAfter @two\n~~~\n@x\n~~~\n";
        let (t, f) = neutral(text);
        assert_eq!(
            t,
            "Before `@one`\n```python\n@decorator\ndef f(): pass\n```\nAfter `@two`\n~~~\n@x\n~~~\n"
        );
        assert_eq!(f, vec!["@one", "@two"]);
    }

    #[test]
    fn code_look_alikes_do_not_hide_mentions() {
        for (text, want) in [
            // One-line code span that starts like a fence.
            ("```x``` cc @one\n@two", "```x``` cc `@one`\n`@two`"),
            // Escaped backticks are literal text.
            (r"\`@one\`", r"\`<code>@one</code>\`"),
            (r"\\`@one`", r"\\`@one`"),
            ("open `@one", "open `<code>@one</code>"),
            // An unpaired backtick would pair up with an added one.
            ("don`t ping @one", "don`t ping <code>@one</code>"),
            ("a ` b\n@one\n\n@two", "a ` b\n<code>@one</code>\n\n`@two`"),
            ("`a\nb` @one `c`", "`a\nb` <code>@one</code> `c`"),
            ("`a`@one", "`a`<code>@one</code>"),
            (r"see \@one", "see `@one`"),
            (r"`a`\@one", "`a`<code>@one</code>"),
            ("@one@two", "`@one`<code>@two</code>"),
            // Backticks mean nothing in raw HTML.
            ("<!--`-->@one`", "<!--`--><code>@one</code>`"),
            ("a <b x=\n'`'> @one`", "a <b x=\n'`'> <code>@one</code>`"),
            ("Vec<T> and `@one`", "Vec<T> and `@one`"),
            // The pipe ends the cell, and with it the code span.
            ("a|b\n-|-\n`@one|`", "a|b\n-|-\n`<code>@one</code>|`"),
            (
                "`@one|`\n-|-\n`@x`|b",
                "`<code>@one</code>|`\n-|-\n`<code>@x</code>`|b",
            ),
            ("a|b\n-|-\n`@x`|b", "a|b\n-|-\n`@x`|b"),
            (
                "<div>\n`@one`</div>\n\n@two",
                "<div>\n`<code>@one</code>`</div>\n\n`@two`",
            ),
            ("<p>\n<code>@one</code>", "<p>\n<code>@one</code>"),
            // No code span: GitHub still notifies.
            ("-@one .@two by=@three", "-`@one` .`@two` by=`@three`"),
            ("\u{4F60}\u{597D}@one", "\u{4F60}\u{597D}`@one`"),
        ] {
            assert_eq!(neutral(text).0, want, "{text}");
        }
        // "```python" inside a fence does not close it.
        let text = "```\n```python\n@x\n```\n";
        assert_eq!(neutral(text).0, text);
    }

    #[test]
    fn fence_look_alikes_do_not_hide_mentions() {
        for text in [
            // Indented code, not a fence.
            "text\n\n    ```\n@victim ping\n",
            "text\n    ```\n@victim ping\n",
            // The fence ends with its list item or quote.
            "- item\n  ```\n  code\n\n@victim after list\n",
            "1. item\n\n   ```\n   code\n\n@victim after list\n",
            "> ```\n> code\n@victim after quote\n",
            // HTML block: the fence is plain text.
            "<details>\n```\n@victim\n",
            "```\r```\r@victim\n",
        ] {
            let (out, found) = neutral(text);
            assert_eq!(found, ["@victim"], "{text:?} -> {out:?}");
        }
        for text in [
            "- item\n  ```\n  @deco\n  ```\n",
            "1. item\n\n   ~~~\n   @deco\n\n   @deco\n   ~~~\n",
            "> ```\n> @deco\n> ```\n",
        ] {
            assert_eq!(neutral(text).0, text);
        }
    }

    #[test]
    fn mention_handles_unicode_neighbours() {
        let (t, _) = neutral("\u{00E9}t\u{00E9} @octocat \u{2192} ok");
        assert_eq!(t, "\u{00E9}t\u{00E9} `@octocat` \u{2192} ok");
    }
}
