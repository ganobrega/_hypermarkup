//! Lexer: finds the comments of an HTML document as byte offsets.
//!
//! It is not a parser. It knows only enough HTML to tell a real comment from
//! text that merely looks like one:
//! - tags, including quoted attribute values (`title="<!-- x -->"`);
//! - raw-text elements, whose content is never markup (`<script>`, `<style>`,
//!   `<textarea>`, `<title>`, …), except inside `<svg>` and `<math>`;
//! - doctype, CDATA sections and processing instructions.
//!
//! It never changes the input. Everything it returns is an offset into it.

/// A byte range `start..end` of the source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    pub fn len(&self) -> usize {
        self.end - self.start
    }

    pub fn is_empty(&self) -> bool {
        self.start == self.end
    }
}

/// One `<!-- … -->` comment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Comment {
    /// The whole comment, `<!--` and `-->` included.
    pub span: Span,
    /// The text between `<!--` and `-->`.
    pub body: Span,
}

/// Something wrong with the document, at a byte offset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub offset: usize,
    pub message: String,
}

#[derive(Debug, Default)]
pub struct Scan {
    pub comments: Vec<Comment>,
    pub problems: Vec<Problem>,
}

/// Elements whose content is text, not markup: a `<!--` inside them is not a comment.
const RAW_TEXT: [&str; 8] = [
    "script", "style", "textarea", "title", "xmp", "iframe", "noembed", "noframes",
];

/// Returns every comment of `src`, in order, plus the problems that make the
/// rest of the document unreadable (an unclosed comment or `<script>`).
pub fn scan(src: &[u8]) -> Scan {
    let mut out = Scan::default();
    let n = src.len();
    // Depth inside <svg>/<math>, where raw-text elements do not exist.
    let mut foreign = 0usize;
    let mut i = 0;

    while let Some(k) = find_byte(b'<', &src[i..]) {
        i += k;
        let rest = &src[i..];

        if rest.starts_with(b"<!--") {
            let body = i + 4;
            // "<!-->" and "<!--->" are complete (empty) comments in HTML.
            let close = if src[body..].starts_with(b">") {
                Some((body, body + 1))
            } else if src[body..].starts_with(b"->") {
                Some((body, body + 2))
            } else {
                find(&src[body..], b"-->").map(|k| (body + k, body + k + 3))
            };
            match close {
                Some((body_end, end)) => {
                    out.comments.push(Comment {
                        span: Span { start: i, end },
                        body: Span {
                            start: body,
                            end: body_end,
                        },
                    });
                    i = end;
                }
                None => {
                    out.problems.push(Problem {
                        offset: i,
                        message: "comment is never closed (missing `-->`)".into(),
                    });
                    break;
                }
            }
        } else if rest.starts_with(b"<![CDATA[") {
            i = find(rest, b"]]>").map_or(n, |k| i + k + 3);
        } else if rest.starts_with(b"<!") || rest.starts_with(b"<?") {
            i = find_byte(b'>', rest).map_or(n, |k| i + k + 1);
        } else if rest.len() > 2 && rest[1] == b'/' && rest[2].is_ascii_alphabetic() {
            let (name, after) = tag_name(src, i + 2);
            if foreign > 0 && is_foreign_root(name) {
                foreign -= 1;
            }
            i = skip_attributes(src, after);
        } else if rest.len() > 1 && rest[1].is_ascii_alphabetic() {
            let (name, after) = tag_name(src, i + 1);
            let end = skip_attributes(src, after);
            let self_closing = end >= 2 && src[end - 2] == b'/' && src[end - 1] == b'>';

            if is_foreign_root(name) {
                if !self_closing {
                    foreign += 1;
                }
                i = end;
            } else if foreign == 0 && RAW_TEXT.iter().any(|t| name.eq_ignore_ascii_case(t.as_bytes())) {
                match find_end_tag(src, end, name) {
                    Some(close) => i = close,
                    None => {
                        out.problems.push(Problem {
                            offset: i,
                            message: format!(
                                "<{}> is never closed, so everything after it is its text",
                                String::from_utf8_lossy(name).to_ascii_lowercase()
                            ),
                        });
                        i = end;
                    }
                }
            } else {
                i = end;
            }
        } else {
            i += 1;
        }
    }
    out
}

fn is_foreign_root(name: &[u8]) -> bool {
    name.eq_ignore_ascii_case(b"svg") || name.eq_ignore_ascii_case(b"math")
}

fn is_name_end(b: u8) -> bool {
    b.is_ascii_whitespace() || b == b'/' || b == b'>'
}

/// The tag name starting at `start`, and the offset just after it.
fn tag_name(src: &[u8], start: usize) -> (&[u8], usize) {
    let mut j = start;
    while j < src.len() && !is_name_end(src[j]) {
        j += 1;
    }
    (&src[start..j], j)
}

/// Skips the rest of a tag and returns the offset just after its `>`.
/// A `>` inside a quoted attribute value does not end the tag.
fn skip_attributes(src: &[u8], mut j: usize) -> usize {
    let n = src.len();
    while j < n {
        match src[j] {
            b'>' => return j + 1,
            b'=' => {
                j += 1;
                while j < n && src[j].is_ascii_whitespace() {
                    j += 1;
                }
                if j < n && (src[j] == b'"' || src[j] == b'\'') {
                    let quote = src[j];
                    j = find_byte(quote, &src[j + 1..]).map_or(n, |k| j + 1 + k + 1);
                }
            }
            _ => j += 1,
        }
    }
    n
}

/// Offset of the `</name` that ends a raw-text element, if any.
fn find_end_tag(src: &[u8], mut from: usize, name: &[u8]) -> Option<usize> {
    while let Some(k) = find(&src[from..], b"</") {
        let at = from + k;
        let name_start = at + 2;
        let name_end = name_start + name.len();
        if name_end <= src.len()
            && src[name_start..name_end].eq_ignore_ascii_case(name)
            && src.get(name_end).is_none_or(|&b| is_name_end(b))
        {
            return Some(at);
        }
        from = at + 2;
    }
    None
}

fn find_byte(byte: u8, hay: &[u8]) -> Option<usize> {
    hay.iter().position(|&b| b == byte)
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bodies(src: &str) -> Vec<&str> {
        scan(src.as_bytes())
            .comments
            .iter()
            .map(|c| &src[c.body.start..c.body.end])
            .collect()
    }

    #[test]
    fn finds_comments_with_exact_offsets() {
        let src = "a<!-- one -->b<!--two-->";
        let s = scan(src.as_bytes());
        assert_eq!(s.comments.len(), 2);
        assert_eq!(&src[s.comments[0].span.start..s.comments[0].span.end], "<!-- one -->");
        assert_eq!(bodies(src), [" one ", "two"]);
        assert!(s.problems.is_empty());
    }

    #[test]
    fn ignores_comment_lookalikes_in_raw_text_and_attributes() {
        let src = r#"<script>let s = "<!-- no -->";</script>
<STYLE>/* <!-- no --> */</STYLE>
<textarea><!-- no --></textarea><title><!-- no --></title>
<p title="<!-- no -->" data-x='a > <!-- no -->'>x</p><!-- yes -->"#;
        assert_eq!(bodies(src), [" yes "]);
    }

    #[test]
    fn raw_text_ends_only_at_its_own_end_tag() {
        let src = "<script>a</scripty><!-- no --></script ><!-- yes -->";
        assert_eq!(bodies(src), [" yes "]);
    }

    #[test]
    fn abrupt_comments_are_complete() {
        assert_eq!(bodies("<!--><!---><!-- x -->"), ["", "", " x "]);
    }

    #[test]
    fn svg_title_and_style_are_not_raw_text() {
        let src = "<svg><title/><style/></svg><!-- yes --><svg><title>t</title><!-- in svg --></svg>";
        assert_eq!(bodies(src), [" yes ", " in svg "]);
        assert!(scan(src.as_bytes()).problems.is_empty());
    }

    #[test]
    fn doctype_cdata_and_text_less_than() {
        let src = "<!DOCTYPE html><![CDATA[<!-- no -->]]>a < b <1<!-- yes -->";
        assert_eq!(bodies(src), [" yes "]);
    }

    #[test]
    fn unclosed_comment_is_a_problem() {
        let s = scan(b"<p><!-- open");
        assert!(s.comments.is_empty());
        assert_eq!(s.problems[0].offset, 3);
    }

    #[test]
    fn unclosed_script_is_a_problem_but_does_not_hide_later_comments() {
        let s = scan(b"<script>x<!-- a -->");
        assert_eq!(s.problems.len(), 1);
        assert!(s.problems[0].message.contains("<script>"));
    }
}
