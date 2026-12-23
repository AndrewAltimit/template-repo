//! Which lines of a markdown text are code?
//!
//! A mention inside a fenced code block is not live and must stay as it is,
//! but a line wrongly taken for code lets a mention through. This follows
//! the block structure rules of CommonMark (block quotes, list items, lazy
//! continuation, fences, HTML blocks) closely enough to know where a fence
//! starts and ends. Where it cannot tell, no further line counts as code.

use regex::Regex;
use std::sync::LazyLock;

/// How a line has to be treated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    /// Part of a fenced code block.
    Code,
    /// Markdown text; `continues` if it belongs to the paragraph of the line
    /// before, so a code span may reach into it.
    Text { continues: bool },
    /// Raw HTML, where backticks mean nothing, or a line of unknown kind.
    Html,
}

enum Container {
    Quote,
    /// A list item whose content starts at column `width`. `empty` until it
    /// has content: a blank line then ends it.
    Item {
        width: usize,
        empty: bool,
    },
}

enum Leaf {
    None,
    /// An open paragraph. `sure` is false if it may be a table, `link` is
    /// true if it may consist of link definitions (`[x]: url`).
    Paragraph {
        sure: bool,
        link: bool,
    },
    Fence {
        marker: char,
        len: usize,
    },
    /// Ends at the line containing the text, or at a blank line.
    Html {
        end: Option<&'static str>,
    },
}

/// Classifies the lines of one text, in order.
pub struct Blocks {
    stack: Vec<Container>,
    leaf: Leaf,
    /// The structure is ambiguous: nothing is code from here on.
    lost: bool,
}

/// Starts of HTML blocks that end at a certain text (lower case).
static HTML_UNTIL: LazyLock<Vec<(Regex, &'static str)>> = LazyLock::new(|| {
    [
        (r"(?i)^<pre(?:[ >]|$)", "</pre>"),
        (r"(?i)^<script(?:[ >]|$)", "</script>"),
        (r"(?i)^<style(?:[ >]|$)", "</style>"),
        (r"(?i)^<textarea(?:[ >]|$)", "</textarea>"),
        (r"^<!--", "-->"),
        (r"^<\?", "?>"),
        (r"^<![A-Za-z]", ">"),
        (r"^<!\[CDATA\[", "]]>"),
    ]
    .into_iter()
    .map(|(pattern, end)| (Regex::new(pattern).expect("static regex"), end))
    .collect()
});

/// Block-level tags: an HTML block until the next blank line.
static HTML_BLOCK_TAG: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^</?(?:address|article|aside|base|basefont|blockquote|body|caption|center|col|colgroup|dd|details|dialog|dir|div|dl|dt|fieldset|figcaption|figure|footer|form|frame|frameset|h[1-6]|head|header|hr|html|iframe|legend|li|link|main|menu|menuitem|nav|noframes|ol|optgroup|option|p|param|search|section|source|summary|table|tbody|td|tfoot|th|thead|title|tr|track|ul)(?: |/?>|$)",
    )
    .expect("static regex")
});

/// Any other tag alone on its line: the same, but only after a blank line.
static HTML_SINGLE_TAG: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?x)^(?:
            < [A-Za-z][A-Za-z0-9-]*
              (?: \ + [A-Za-z_:][A-Za-z0-9_.:-]*
                  (?: \ * = \ * (?: [^\ "'=<>`]+ | '[^']*' | "[^"]*" ) )? )*
              \ * /? >
          | </ [A-Za-z][A-Za-z0-9-]* \ * >
        ) \ * $"#,
    )
    .expect("static regex")
});

/// A footnote (`[^1]: text`) contains the following lines like a list item.
static FOOTNOTE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\[\^[^\] ]+\]: *").expect("static regex"));

impl Blocks {
    pub fn new() -> Self {
        Self {
            stack: Vec::new(),
            leaf: Leaf::None,
            lost: false,
        }
    }

    /// Whether the line classified last may be a table row below the header.
    pub fn in_table(&self) -> bool {
        matches!(self.leaf, Leaf::Paragraph { sure: false, .. })
    }

    /// Classify the next line (its line ending is ignored).
    pub fn next(&mut self, line: &str) -> LineKind {
        if !self.lost {
            let kind = self.classify(&expand_tabs(line.trim_end_matches(['\r', '\n'])));
            if !self.lost {
                return kind;
            }
        }
        LineKind::Html
    }

    fn classify(&mut self, line: &str) -> LineKind {
        let (mut rest, mut matched) = self.match_containers(line);
        let all_matched = matched == self.stack.len();

        match self.leaf {
            Leaf::Fence { marker, len } if all_matched => {
                if closes_fence(rest, marker, len) {
                    self.leaf = Leaf::None;
                }
                return LineKind::Code;
            },
            Leaf::Html { end } if all_matched => {
                if self.html_ends(rest, end) {
                    self.leaf = Leaf::None;
                }
                return LineKind::Html;
            },
            // The container ended, and the block with it.
            Leaf::Fence { .. } | Leaf::Html { .. } => self.leaf = Leaf::None,
            Leaf::None | Leaf::Paragraph { .. } => {},
        }

        // Is this line possibly a continuation of an open paragraph?
        let mut paragraph = match self.leaf {
            Leaf::Paragraph { sure, .. } => Some(sure),
            _ => None,
        };
        loop {
            let indent = leading_spaces(rest);
            let body = &rest[indent..];
            if body.is_empty() {
                self.stack.truncate(matched);
                self.leaf = Leaf::None;
                return LineKind::Text { continues: false };
            }
            if indent >= 4 {
                if paragraph.is_some() {
                    return LineKind::Text { continues: true };
                }
                // Indented code. Neutralizing it only costs looks.
                self.stack.truncate(matched);
                self.leaf = Leaf::None;
                return LineKind::Text { continues: false };
            }

            if let Some(after) = body.strip_prefix('>') {
                self.stack.truncate(matched);
                self.stack.push(Container::Quote);
                matched = self.stack.len();
                paragraph = None;
                rest = after.strip_prefix(' ').unwrap_or(after);
                continue;
            }
            if is_atx_heading(body) {
                self.stack.truncate(matched);
                self.leaf = Leaf::None;
                return LineKind::Text { continues: false };
            }
            if let Some((marker, len)) = opens_fence(body) {
                self.stack.truncate(matched);
                self.leaf = Leaf::Fence { marker, len };
                return LineKind::Code;
            }
            if body.starts_with('<') {
                let until = HTML_UNTIL.iter().find(|(start, _)| start.is_match(body));
                let single = until.is_none()
                    && !HTML_BLOCK_TAG.is_match(body)
                    && HTML_SINGLE_TAG.is_match(body);
                // As in cmark, this may end a paragraph that is only lazily
                // continued.
                if single && paragraph.is_some() && all_matched {
                    self.depends_on(paragraph);
                } else if until.is_some() || single || HTML_BLOCK_TAG.is_match(body) {
                    let end = until.map(|(_, end)| *end);
                    self.stack.truncate(matched);
                    self.leaf = if self.html_ends(body, end) {
                        Leaf::None
                    } else {
                        Leaf::Html { end }
                    };
                    return LineKind::Html;
                }
            }
            // Rules for a line directly below text of the same container.
            let below_text = paragraph.is_some() && all_matched;
            if below_text && is_setext_underline(body) {
                self.depends_on(paragraph);
                // Link definitions cannot be a heading: the text goes on.
                self.lost |= matches!(self.leaf, Leaf::Paragraph { link: true, .. });
                self.leaf = Leaf::None;
                return LineKind::Text { continues: true };
            }
            if is_thematic_break(body) {
                self.stack.truncate(matched);
                self.leaf = Leaf::None;
                return LineKind::Text { continues: false };
            }
            if let Some(label) = FOOTNOTE.find(body) {
                self.stack.truncate(matched);
                self.stack.push(Container::Item {
                    width: 4,
                    empty: false,
                });
                matched = self.stack.len();
                paragraph = None;
                rest = &body[label.end()..];
                continue;
            }
            if let Some(marker) = list_marker(body) {
                let after = &body[marker.len..];
                let empty = after.trim_matches(' ').is_empty();
                if below_text && (empty || !marker.interrupts_text) {
                    self.depends_on(paragraph);
                } else {
                    let spaces = match leading_spaces(after) {
                        n @ 1..=4 if !empty => n,
                        _ => 1,
                    };
                    self.stack.truncate(matched);
                    self.stack.push(Container::Item {
                        width: indent + marker.len + spaces,
                        empty,
                    });
                    matched = self.stack.len();
                    paragraph = None;
                    rest = after.get(spaces..).unwrap_or("");
                    if empty {
                        self.leaf = Leaf::None;
                        return LineKind::Text { continues: false };
                    }
                    continue;
                }
            }

            // Plain text.
            if paragraph.is_some() {
                if !all_matched {
                    // Lazy continuation keeps the containers open, which a
                    // table row would not.
                    self.depends_on(paragraph);
                }
                if is_table_delimiter(body) {
                    self.leaf = Leaf::Paragraph {
                        sure: false,
                        link: false,
                    };
                }
                return LineKind::Text { continues: true };
            }
            self.stack.truncate(matched);
            self.leaf = Leaf::Paragraph {
                sure: true,
                link: body.starts_with('['),
            };
            return LineKind::Text { continues: false };
        }
    }

    /// Strip the prefixes of the open containers this line still belongs to.
    fn match_containers<'a>(&mut self, line: &'a str) -> (&'a str, usize) {
        let mut rest = line;
        let mut matched = 0;
        for container in &mut self.stack {
            let indent = leading_spaces(rest);
            let blank = indent == rest.len();
            match container {
                Container::Quote => {
                    let Some(after) = rest[indent..].strip_prefix('>').filter(|_| indent < 4)
                    else {
                        break;
                    };
                    rest = after.strip_prefix(' ').unwrap_or(after);
                },
                Container::Item { width, empty: true } if blank && indent < *width => break,
                Container::Item { .. } if blank => rest = "",
                Container::Item { width, empty } => {
                    if indent < *width {
                        break;
                    }
                    *empty = false;
                    rest = &rest[*width..];
                },
            }
            matched += 1;
        }
        (rest, matched)
    }

    /// The decision just made only holds if the paragraph is one.
    fn depends_on(&mut self, paragraph: Option<bool>) {
        self.lost |= paragraph == Some(false);
    }

    fn html_ends(&self, line: &str, end: Option<&str>) -> bool {
        match end {
            Some(end) => line.to_ascii_lowercase().contains(end),
            None => line.trim_matches(' ').is_empty(),
        }
    }
}

/// Split after `\n`, `\r\n`, or a lone `\r`: all of them end a line.
pub fn split_lines(text: &str) -> impl Iterator<Item = &str> {
    let mut rest = text;
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let end = match rest.find(['\r', '\n']) {
            Some(pos) if rest[pos..].starts_with("\r\n") => pos + 2,
            Some(pos) => pos + 1,
            None => rest.len(),
        };
        let (line, tail) = rest.split_at(end);
        rest = tail;
        Some(line)
    })
}

/// Tabs reach to the next multiple of four columns.
fn expand_tabs(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut column = 0;
    for c in line.chars() {
        let width = if c == '\t' { 4 - column % 4 } else { 1 };
        if c == '\t' {
            out.extend(std::iter::repeat_n(' ', width));
        } else {
            out.push(c);
        }
        column += width;
    }
    out
}

fn leading_spaces(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

fn run_length(line: &str, c: char) -> usize {
    line.chars().take_while(|&x| x == c).count()
}

/// Three or more backticks or tildes. Backticks after that make it a code
/// span, not a fence.
fn opens_fence(body: &str) -> Option<(char, usize)> {
    let marker = body.chars().next().filter(|c| matches!(c, '`' | '~'))?;
    let len = run_length(body, marker);
    (len >= 3 && !(marker == '`' && body[len..].contains('`'))).then_some((marker, len))
}

fn closes_fence(rest: &str, marker: char, len: usize) -> bool {
    let indent = leading_spaces(rest);
    let run = run_length(&rest[indent..], marker);
    indent < 4 && run >= len && rest[indent + run..].trim_matches(' ').is_empty()
}

fn is_atx_heading(body: &str) -> bool {
    let level = run_length(body, '#');
    (1..=6).contains(&level) && matches!(body.as_bytes().get(level), None | Some(b' '))
}

fn is_setext_underline(body: &str) -> bool {
    let body = body.trim_end_matches(' ');
    ['=', '-']
        .iter()
        .any(|&c| run_length(body, c) == body.len())
}

fn is_thematic_break(body: &str) -> bool {
    ['*', '-', '_']
        .iter()
        .any(|&c| body.matches(c).count() >= 3 && body.chars().all(|x| x == c || x == ' '))
}

/// `| --- | :-: |`: the lines around it are a table, if the columns match.
pub fn is_table_delimiter(body: &str) -> bool {
    body.contains('-') && body.chars().all(|c| matches!(c, '|' | '-' | ':' | ' '))
}

struct ListMarker {
    len: usize,
    /// Only bullets and `1.` may directly follow a line of text.
    interrupts_text: bool,
}

fn list_marker(body: &str) -> Option<ListMarker> {
    let digits = body.chars().take_while(char::is_ascii_digit).count();
    let bytes = body.as_bytes();
    let (len, interrupts_text) = match (digits, bytes.get(digits)?) {
        (0, b'-' | b'+' | b'*') => (1, true),
        (1..=9, b'.' | b')') => (digits + 1, body[..digits].parse() == Ok(1u32)),
        _ => return None,
    };
    matches!(bytes.get(len), None | Some(b' ')).then_some(ListMarker {
        len,
        interrupts_text,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One letter per line: c(ode), t(ext), h(tml).
    fn kinds(text: &str) -> String {
        let mut blocks = Blocks::new();
        split_lines(text)
            .map(|line| match blocks.next(line) {
                LineKind::Code => 'c',
                LineKind::Text { .. } => 't',
                LineKind::Html => 'h',
            })
            .collect()
    }

    #[test]
    fn fences() {
        for (text, want) in [
            ("a\n```\nx\n```\nb", "tccct"),
            ("   ```\nx\n  ```  \nb", "ccct"),
            ("````\n```\n````\nb", "ccct"),
            ("~~~ a`b\n```\n~~~\nb", "ccct"),
            // Not a closing fence.
            ("```\n    ```\nx", "ccc"),
            ("```\n```x\nx", "ccc"),
            // Not an opening fence.
            ("a\n\n    ```\nx", "tttt"),
            ("\t```\nx", "tt"),
            ("a\n    ```\nx", "ttt"),
            ("``` a`\nx", "tt"),
            // Every kind of line ending.
            ("```\rx\r```\rb", "ccct"),
            ("```\r\nx\r\n```\r\nb", "ccct"),
        ] {
            assert_eq!(kinds(text), want, "{text:?}");
        }
    }

    #[test]
    fn fences_end_with_their_container() {
        for (text, want) in [
            ("- a\n  ```\n  x\n\ny", "tccct"),
            ("- a\n  ```\n  x\n  ```\n  y", "tccct"),
            ("- ```\n  x\ny", "cct"),
            ("1. a\n\n   ```\n   x\n   ```\n\n   y", "ttccctt"),
            ("- a\n  - b\n    ```\n    x\n  y", "ttcct"),
            ("- a\n\n      ```\ny", "tttt"),
            ("> ```\n> x\ny", "cct"),
            ("> a\n```\nx\n```\ny", "tccct"),
            ("[^1]: ```\n    x\ny", "cct"),
            ("[^1]: a\n\n    ```\n    x\ny", "ttcct"),
            ("- a\n```\n  x\n```\ny", "tccct"),
            // Tabs count as columns.
            ("-\ta\n\n\t```\n\tx\ny", "ttcct"),
            // Lazy continuation keeps the item open, a heading does not.
            ("- a\nlazy\n  ```\n  x\ny", "ttcct"),
            ("- # a\nb\n  ```\nx\n  ```\ny", "ttccct"),
            ("- a\n  ===\nb\n  ```\nx\n  ```\ny", "tttccct"),
            // An empty item ends at a blank line.
            ("-\n\n  ```\nx\n  ```\ny", "ttccct"),
            ("-\n  \n  ```\n  x\ny", "ttcct"),
            // No list: only `1.` can follow text directly.
            ("a\n2. b\n   ```\nx\n   ```\ny", "ttccct"),
            // Thematic break, not a list.
            ("- - -\n  ```\nx\n  ```\ny", "tccct"),
        ] {
            assert_eq!(kinds(text), want, "{text:?}");
        }
    }

    #[test]
    fn fences_in_html_are_text() {
        for (text, want) in [
            ("<div>\n```\nx", "hhh"),
            ("<div>\n\n```\nx\n```\ny", "hhccct"),
            ("<!--\n\n```\n-->\nx", "hhhht"),
            ("<!-- a -->\n```\nx", "hcc"),
            ("<b>\n```\nx", "hhh"),
            ("a\n<b>\n```\nx", "ttcc"),
            ("<b>a</b> c\n```\nx", "tcc"),
            ("- <div>\n```\nx", "hcc"),
            ("[^1]: <div>\n    ```\n    x", "hhh"),
        ] {
            assert_eq!(kinds(text), want, "{text:?}");
        }
    }

    #[test]
    fn ambiguous_headings_stop_the_search_for_code() {
        assert_eq!(kinds("[x]: /u\n===\n2. ```\nx"), "thhh");
        assert_eq!(kinds("x\n===\n2. ```\n   x"), "ttcc");
    }

    #[test]
    fn ambiguous_tables_stop_the_search_for_code() {
        let table = "- | a |\n  | - |\n";
        assert_eq!(kinds(&format!("{table}\n```\nx\n```\ny")), "tttccct");
        assert_eq!(kinds(&format!("{table}b\n  ```\nx\n  ```\ny")), "tthhhhh");
    }
}
