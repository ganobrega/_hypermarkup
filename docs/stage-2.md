# Stage 2 — Editing proof of concept (M1)

Status: **implemented**. There is no server or live reload yet (Stages 4 and 5).

## Goal

Read an HTML file, find the regions delimited by comments, replace one of them and write the file itself, without changing a single byte outside the region.

## Decisions

| Decision | Choice |
|---|---|
| Language | Rust, 2024 edition, **no dependencies** (standard library only, like hashi v1) |
| Binary | `hypermarkup` |
| Representation | The file is always `&[u8]`. Nothing is decoded or re-serialized |
| Finding comments | A custom lexer (`src/scan.rs`), not a DOM parser |
| Markers | `@region ID`/`@end ID`, `@region:ID:start`/`:end` and `copy ID from PATH`/`end ID`. All of them are regions |
| Region identity | sha256 of its content. `--expect` takes 8+ hex digits |
| Writing | Temporary file in the same folder → `fsync` → `rename` → `fsync` of the folder |
| Agent interface | `--json` on every command, with typed errors (`conflict`, `broken`, `not_found`…) |

## Alternatives considered

| Alternative | Why not |
|---|---|
| `html5ever` or `lol_html` | A DOM parser re-serializes the document. `lol_html` would preserve bytes, but it adds dependencies for a problem that ~250 lines of lexer solve |
| Plain text search, as in `hashi-html` | It would take markers inside `<script>` and attributes for real regions |
| `--expect` with the whole file's hash | Any edit elsewhere in the file would cause a false conflict. The region's hash is more precise |
| `end ID` always being a marker | `<!-- end of header -->` would become an error. So a bare `end` only counts when it closes an open region |

## Structure

```
src/scan.rs     lexer: real comments as offsets; raw text, attributes, svg/math, CDATA
src/region.rs   markers → regions; nesting, crossing, duplicates, unclosed
src/edit.rs     splice, invariance check, --expect, post-validation, atomic write
src/lines.rs    line:column and unified diff (for people)
src/json.rs     JSON escaping
src/sha256.rs   SHA-256 (from hashi-vendors)
src/main.rs     CLI: regions, get, set, check
```

## Acceptance criteria

| Criterion | Result |
|---|---|
| Bytes outside the region stay identical | ✅ Checked at runtime (`assert`) and by 5,000 random documents with BOMs, CRLF, Latin-1 and marker decoys |
| Markers inside `<script>`, `<style>`, `<textarea>`, `<title>` and attributes are ignored | ✅ |
| Structural problems are reported with line and column | ✅ Unclosed region, orphan `@end`, duplicate id, crossing regions, malformed marker, unclosed comment and `<script>` |
| New content that would break the file is refused and nothing is written | ✅ |
| A stale read is detected (`--expect`) | ✅ |
| `--dry-run` prints the diff and writes nothing | ✅ |
| The real site passes `check` | ✅ `ganobrega.github.io`: 10 files, 0 problems, 9 ms |
| A real edit on the site | ✅ On a copy: a one-line `diff` |

The 5-minute continuous fuzzing planned in Stage 1 became deterministic property tests inside `cargo test` (20,000 random inputs for the lexer), so they need neither nightly Rust nor `cargo-fuzz`.

## Tests

`cargo test`: unit tests in every module, end-to-end tests of the binary (`tests/cli.rs`, including a test that keeps `playground/` consistent with its README) and property tests (`tests/properties.rs`). `cargo clippy -- -D warnings` passes with no warnings.

## Known risks

- **Race between reading and renaming:** the file is read again right before the `rename`, but a window of microseconds remains. Closing it would need file locking, which not every editor respects.
- **Non-UTF-8 content in `--json`:** `get --json` converts lossily (`U+FFFD`). `get` without `--json` returns the exact bytes.
- **`partials/` folders are skipped when searching** (inherited from v1): that is where `copy` sources live. Revisit when `sync` exists.
- **No journal or `undo` yet:** Git and `--dry-run` cover it for now.
- **`copy` does not sync yet:** the region is recognized (verb and path), but the `sync` command belongs to Stage 5/M5.

## Next step

Stage 3 (Web Components: header, footer and nav in Light DOM, plus a Shadow DOM widget) or Stage 4 (dev server). The user decides.
