//! _hypermarkup: find, read and replace comment-delimited regions in HTML
//! files without touching any other byte.
//!
//! - [`scan`] finds the real comments of a document, as byte offsets.
//! - [`region`] pairs marker comments into regions and validates them.
//! - [`edit`] replaces the inside of one region and writes the file atomically.
//!
//! The source is always handled as bytes. Nothing is decoded, normalized or
//! re-serialized, so BOMs, CRLF line endings, odd encodings and invalid HTML
//! outside the edited region come out exactly as they went in.

pub mod edit;
pub mod json;
pub mod lines;
pub mod region;
pub mod scan;
pub mod sha256;
