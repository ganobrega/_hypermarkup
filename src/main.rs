//! `hypermarkup` command line.

use hypermarkup::edit::{self, EditError};
use hypermarkup::json;
use hypermarkup::lines::{line_col, unified_diff};
use hypermarkup::region::{self, Document};
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "\
hypermarkup: edit comment-delimited regions of HTML files in place, byte for byte

Usage:
  hypermarkup regions [PATH...] [--json]     List the regions of HTML files
  hypermarkup get FILE#ID [--json]           Print the content of a region
  hypermarkup set FILE#ID [--from FILE|-] [--expect HASH] [--dry-run] [--json]
                                             Replace the content of a region
                                             (content from stdin by default)
  hypermarkup check [PATH...] [--json]       Validate markers; exit 1 on problems

PATH is a file or a folder (searched for .html/.htm files, skipping hidden
folders, node_modules, partials, target and vendor). The default is the
current folder.

Markers:
  <!-- @region ID -->...<!-- @end ID -->
  <!-- copy ID from PATH -->...<!-- end ID -->
  <!-- @region:ID:start -->...<!-- @region:ID:end -->

Exit status: 0 ok, 1 problems or conflict, 2 usage or I/O error.";

const SKIP_DIRS: [&str; 4] = ["node_modules", "target", "vendor", "partials"];

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(code) => ExitCode::from(code),
        Err(message) => {
            eprintln!("hypermarkup: {message}");
            ExitCode::from(2)
        }
    }
}

#[derive(Default)]
struct Opts {
    json: bool,
    dry_run: bool,
    from: Option<String>,
    expect: Option<String>,
    positional: Vec<String>,
}

fn run(args: &[String]) -> Result<u8, String> {
    let Some((command, rest)) = args.split_first() else {
        println!("{USAGE}");
        return Ok(2);
    };
    match command.as_str() {
        "regions" => regions(&parse_opts(rest, &["--json"])?),
        "check" => check(&parse_opts(rest, &["--json"])?),
        "get" => get(&parse_opts(rest, &["--json"])?),
        "set" => set(&parse_opts(rest, &["--json", "--dry-run", "--from", "--expect"])?),
        "-h" | "--help" | "help" => {
            println!("{USAGE}");
            Ok(0)
        }
        "-V" | "--version" => {
            println!("hypermarkup {}", env!("CARGO_PKG_VERSION"));
            Ok(0)
        }
        other => Err(format!("unknown command `{other}`\n\n{USAGE}")),
    }
}

fn parse_opts(args: &[String], allowed: &[&str]) -> Result<Opts, String> {
    let mut opts = Opts::default();
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        let flag = arg.as_str();
        if flag.starts_with("--") && !allowed.contains(&flag) {
            return Err(format!("`{flag}` does not apply to this command (see --help)"));
        }
        match flag {
            "--json" => opts.json = true,
            "--dry-run" => opts.dry_run = true,
            "--from" => opts.from = Some(it.next().ok_or("`--from` needs a file, or `-` for stdin")?.clone()),
            "--expect" => opts.expect = Some(it.next().ok_or("`--expect` needs a sha256 (8+ hex digits)")?.clone()),
            s if s.starts_with('-') && s != "-" => return Err(format!("unknown option `{s}`")),
            _ => opts.positional.push(arg.clone()),
        }
    }
    Ok(opts)
}

// ---------- commands ----------

fn regions(opts: &Opts) -> Result<u8, String> {
    let files = collect(&opts.positional)?;
    let mut any_problem = false;
    let mut json_files = Vec::new();

    for path in &files {
        let src = read(path)?;
        let doc = region::parse(&src);
        any_problem |= !doc.problems.is_empty();
        if opts.json {
            json_files.push(file_json(path, &src, &doc));
            continue;
        }
        if doc.regions.is_empty() && doc.problems.is_empty() {
            continue;
        }
        println!("{}", show(path));
        for r in &doc.regions {
            let (from, _) = line_col(&src, r.open.start);
            let (to, _) = line_col(&src, r.close.start);
            let verb = r
                .verb
                .as_ref()
                .map(|v| format!("  ({v} {})", r.args))
                .unwrap_or_default();
            let label = format!("{}{}", "  ".repeat(r.depth), r.id);
            println!(
                "  {label:<24} lines {from}-{to}  sha256:{}{verb}",
                &edit::region_hash(&src, r)[..12]
            );
        }
        for p in edit::describe(&src, &doc.problems) {
            println!("  ! {p}");
        }
    }

    if opts.json {
        println!("{{\"files\":[{}]}}", json_files.join(","));
    }
    Ok(if any_problem { 1 } else { 0 })
}

fn check(opts: &Opts) -> Result<u8, String> {
    let files = collect(&opts.positional)?;
    let (mut region_count, mut problems) = (0, Vec::new());

    for path in &files {
        let src = read(path)?;
        let doc = region::parse(&src);
        region_count += doc.regions.len();
        for p in &doc.problems {
            let (line, col) = line_col(&src, p.offset);
            problems.push((show(path), line, col, p.message.clone()));
        }
    }

    if opts.json {
        let list: Vec<String> = problems
            .iter()
            .map(|(path, line, col, msg)| {
                format!(
                    "{{\"path\":{},\"line\":{line},\"column\":{col},\"message\":{}}}",
                    json::string(path),
                    json::string(msg)
                )
            })
            .collect();
        println!(
            "{{\"ok\":{},\"files\":{},\"regions\":{region_count},\"problems\":[{}]}}",
            problems.is_empty(),
            files.len(),
            list.join(",")
        );
    } else {
        for (path, line, col, msg) in &problems {
            println!("{path}:{line}:{col}: {msg}");
        }
        eprintln!(
            "checked {} file(s), {region_count} region(s), {} problem(s)",
            files.len(),
            problems.len()
        );
    }
    Ok(if problems.is_empty() { 0 } else { 1 })
}

fn get(opts: &Opts) -> Result<u8, String> {
    let (path, id) = target(opts)?;
    let src = read(&path)?;
    let doc = region::parse(&src);
    let Some(r) = doc.get(&id) else {
        return fail(opts, &EditError::NotFound(id));
    };
    let content = &src[r.inner.start..r.inner.end];
    if opts.json {
        println!(
            "{{\"ok\":true,\"file\":{},\"id\":{},\"verb\":{},\"args\":{},\"sha256\":\"{}\",\"content\":{}}}",
            json::string(&show(&path)),
            json::string(&id),
            json::opt_string(r.verb.as_deref()),
            json::string(&r.args),
            edit::region_hash(&src, r),
            json::string(&String::from_utf8_lossy(content))
        );
    } else {
        io::stdout().write_all(content).map_err(|e| e.to_string())?;
    }
    if !doc.problems.is_empty() {
        eprintln!(
            "hypermarkup: warning: {} has marker problems (run `hypermarkup check`)",
            show(&path)
        );
    }
    Ok(0)
}

fn set(opts: &Opts) -> Result<u8, String> {
    let (path, id) = target(opts)?;
    let content = match opts.from.as_deref() {
        None | Some("-") => {
            let mut buf = Vec::new();
            io::stdin()
                .read_to_end(&mut buf)
                .map_err(|e| format!("cannot read stdin: {e}"))?;
            buf
        }
        Some(file) => fs::read(file).map_err(|e| format!("{file}: {e}"))?,
    };
    let src = read(&path)?;

    let plan = match edit::plan_replace(&src, &id, &content, opts.expect.as_deref()) {
        Ok(plan) => plan,
        Err(e) => return fail(opts, &e),
    };
    let shown = show(&path);
    let written = plan.changed() && !opts.dry_run;
    if written && let Err(e) = edit::write_atomic(&path, &src, &plan.output) {
        return fail(opts, &e);
    }

    if opts.json {
        let diff = if opts.dry_run {
            json::string(&unified_diff(&shown, &src, &plan.output))
        } else {
            "null".into()
        };
        println!(
            "{{\"ok\":true,\"file\":{},\"id\":{},\"changed\":{},\"written\":{written},\"old_sha256\":\"{}\",\"new_sha256\":\"{}\",\"diff\":{diff}}}",
            json::string(&shown),
            json::string(&id),
            plan.changed(),
            plan.old_hash,
            plan.new_hash
        );
    } else if opts.dry_run {
        print!("{}", unified_diff(&shown, &src, &plan.output));
        eprintln!("dry run: {shown} was not changed");
    } else if plan.changed() {
        println!(
            "updated {shown}#{id}  sha256:{} -> sha256:{}",
            &plan.old_hash[..12],
            &plan.new_hash[..12]
        );
    } else {
        println!("unchanged {shown}#{id}");
    }
    Ok(0)
}

// ---------- helpers ----------

/// Reports an edit error and returns its exit status.
fn fail(opts: &Opts, e: &EditError) -> Result<u8, String> {
    if opts.json {
        println!(
            "{{\"ok\":false,\"error\":\"{}\",\"message\":{}}}",
            e.kind(),
            json::string(&e.to_string())
        );
    } else {
        eprintln!("hypermarkup: {e}");
    }
    Ok(if matches!(e, EditError::Io(_)) { 2 } else { 1 })
}

/// `FILE#ID` from the single positional argument.
fn target(opts: &Opts) -> Result<(PathBuf, String), String> {
    let [arg] = opts.positional.as_slice() else {
        return Err("expected exactly one FILE#ID".into());
    };
    let (file, id) = arg
        .rsplit_once('#')
        .ok_or_else(|| format!("`{arg}`: expected FILE#ID"))?;
    if file.is_empty() || !region::valid_id(id) {
        return Err(format!("`{arg}`: expected FILE#ID"));
    }
    Ok((PathBuf::from(file), id.to_string()))
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// The path as given, without a leading `./`.
fn show(path: &Path) -> String {
    path.strip_prefix(".").unwrap_or(path).display().to_string()
}

fn file_json(path: &Path, src: &[u8], doc: &Document) -> String {
    let regions: Vec<String> = doc
        .regions
        .iter()
        .map(|r| {
            format!(
                "{{\"id\":{},\"verb\":{},\"args\":{},\"depth\":{},\"lines\":[{},{}],\"inner\":{{\"start\":{},\"end\":{}}},\"sha256\":\"{}\"}}",
                json::string(&r.id),
                json::opt_string(r.verb.as_deref()),
                json::string(&r.args),
                r.depth,
                line_col(src, r.open.start).0,
                line_col(src, r.close.start).0,
                r.inner.start,
                r.inner.end,
                edit::region_hash(src, r)
            )
        })
        .collect();
    let problems: Vec<String> = doc
        .problems
        .iter()
        .map(|p| {
            let (line, col) = line_col(src, p.offset);
            format!(
                "{{\"line\":{line},\"column\":{col},\"message\":{}}}",
                json::string(&p.message)
            )
        })
        .collect();
    format!(
        "{{\"path\":{},\"regions\":[{}],\"problems\":[{}]}}",
        json::string(&show(path)),
        regions.join(","),
        problems.join(",")
    )
}

/// The HTML files named by `paths` (folders are searched), in a stable order.
fn collect(paths: &[String]) -> Result<Vec<PathBuf>, String> {
    let roots: Vec<PathBuf> = if paths.is_empty() {
        vec![PathBuf::from(".")]
    } else {
        paths.iter().map(PathBuf::from).collect()
    };
    let mut out = Vec::new();
    for root in roots {
        let meta = fs::metadata(&root).map_err(|e| format!("{}: {e}", root.display()))?;
        if meta.is_dir() {
            walk(&root, &mut out).map_err(|e| format!("{}: {e}", root.display()))?;
        } else {
            out.push(root);
        }
    }
    Ok(out)
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) -> io::Result<()> {
    let mut entries = fs::read_dir(dir)?.collect::<Result<Vec<_>, _>>()?;
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            if !name.starts_with('.') && !SKIP_DIRS.contains(&name.as_ref()) {
                walk(&path, out)?;
            }
        } else if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("html") || ext.eq_ignore_ascii_case("htm"))
        {
            out.push(path);
        }
    }
    Ok(())
}
