//! Surgical edits: replace the inside of one region and nothing else.
//!
//! An edit is a splice, `src[..start] + content + src[end..]`. Before anything
//! is written, the result is checked three ways: the bytes outside the region
//! are identical, the markers are still valid, and the file on disk is still
//! the one that was read.

use crate::lines::line_col;
use crate::region::{self, Region};
use crate::scan::{Problem, Span};
use crate::sha256::sha256_hex;
use std::fmt;
use std::fs;
use std::io::{self, Write};
use std::path::Path;

#[derive(Debug)]
pub enum EditError {
    /// The file already has marker problems; fix them first (`hypermarkup check`).
    Invalid(Vec<String>),
    NotFound(String),
    /// The region is not the one the caller saw (`--expect`).
    Conflict {
        id: String,
        expected: String,
        actual: String,
    },
    BadExpect(String),
    /// The new content would break the markers of the file.
    Broken(Vec<String>),
    /// The file changed on disk between reading and writing.
    Changed,
    Io(io::Error),
}

impl EditError {
    /// Short machine-readable name, for `--json` output.
    pub fn kind(&self) -> &'static str {
        match self {
            EditError::Invalid(_) => "invalid",
            EditError::NotFound(_) => "not_found",
            EditError::Conflict { .. } => "conflict",
            EditError::BadExpect(_) => "bad_expect",
            EditError::Broken(_) => "broken",
            EditError::Changed => "changed",
            EditError::Io(_) => "io",
        }
    }
}

impl fmt::Display for EditError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            EditError::Invalid(p) => write!(
                f,
                "the file has marker problems; nothing was changed:\n  {}",
                p.join("\n  ")
            ),
            EditError::NotFound(id) => write!(f, "no region `{id}` in this file"),
            EditError::Conflict { id, expected, actual } => write!(
                f,
                "region `{id}` changed since you read it (expected sha256:{expected}, found sha256:{}); read it again",
                &actual[..12]
            ),
            EditError::BadExpect(e) => write!(f, "`--expect {e}`: give at least 8 hex digits of the region's sha256"),
            EditError::Broken(p) => write!(
                f,
                "the new content would break the markers; nothing was changed:\n  {}",
                p.join("\n  ")
            ),
            EditError::Changed => write!(
                f,
                "the file changed on disk while editing; nothing was changed, try again"
            ),
            EditError::Io(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for EditError {}

/// An edit that passed every check and is ready to be written.
#[derive(Debug)]
pub struct Planned {
    pub output: Vec<u8>,
    /// Where the region's content was, in the original.
    pub span: Span,
    pub old_hash: String,
    pub new_hash: String,
}

impl Planned {
    pub fn changed(&self) -> bool {
        self.old_hash != self.new_hash
    }
}

/// The sha256 of a region's content, as used by `--expect`.
pub fn region_hash(src: &[u8], region: &Region) -> String {
    sha256_hex(&src[region.inner.start..region.inner.end])
}

pub fn splice(src: &[u8], span: Span, content: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(src.len() - span.len() + content.len());
    out.extend_from_slice(&src[..span.start]);
    out.extend_from_slice(content);
    out.extend_from_slice(&src[span.end..]);
    out
}

/// True when `new` has exactly the bytes of `old` before and after `span`.
pub fn untouched_outside(old: &[u8], new: &[u8], span: Span) -> bool {
    let tail = old.len() - span.end;
    new.len() >= span.start + tail
        && new[..span.start] == old[..span.start]
        && new[new.len() - tail..] == old[span.end..]
}

/// Prepares the replacement of region `id`'s content. Writes nothing.
pub fn plan_replace(src: &[u8], id: &str, content: &[u8], expect: Option<&str>) -> Result<Planned, EditError> {
    let doc = region::parse(src);
    if !doc.problems.is_empty() {
        return Err(EditError::Invalid(describe(src, &doc.problems)));
    }
    let region = doc.get(id).ok_or_else(|| EditError::NotFound(id.into()))?;
    let old_hash = region_hash(src, region);

    if let Some(expect) = expect {
        let expected = normalize_hash(expect)?;
        if !old_hash.starts_with(&expected) {
            return Err(EditError::Conflict {
                id: id.into(),
                expected,
                actual: old_hash,
            });
        }
    }

    let output = splice(src, region.inner, content);
    // An invariant, not a user error: if this fails, splice() has a bug.
    assert!(
        untouched_outside(src, &output, region.inner),
        "splice changed bytes outside the region"
    );

    let after = region::parse(&output);
    if !after.problems.is_empty() {
        return Err(EditError::Broken(describe(&output, &after.problems)));
    }
    if after.get(id).is_none() {
        return Err(EditError::Broken(vec![format!("region `{id}` would disappear")]));
    }

    Ok(Planned {
        output,
        span: region.inner,
        old_hash,
        new_hash: sha256_hex(content),
    })
}

fn normalize_hash(expect: &str) -> Result<String, EditError> {
    let hex = expect.strip_prefix("sha256:").unwrap_or(expect).to_ascii_lowercase();
    if (8..=64).contains(&hex.len()) && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        Ok(hex)
    } else {
        Err(EditError::BadExpect(expect.into()))
    }
}

/// `line:column: message` for each problem.
pub fn describe(src: &[u8], problems: &[Problem]) -> Vec<String> {
    problems
        .iter()
        .map(|p| {
            let (line, col) = line_col(src, p.offset);
            format!("{line}:{col}: {}", p.message)
        })
        .collect()
}

/// Replaces `path` with `output`, atomically, if it still holds `original`.
///
/// The new bytes go to a temporary file in the same folder, which is flushed
/// to disk and then renamed over the original: a reader sees either the old
/// file or the new one, never half of it. Permissions are kept. A symlink is
/// followed, so the file it points to is the one replaced.
pub fn write_atomic(path: &Path, original: &[u8], output: &[u8]) -> Result<(), EditError> {
    let path = fs::canonicalize(path).map_err(EditError::Io)?;
    if fs::read(&path).map_err(EditError::Io)? != original {
        return Err(EditError::Changed);
    }
    let dir = path.parent().unwrap_or(Path::new("."));
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let tmp = dir.join(format!(".{name}.hypermarkup-{}.tmp", std::process::id()));

    let result = (|| -> io::Result<()> {
        let mut file = fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        file.write_all(output)?;
        file.sync_all()?;
        fs::set_permissions(&tmp, fs::metadata(&path)?.permissions())?;
        fs::rename(&tmp, &path)?;
        // Make the rename itself durable. Best effort: not every platform allows it.
        #[cfg(unix)]
        if let Ok(d) = fs::File::open(dir) {
            let _ = d.sync_all();
        }
        Ok(())
    })();

    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result.map_err(EditError::Io)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOC: &[u8] = b"\xEF\xBB\xBF<p>\r\n<!-- @region a -->\r\nold\r\n<!-- @end a -->\r\n\xE9 \t\r\n";

    #[test]
    fn replaces_only_the_region_bytes() {
        let plan = plan_replace(DOC, "a", b"\r\nnew\r\n", None).unwrap();
        assert_eq!(
            plan.output,
            b"\xEF\xBB\xBF<p>\r\n<!-- @region a -->\r\nnew\r\n<!-- @end a -->\r\n\xE9 \t\r\n"
        );
        assert!(plan.changed());
    }

    #[test]
    fn same_content_is_not_a_change() {
        let plan = plan_replace(DOC, "a", b"\r\nold\r\n", None).unwrap();
        assert_eq!(plan.output, DOC);
        assert!(!plan.changed());
    }

    #[test]
    fn expect_guards_against_stale_reads() {
        let hash = sha256_hex(b"\r\nold\r\n");
        assert!(plan_replace(DOC, "a", b"x", Some(&hash[..8])).is_ok());
        assert!(plan_replace(DOC, "a", b"x", Some(&format!("sha256:{}", &hash[..12]))).is_ok());
        assert!(matches!(
            plan_replace(DOC, "a", b"x", Some("00000000")),
            Err(EditError::Conflict { .. })
        ));
        assert!(matches!(
            plan_replace(DOC, "a", b"x", Some("abc")),
            Err(EditError::BadExpect(_))
        ));
    }

    #[test]
    fn refuses_content_that_breaks_markers() {
        for bad in [
            &b"<!-- @end a -->"[..],
            b"<!-- @region b -->",
            b"<script>",
            b"<!-- open",
        ] {
            assert!(
                matches!(plan_replace(DOC, "a", bad, None), Err(EditError::Broken(_))),
                "{bad:?}"
            );
        }
    }

    #[test]
    fn allows_nested_regions_in_new_content() {
        assert!(plan_replace(DOC, "a", b"<!-- @region b -->x<!-- @end b -->", None).is_ok());
    }

    #[test]
    fn refuses_files_with_problems_and_unknown_ids() {
        assert!(matches!(
            plan_replace(b"<!-- @region a -->", "a", b"", None),
            Err(EditError::Invalid(_))
        ));
        assert!(matches!(
            plan_replace(DOC, "zzz", b"", None),
            Err(EditError::NotFound(_))
        ));
    }

    #[test]
    fn atomic_write_refuses_a_file_changed_meanwhile() {
        let dir = std::env::temp_dir().join(format!("hypermarkup-edit-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("page.html");
        fs::write(&file, b"on disk").unwrap();
        assert!(matches!(
            write_atomic(&file, b"what I read", b"new"),
            Err(EditError::Changed)
        ));
        assert_eq!(fs::read(&file).unwrap(), b"on disk");
        write_atomic(&file, b"on disk", b"new").unwrap();
        assert_eq!(fs::read(&file).unwrap(), b"new");
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1, "temporary file left behind");
        fs::remove_dir_all(&dir).unwrap();
    }
}
