//! Line numbers and diffs, for humans. The engine itself only uses byte offsets.

/// 1-based line and column (in bytes) of `offset`.
pub fn line_col(src: &[u8], offset: usize) -> (usize, usize) {
    let before = &src[..offset.min(src.len())];
    let line = before.iter().filter(|&&b| b == b'\n').count() + 1;
    let col = before.iter().rev().take_while(|&&b| b != b'\n').count() + 1;
    (line, col)
}

const CONTEXT: usize = 3;

/// A unified diff with one hunk covering every changed line, or an empty
/// string when `old == new`. Enough for an edit that changes one span.
pub fn unified_diff(path: &str, old: &[u8], new: &[u8]) -> String {
    let a: Vec<&[u8]> = old.split_inclusive(|&b| b == b'\n').collect();
    let b: Vec<&[u8]> = new.split_inclusive(|&b| b == b'\n').collect();

    let mut prefix = 0;
    while prefix < a.len() && prefix < b.len() && a[prefix] == b[prefix] {
        prefix += 1;
    }
    if prefix == a.len() && prefix == b.len() {
        return String::new();
    }
    let mut suffix = 0;
    while suffix < a.len() - prefix && suffix < b.len() - prefix && a[a.len() - 1 - suffix] == b[b.len() - 1 - suffix] {
        suffix += 1;
    }

    let first = prefix.saturating_sub(CONTEXT);
    let a_end = (a.len() - suffix + CONTEXT).min(a.len());
    let b_end = (b.len() - suffix + CONTEXT).min(b.len());
    let (old_len, new_len) = (a_end - first, b_end - first);
    let start = |len: usize| if len == 0 { first } else { first + 1 };

    let mut out = format!(
        "--- a/{path}\n+++ b/{path}\n@@ -{},{old_len} +{},{new_len} @@\n",
        start(old_len),
        start(new_len)
    );
    let mut push = |sign: char, line: &[u8]| {
        out.push(sign);
        out.push_str(&String::from_utf8_lossy(line));
        if !line.ends_with(b"\n") {
            out.push_str("\n\\ No newline at end of file\n");
        }
    };
    a[first..prefix].iter().for_each(|l| push(' ', l));
    a[prefix..a.len() - suffix].iter().for_each(|l| push('-', l));
    b[prefix..b.len() - suffix].iter().for_each(|l| push('+', l));
    a[a.len() - suffix..a_end].iter().for_each(|l| push(' ', l));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_and_column() {
        assert_eq!(line_col(b"ab\ncd", 0), (1, 1));
        assert_eq!(line_col(b"ab\ncd", 4), (2, 2));
    }

    #[test]
    fn diff_with_context() {
        let old = b"1\n2\n3\n4\nold\n6\n7\n8\n9\n";
        let new = b"1\n2\n3\n4\nnew\nmore\n6\n7\n8\n9\n";
        assert_eq!(
            unified_diff("p.html", old, new),
            "--- a/p.html\n+++ b/p.html\n@@ -2,7 +2,8 @@\n 2\n 3\n 4\n-old\n+new\n+more\n 6\n 7\n 8\n"
        );
    }

    #[test]
    fn diff_of_last_line_without_newline() {
        let d = unified_diff("p", b"a", b"b");
        assert_eq!(
            d,
            "--- a/p\n+++ b/p\n@@ -1,1 +1,1 @@\n-a\n\\ No newline at end of file\n+b\n\\ No newline at end of file\n"
        );
    }

    #[test]
    fn no_diff_when_equal() {
        assert_eq!(unified_diff("p", b"x\n", b"x\n"), "");
    }
}
