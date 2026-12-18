//! End-to-end tests of the `hypermarkup` binary on real files.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Dir {
        let dir = std::env::temp_dir().join(format!("hypermarkup-cli-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Dir(dir)
    }

    fn write(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, bytes).unwrap();
        path
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Out {
    code: i32,
    stdout: String,
    stderr: String,
}

fn run(dir: &Path, args: &[&str], stdin: &[u8]) -> Out {
    let mut child = Command::new(env!("CARGO_BIN_EXE_hypermarkup"))
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(stdin).unwrap();
    let out = child.wait_with_output().unwrap();
    Out {
        code: out.status.code().unwrap(),
        stdout: String::from_utf8_lossy(&out.stdout).into(),
        stderr: String::from_utf8_lossy(&out.stderr).into(),
    }
}

/// BOM, CRLF, tabs, a Latin-1 byte, trailing spaces, no final newline, and a
/// marker lookalike inside <script>.
const PAGE: &[u8] = b"\xEF\xBB\xBF<!DOCTYPE html>\r\n<html>\r\n<body>\r\n\t<!-- @region header -->\r\n\t<h1>Old</h1>\r\n\t<!-- @end header -->\r\n<script>let s = '<!-- @region fake -->';</script>\r\n<p>caf\xE9</p>   \r\n</body>\r\n</html>";
const INNER: std::ops::Range<usize> = 60..78;

#[test]
fn set_rewrites_only_the_region() {
    let dir = Dir::new("set");
    let page = dir.write("index.html", PAGE);
    assert_eq!(&PAGE[INNER], b"\r\n\t<h1>Old</h1>\r\n\t", "fixture offsets");

    let out = run(&dir.0, &["set", "index.html#header"], b"\r\n\t<h1>New</h1>\r\n\t");
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stdout.starts_with("updated index.html#header"), "{}", out.stdout);

    let expected = [&PAGE[..INNER.start], b"\r\n\t<h1>New</h1>\r\n\t", &PAGE[INNER.end..]].concat();
    assert_eq!(fs::read(&page).unwrap(), expected);
}

#[test]
fn get_prints_the_exact_content() {
    let dir = Dir::new("get");
    dir.write("index.html", PAGE);
    let out = run(&dir.0, &["get", "index.html#header"], b"");
    assert_eq!(out.code, 0);
    assert_eq!(out.stdout, "\r\n\t<h1>Old</h1>\r\n\t");
}

#[test]
fn dry_run_shows_a_diff_and_writes_nothing() {
    let dir = Dir::new("dry");
    let page = dir.write("index.html", PAGE);
    let out = run(
        &dir.0,
        &["set", "index.html#header", "--dry-run"],
        b"\r\n\t<h1>New</h1>\r\n\t",
    );
    assert_eq!(out.code, 0);
    assert!(out.stdout.contains("-\t<h1>Old</h1>"), "{}", out.stdout);
    assert!(out.stdout.contains("+\t<h1>New</h1>"), "{}", out.stdout);
    assert_eq!(fs::read(&page).unwrap(), PAGE);
}

#[test]
fn expect_detects_a_stale_read() {
    let dir = Dir::new("expect");
    let page = dir.write("index.html", PAGE);

    let json = run(&dir.0, &["get", "index.html#header", "--json"], b"").stdout;
    let hash = json.split("\"sha256\":\"").nth(1).unwrap()[..12].to_string();

    let stale = run(&dir.0, &["set", "index.html#header", "--expect", "deadbeef"], b"x");
    assert_eq!(stale.code, 1);
    assert!(stale.stderr.contains("changed since you read it"), "{}", stale.stderr);
    assert_eq!(fs::read(&page).unwrap(), PAGE);

    let fresh = run(&dir.0, &["set", "index.html#header", "--expect", &hash], b"x");
    assert_eq!(fresh.code, 0, "{}", fresh.stderr);
}

#[test]
fn set_refuses_content_that_breaks_the_file() {
    let dir = Dir::new("broken");
    let page = dir.write("index.html", PAGE);
    let out = run(&dir.0, &["set", "index.html#header", "--json"], b"<!-- @end header -->");
    assert_eq!(out.code, 1);
    assert!(out.stdout.contains("\"error\":\"broken\""), "{}", out.stdout);
    assert_eq!(fs::read(&page).unwrap(), PAGE);
}

#[test]
fn regions_lists_real_regions_only() {
    let dir = Dir::new("regions");
    dir.write("index.html", PAGE);
    dir.write(
        "blog/post.html",
        b"<!-- copy nav from partials/nav.html --><nav></nav><!-- end nav -->",
    );
    dir.write("node_modules/x.html", b"<!-- @region skipped --><!-- @end skipped -->");

    let out = run(&dir.0, &["regions", "--json"], b"");
    assert_eq!(out.code, 0);
    assert!(out.stdout.contains("\"id\":\"header\""));
    assert!(
        out.stdout
            .contains("\"id\":\"nav\",\"verb\":\"copy\",\"args\":\"partials/nav.html\"")
    );
    assert!(
        !out.stdout.contains("fake"),
        "marker inside <script> was taken as a region"
    );
    assert!(!out.stdout.contains("skipped"));
}

#[test]
fn check_reports_problems_with_line_numbers() {
    let dir = Dir::new("check");
    dir.write("ok.html", PAGE);
    dir.write(
        "bad.html",
        b"<p>\n<!-- @region a -->\n<!-- @region a -->\n<!-- @end a -->\n",
    );

    let out = run(&dir.0, &["check"], b"");
    assert_eq!(out.code, 1);
    assert!(
        out.stdout.contains("bad.html:2:1: region `a` is never closed"),
        "{}",
        out.stdout
    );
    assert!(
        out.stdout
            .contains("bad.html:3:1: region `a` is declared more than once"),
        "{}",
        out.stdout
    );
    assert!(!out.stdout.contains("ok.html"));

    let ok = run(&dir.0, &["check", "ok.html", "--json"], b"");
    assert_eq!(ok.code, 0);
    assert!(
        ok.stdout.starts_with("{\"ok\":true,\"files\":1,\"regions\":1"),
        "{}",
        ok.stdout
    );
}

/// The playground is documentation people run by hand: keep it honest.
#[test]
fn playground_matches_its_readme() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("playground");

    let site = run(&root, &["check", "site", "--json"], b"");
    assert_eq!(site.code, 0, "{}", site.stdout);
    assert!(site.stdout.contains("\"regions\":9"), "{}", site.stdout);

    let broken = run(&root, &["check", "broken", "--json"], b"");
    assert_eq!(broken.code, 1);
    assert_eq!(broken.stdout.matches("\"message\"").count(), 6, "{}", broken.stdout);

    let regions = run(&root, &["regions", "site/index.html", "--json"], b"");
    assert!(
        !regions.stdout.contains("fake-in"),
        "a fake marker was taken as a region"
    );
    assert!(
        !regions.stdout.contains("not-a-region"),
        "a marker inside <title> was taken as a region"
    );
}

#[test]
fn usage_errors_exit_2() {
    let dir = Dir::new("usage");
    assert_eq!(run(&dir.0, &["set", "nohash"], b"").code, 2);
    assert_eq!(run(&dir.0, &["get", "x.html#a", "--dry-run"], b"").code, 2);
    assert_eq!(run(&dir.0, &["frobnicate"], b"").code, 2);
    assert_eq!(run(&dir.0, &["--help"], b"").code, 0);
}
