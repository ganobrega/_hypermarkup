//! Regions: pairs of marker comments and the bytes between them.
//!
//! Markers (whitespace inside the comment is free):
//!
//! | Opening                           | Closing                 |
//! |-----------------------------------|-------------------------|
//! | `<!-- @region ID [anything] -->`  | `<!-- @end ID -->`      |
//! | `<!-- @region:ID:start -->`       | `<!-- @region:ID:end -->` |
//! | `<!-- copy ID from PATH -->`      | `<!-- end ID -->`       |
//!
//! Any closing form closes any opening form. A bare `end ID` only counts when
//! a region `ID` is open, so ordinary comments such as `<!-- end of header -->`
//! are left alone. Comments starting with `@region` or `@end` are always
//! markers, and a malformed one is a problem.
//!
//! Regions may nest. They may not cross, and an id is unique within a file.

use crate::scan::{self, Problem, Span};
use std::collections::HashSet;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Region {
    pub id: String,
    /// `None` for a plain region, or the verb of a directive (`copy`).
    pub verb: Option<String>,
    /// What follows the id in the opening marker. For `copy`, the source path.
    pub args: String,
    /// The opening marker comment.
    pub open: Span,
    /// The content: from the end of the opening marker to the start of the closing one.
    pub inner: Span,
    /// The closing marker comment.
    pub close: Span,
    /// How many regions this one is nested in.
    pub depth: usize,
}

#[derive(Debug)]
pub struct Document {
    /// Every complete region, in order of their opening marker.
    pub regions: Vec<Region>,
    /// Lexer and marker problems, in order of offset.
    pub problems: Vec<Problem>,
}

impl Document {
    pub fn get(&self, id: &str) -> Option<&Region> {
        self.regions.iter().find(|r| r.id == id)
    }
}

enum Marker {
    Open {
        id: String,
        verb: Option<String>,
        args: String,
    },
    Close {
        id: String,
        strict: bool,
    },
    Invalid(String),
}

struct Pending {
    id: String,
    verb: Option<String>,
    args: String,
    open: Span,
}

pub fn parse(src: &[u8]) -> Document {
    let scanned = scan::scan(src);
    let mut problems = scanned.problems;
    let mut regions = Vec::new();
    let mut stack: Vec<Pending> = Vec::new();
    let mut seen = HashSet::new();

    for c in &scanned.comments {
        let body = String::from_utf8_lossy(&src[c.body.start..c.body.end]);
        let problem = |message: String| Problem {
            offset: c.span.start,
            message,
        };

        match marker(body.trim()) {
            None => {}
            Some(Marker::Invalid(message)) => problems.push(problem(message)),
            Some(Marker::Open { id, verb, args }) => {
                if !seen.insert(id.clone()) {
                    problems.push(problem(format!(
                        "region `{id}` is declared more than once in this file"
                    )));
                }
                stack.push(Pending {
                    id,
                    verb,
                    args,
                    open: c.span,
                });
            }
            Some(Marker::Close { id, strict }) => match stack.iter().rposition(|p| p.id == id) {
                None if strict => problems.push(problem(format!("`@end {id}` has no matching opening marker"))),
                None => {}
                Some(pos) => {
                    if pos + 1 != stack.len() {
                        let still_open: Vec<String> = stack[pos + 1..].iter().map(|p| format!("`{}`", p.id)).collect();
                        problems.push(problem(format!(
                            "region `{id}` closes while {} is still open; regions may nest but not cross",
                            still_open.join(", ")
                        )));
                    }
                    let p = stack.remove(pos);
                    regions.push(Region {
                        id: p.id,
                        verb: p.verb,
                        args: p.args,
                        open: p.open,
                        inner: Span {
                            start: p.open.end,
                            end: c.span.start,
                        },
                        close: c.span,
                        depth: pos,
                    });
                }
            },
        }
    }

    for p in stack {
        problems.push(Problem {
            offset: p.open.start,
            message: format!("region `{}` is never closed", p.id),
        });
    }
    regions.sort_by_key(|r| r.open.start);
    problems.sort_by_key(|p| p.offset);
    Document { regions, problems }
}

fn marker(body: &str) -> Option<Marker> {
    if let Some(rest) = body.strip_prefix("@region:") {
        return Some(match rest.rsplit_once(':') {
            Some((id, "start")) if valid_id(id) => Marker::Open {
                id: id.into(),
                verb: None,
                args: String::new(),
            },
            Some((id, "end")) if valid_id(id) => Marker::Close {
                id: id.into(),
                strict: true,
            },
            _ => Marker::Invalid(format!(
                "malformed marker `{body}`: expected `@region:ID:start` or `@region:ID:end`"
            )),
        });
    }

    let (head, rest) = split_word(body);
    match head {
        "@region" => {
            let (id, args) = split_word(rest);
            Some(if valid_id(id) {
                Marker::Open {
                    id: id.into(),
                    verb: None,
                    args: args.into(),
                }
            } else {
                Marker::Invalid(format!(
                    "`{body}`: `@region` needs an id made of letters, digits, `-` or `_`"
                ))
            })
        }
        "@end" => {
            let (id, extra) = split_word(rest);
            Some(if valid_id(id) && extra.is_empty() {
                Marker::Close {
                    id: id.into(),
                    strict: true,
                }
            } else {
                Marker::Invalid(format!("`{body}`: expected `@end ID`"))
            })
        }
        "copy" => {
            let (id, rest) = split_word(rest);
            let (from, path) = split_word(rest);
            let is_directive =
                valid_id(id) && from == "from" && !path.is_empty() && !path.contains(char::is_whitespace);
            is_directive.then(|| Marker::Open {
                id: id.into(),
                verb: Some("copy".into()),
                args: path.into(),
            })
        }
        "end" => {
            let (id, extra) = split_word(rest);
            (valid_id(id) && extra.is_empty()).then(|| Marker::Close {
                id: id.into(),
                strict: false,
            })
        }
        _ if head.starts_with("@region") || head.starts_with("@end") => Some(Marker::Invalid(format!(
            "unknown marker `{head}`: use `@region ID` and `@end ID`"
        ))),
        _ => None,
    }
}

/// Splits off the first whitespace-separated word.
fn split_word(s: &str) -> (&str, &str) {
    let s = s.trim_start();
    match s.find(char::is_whitespace) {
        Some(i) => (&s[..i], s[i..].trim()),
        None => (s, ""),
    }
}

/// Letters, digits, `-` and `_`, starting with a letter or digit.
pub fn valid_id(id: &str) -> bool {
    let mut chars = id.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphanumeric())
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(src: &str) -> Vec<String> {
        let doc = parse(src.as_bytes());
        assert!(doc.problems.is_empty(), "{:?}", doc.problems);
        doc.regions.iter().map(|r| r.id.clone()).collect()
    }

    fn problems(src: &str) -> Vec<String> {
        parse(src.as_bytes()).problems.into_iter().map(|p| p.message).collect()
    }

    #[test]
    fn plain_region_spans() {
        let src = "<a><!-- @region header -->\n  <h1>x</h1>\n<!-- @end header --></a>";
        let doc = parse(src.as_bytes());
        let r = &doc.regions[0];
        assert_eq!(r.id, "header");
        assert_eq!(&src[r.inner.start..r.inner.end], "\n  <h1>x</h1>\n");
        assert_eq!(&src[r.open.start..r.open.end], "<!-- @region header -->");
        assert_eq!(&src[r.close.start..r.close.end], "<!-- @end header -->");
    }

    #[test]
    fn all_three_syntaxes() {
        let src = "<!--@region a sync=\"x\"-->1<!--@end a-->\
                   <!-- @region:b:start -->2<!-- @region:b:end -->\
                   <!-- copy c from partials/nav.html -->3<!-- end c -->";
        assert_eq!(ids(src), ["a", "b", "c"]);
        let doc = parse(src.as_bytes());
        assert_eq!(doc.regions[0].args, "sync=\"x\"");
        assert_eq!(doc.regions[2].verb.as_deref(), Some("copy"));
        assert_eq!(doc.regions[2].args, "partials/nav.html");
    }

    #[test]
    fn forms_can_be_mixed() {
        assert_eq!(ids("<!-- @region a -->x<!-- end a -->"), ["a"]);
    }

    #[test]
    fn ordinary_comments_are_not_markers() {
        assert_eq!(
            ids("<!-- end of header --><!-- copy this text --><!-- copy x from -->"),
            Vec::<String>::new()
        );
    }

    #[test]
    fn nesting_is_allowed_and_recorded() {
        let doc = parse(b"<!-- @region outer --><!-- @region inner -->x<!-- @end inner --><!-- @end outer -->");
        assert!(doc.problems.is_empty());
        assert_eq!(doc.regions[0].id, "outer");
        assert_eq!(doc.regions[0].depth, 0);
        assert_eq!(doc.regions[1].depth, 1);
    }

    #[test]
    fn markers_in_script_are_ignored() {
        assert_eq!(ids("<script>'<!-- @region x -->'</script>"), Vec::<String>::new());
    }

    #[test]
    fn detects_every_structural_problem() {
        assert!(problems("<!-- @region a -->")[0].contains("never closed"));
        assert!(problems("<!-- @end a -->")[0].contains("no matching"));
        assert!(
            problems("<!-- @region a --><!-- @end a --><!-- @region a --><!-- @end a -->")[0]
                .contains("more than once")
        );
        assert!(problems("<!-- @region a --><!-- @region b --><!-- @end a --><!-- @end b -->")[0].contains("cross"));
        assert!(problems("<!-- @region -->")[0].contains("needs an id"));
        assert!(problems("<!-- @region bad!id -->")[0].contains("needs an id"));
        assert!(problems("<!-- @end a b -->")[0].contains("expected `@end ID`"));
        assert!(problems("<!-- @region:a:middle -->")[0].contains("malformed"));
        assert!(problems("<!-- @regions a -->")[0].contains("unknown marker"));
    }
}
