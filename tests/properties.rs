//! Property tests: thousands of random documents and edits, with a small
//! deterministic random generator (no dependencies, reproducible failures).

use hypermarkup::edit::{plan_replace, untouched_outside};
use hypermarkup::region::parse;
use hypermarkup::scan::scan;

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        // xorshift64*
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    fn pick<'a>(&mut self, items: &[&'a [u8]]) -> &'a [u8] {
        items[self.below(items.len())]
    }
}

/// Text that is not a marker but is hard on the lexer: CRLF, tabs, non-UTF-8
/// bytes, and marker lookalikes inside script, style, attributes and comments.
const NOISE: &[&[u8]] = &[
    b"<p>text</p>",
    b"\r\n",
    b"\n\t  ",
    b"caf\xE9 \xFF\xFE",
    b"a < b && c > d",
    b"<script>var s = '<!-- @region x -->';</script>",
    b"<style>/* <!-- @end y --> */</style>",
    b"<p title=\"<!-- @region z -->\" data-a='>'>q</p>",
    b"<!-- plain comment -->",
    b"<!-- end of section -->",
    b"<!---->",
    b"<svg><title/><path d='M0 0'/></svg>",
    b"<![CDATA[ <!-- no --> ]]>",
    b"<br/>",
];

/// Replacement content without markers.
const CONTENT: &[&[u8]] = &[
    b"",
    b"\n",
    b"<h1>New</h1>",
    b"\r\n\t<nav><a href=\"/\">Home</a></nav>\r\n",
    b"\xE9\xFF",
    b"<script>'<!-- @end a -->'</script>",
];

/// Builds a document with properly nested regions; returns it with the ids used.
fn document(rng: &mut Rng) -> (Vec<u8>, Vec<String>) {
    let mut doc = Vec::new();
    if rng.below(4) == 0 {
        doc.extend_from_slice(b"\xEF\xBB\xBF");
    }
    let mut ids = Vec::new();
    let mut open: Vec<String> = Vec::new();
    for _ in 0..rng.below(30) {
        match rng.below(5) {
            0 if open.len() < 4 => {
                let id = format!("r{}", ids.len());
                let marker = match rng.below(3) {
                    0 => format!("<!-- @region {id} -->"),
                    1 => format!("<!--@region:{id}:start-->"),
                    _ => format!("<!-- copy {id} from partials/{id}.html -->"),
                };
                doc.extend_from_slice(marker.as_bytes());
                ids.push(id.clone());
                open.push(id);
            }
            1 if !open.is_empty() => {
                let id = open.pop().unwrap();
                let marker = if rng.below(2) == 0 {
                    format!("<!-- @end {id} -->")
                } else {
                    format!("<!-- end {id} -->")
                };
                doc.extend_from_slice(marker.as_bytes());
            }
            _ => doc.extend_from_slice(rng.pick(NOISE)),
        }
    }
    while let Some(id) = open.pop() {
        doc.extend_from_slice(format!("<!-- @end {id} -->").as_bytes());
    }
    (doc, ids)
}

#[test]
fn random_edits_never_touch_bytes_outside_the_region() {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let mut edits = 0;
    for case in 0..5_000 {
        let (doc, ids) = document(&mut rng);
        let parsed = parse(&doc);
        assert!(
            parsed.problems.is_empty(),
            "case {case}: {:?}\n{}",
            parsed.problems,
            String::from_utf8_lossy(&doc)
        );
        let mut found: Vec<String> = parsed.regions.iter().map(|r| r.id.clone()).collect();
        found.sort();
        let mut expected = ids.clone();
        expected.sort();
        assert_eq!(found, expected, "case {case}");

        if ids.is_empty() {
            continue;
        }
        let id = &ids[rng.below(ids.len())];
        let region = parsed.get(id).unwrap();
        let content = rng.pick(CONTENT);
        let plan = plan_replace(&doc, id, content, None).unwrap_or_else(|e| panic!("case {case}: {e}"));

        assert!(untouched_outside(&doc, &plan.output, region.inner), "case {case}");
        assert_eq!(
            &plan.output[region.inner.start..region.inner.start + content.len()],
            content
        );

        // Regions inside the replaced one are gone; every other one survives.
        let after = parse(&plan.output);
        assert!(after.problems.is_empty(), "case {case}");
        for r in &parsed.regions {
            let nested = r.open.start >= region.inner.start && r.close.end <= region.inner.end;
            assert_eq!(after.get(&r.id).is_some(), !nested, "case {case}: region {}", r.id);
        }
        edits += 1;
    }
    assert!(edits > 1_000, "generator produced too few regions: {edits}");
}

#[test]
fn scanner_never_panics_and_spans_are_sane() {
    const ALPHABET: &[u8] = b"<!->/ \"'=\n\rascriptyletxmpsvgCDAT[]@regionend";
    let mut rng = Rng(42);
    for _ in 0..20_000 {
        let len = rng.below(120);
        let src: Vec<u8> = (0..len).map(|_| ALPHABET[rng.below(ALPHABET.len())]).collect();

        let mut last_end = 0;
        for c in scan(&src).comments {
            assert!(last_end <= c.span.start, "comments overlap or are out of order");
            assert!(c.span.start + 4 <= c.body.start || c.body.start == c.span.start + 4);
            assert!(c.body.start <= c.body.end && c.body.end <= c.span.end && c.span.end <= src.len());
            assert!(src[c.span.start..].starts_with(b"<!--"));
            last_end = c.span.end;
        }
        // Region parsing over the same input must not panic either.
        for r in parse(&src).regions {
            assert!(r.open.end == r.inner.start && r.inner.end == r.close.start && r.close.end <= src.len());
        }
    }
}
