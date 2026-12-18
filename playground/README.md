# _hypermarkup playground

A folder to try `hypermarkup` freely. Run the commands from inside it (`cd playground`). Use `git diff .` to see exactly what each command changed, and `git restore .` to put everything back. Do not commit test edits.

```
site/                 a sample site (open site/index.html in a browser)
  index.html          regions in all 3 forms, one nested, and fake markers
  blog/post.html      indented with tabs; a region on a single line
  about.html          BOM + CRLF (Windows) line endings
  partials/nav.html   source of `copy nav` (`sync` does not exist yet)
broken/
  problems.html       one marker error per block, for `check`
```

`cargo test` checks that `site/` passes `check` and that `broken/` still has the 6 expected problems. If you change these files on purpose, update `tests/cli.rs` too.

Install the binary with `cargo install --path ..` (from this folder), or `mise run install` from the repository root. Run it again after changing the code.

## Walkthrough

### 1. List the regions

```sh
hypermarkup regions site
```

The three fake markers in `site/index.html` (inside `<title>`, inside a `title="…"` attribute and inside `<script>`) do **not** show up.

### 2. Read a region

```sh
hypermarkup get site/index.html#hero
hypermarkup get site/index.html#hero --json
```

### 3. See the change before writing it

```sh
printf '\n    <h1>New title</h1>\n    ' | hypermarkup set site/index.html#hero --dry-run
```

### 4. Write it and check that only the region changed

```sh
printf '\n    <h1>New title</h1>\n    ' | hypermarkup set site/index.html#hero
git diff .
```

### 5. Byte preservation (BOM, CRLF, tabs)

```sh
printf '\r\n  <p>New text.</p>\r\n  ' | hypermarkup set site/about.html#bio
file site/about.html          # still: UTF-8 (with BOM) ... CRLF line terminators
git diff --stat .
```

### 6. Protection against stale reads (`--expect`)

```sh
hypermarkup regions site/blog/post.html                 # note the sha256 of "content"
printf 'A' | hypermarkup set site/blog/post.html#content --expect <HASH>   # passes
printf 'B' | hypermarkup set site/blog/post.html#content --expect <HASH>   # refused: the region changed
```

### 7. Content that would break the file is refused

```sh
printf '<!-- @end header -->' | hypermarkup set site/index.html#header
printf '<script>'             | hypermarkup set site/index.html#header
git diff --stat .             # nothing changed
```

### 8. Validation

```sh
hypermarkup check site        # 0 problems, exit 0
hypermarkup check broken      # 6 problems with line:column, exit 1
hypermarkup check broken --json
```

### 9. Start over

```sh
git restore .
```
