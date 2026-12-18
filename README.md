# _hypermarkup

Native HTML engine: the HTML you write is the HTML you ship. There is no build step, no `dist/` and no template placeholders.

HTML comments mark editable regions. Tools and AI agents edit those regions in place and leave every other byte of the file untouched. A local dev server reloads the browser when files change.

Status: **Stage 2.** The region engine and its CLI work. There is no dev server or live reload yet. Design notes are in [docs/stage-1-research.md](docs/stage-1-research.md) and [docs/stage-2.md](docs/stage-2.md).

## Regions

Mark a region with two comments. The page stays plain HTML, and it is the file you serve:

```html
<!-- @region header -->
<header><h1>Old title</h1></header>
<!-- @end header -->

<!-- copy nav from partials/nav.html -->
<nav>…</nav>
<!-- end nav -->
```

`<!-- @region:header:start -->` and `<!-- @region:header:end -->` also work. Regions may nest but not cross, and an id is unique within a file. Markers inside `<script>`, `<style>`, `<textarea>`, `<title>` or attribute values are not markers.

## Usage

```sh
cargo install --path .

hypermarkup regions                       # list the regions of every .html file here
hypermarkup get index.html#header         # print a region's content, byte for byte
printf '<h1>New</h1>' | hypermarkup set index.html#header --dry-run # show the diff
printf '<h1>New</h1>' | hypermarkup set index.html#header           # write it
hypermarkup check                         # validate markers (CI, pre-commit)
```

`set` changes only the bytes between the two markers: BOM, line endings, indentation and everything else stay as they were. It writes atomically, and it refuses content that would break the markers. With `--expect HASH` (the region's sha256, from `regions` or `get --json`), it refuses to overwrite a region that changed since it was read. Every command takes `--json` for scripts and AI agents.

Exit status: 0 ok, 1 problems or conflict, 2 usage or I/O error.

To try it on a sample site with tricky cases (BOM, CRLF, fake markers, broken files), see [playground/](playground/README.md).

## Development

The Rust version and the tasks live in [`mise.toml`](mise.toml):

```sh
mise run ci          # fmt check + clippy + unit, end-to-end and property tests
mise run install     # install the hypermarkup binary
mise tasks           # list every task
```

Without mise, use `cargo test` and `cargo clippy --all-targets -- -D warnings`.

No dependencies: only the Rust standard library. Instructions for coding agents (Codex, Claude Code) are in [AGENTS.md](AGENTS.md).

Successor of `hashi-html`, an earlier, unpublished Rust tool that fills shared blocks between HTML comment markers in place.

## License

[MIT](LICENSE)
