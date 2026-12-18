# AGENTS.md

Instructions for coding agents (Codex, Claude Code and others) working in this repository. `CLAUDE.md` only imports this file: edit this one.

## The project

_hypermarkup is a native HTML engine written in Rust. **The HTML you write is the HTML you ship.** HTML comments mark regions; tools and AI agents edit those regions in the file itself, without changing any other byte.

Before proposing any feature, ask the question that guides the project: **"does this create a second representation of the HTML?"** If the answer is yes, it does not go in.

Context and decisions live in `docs/`:
- `docs/stage-1-research.md`: research, architecture and decisions D1–D11. Sections 10 and 11 apply; section 11 replaces the Go recommendation with Rust.
- `docs/stage-2.md`: what is implemented, the alternatives that were dropped and the known risks.

## Never

- Generate `dist/`, an output folder or any "compiled" copy of the pages.
- Variables, conditionals, loops, templates or markdown → HTML. sniplicity's `set` is deferred (D11): do not implement it without an explicit decision.
- Decode, normalize or re-serialize a file. It is always `&[u8]`; an edit is a splice `src[..a] + new + src[b..]`.
- Use a DOM parser to write. A parser may only be used to validate.
- Reformat or rewrite a whole document.
- Add dependencies without approval. Today the crate uses only the standard library. The only planned exception is `notify` for the watcher (Stage 5), and even that needs approval.
- Frontend frameworks, JSX, bundlers or mandatory build steps.

## Layout

```
src/scan.rs          lexer: real comments as offsets (skips raw text, attributes, svg/math, CDATA)
src/region.rs        markers → regions; validation (unclosed, orphan, duplicate, crossing)
src/edit.rs          splice, --expect, post-validation, atomic write
src/lines.rs         line:column and unified diff (for people only)
src/json.rs          JSON escaping for --json
src/sha256.rs        SHA-256 with no dependencies
src/main.rs          CLI: regions, get, set, check
tests/cli.rs         end-to-end tests of the binary
tests/properties.rs  property tests with a deterministic generator
playground/          sample site for manual testing (see "Manual testing")
mise.toml            Rust version and tasks
```

Recognized markers: `<!-- @region ID -->`…`<!-- @end ID -->`, `<!-- @region:ID:start -->`…`<!-- @region:ID:end -->` and `<!-- copy ID from PATH -->`…`<!-- end ID -->`. Every directive is a region. A bare `end ID` (without `@`) only counts when it closes an open region.

## Commands

The Rust version is pinned in `mise.toml`. With mise:

```sh
mise run ci          # fmt check + clippy + tests: must pass before every commit
mise run test        # cargo test
mise run lint        # cargo clippy --all-targets -- -D warnings
mise run fmt         # cargo fmt (max_width = 120, see rustfmt.toml)
mise run install     # cargo install --path . (the binary the playground uses)
mise run playground  # git restore playground/ (undo manual test edits)
```

Without mise, run the same `cargo` commands directly.

## Implementation rules

- **Byte invariance:** every new write operation must go through `edit::untouched_outside` (or an equivalent check) and through post-validation (`region::parse` with no problems) **before** writing.
- **Writing** always goes through `edit::write_atomic`: temporary file in the same folder, `fsync`, `rename`.
- **Errors:** nothing is written on error. Messages say what to do, with `line:column`.
- **`--json`:** every new command needs stable `--json` output. On error: `{"ok":false,"error":"<kind>","message":...}`. This is the contract for agents and for the future MCP server (Stage 6).
- **Exit codes:** 0 ok; 1 problem or conflict; 2 usage or I/O error.
- **Tests:** every behavior change gets a test. Changes to the lexer or the editor must also keep passing `tests/properties.rs`; add new hard cases (encodings, raw-text contexts) to its generators.
- **Language:** everything in the repository is in English: code, comments, CLI messages, README and `docs/`. Reply to the user in the language they write in.

## Workflow

The project moves in stages (summarized in `docs/stage-1-research.md`):

1. ✅ Research
2. ✅ Region editing (CLI)
3. Web Components (header, footer and nav in Light DOM; widgets in Shadow DOM)
4. Dev server
5. Live reload (SSE) and `sync` for `copy` regions
6. AI integration (MCP over the `--json` contract)
7. Stabilization

For each stage, write `docs/stage-N.md` (goal, decisions, alternatives considered, structure, acceptance criteria, tests, risks) and **wait for the user's approval before moving to the next stage**.

## Manual testing

`playground/` has a sample site, hard cases (BOM, CRLF, tabs, fake markers in `<title>`, in an attribute and in `<script>`) and broken examples. `playground/README.md` has the walkthrough.

- Test from inside that folder. `git diff playground/` shows what changed and `mise run playground` (or `git restore playground/`) puts it back. **Never commit test edits to the playground.**
- `tests/cli.rs` requires `playground/site` to pass `check` and `playground/broken` to have exactly the expected problems. Change those files only on purpose, and update the test with them.
- `hypermarkup check` at the repository root exits 1 because of `playground/broken`. That is expected: point it at the folder you want to validate.

## Git

- **Identity:** the repository has `user.name ganobrega` and `user.email gnobrega.contato@gmail.com` in its local config. Do not change it and do not use the global identity.
- **Push:** over HTTPS. The repository's local credential helper always uses the `ganobrega` token from `gh` (`gh auth token -u ganobrega`), whatever `gh` account is active, so do not switch accounts. If a push still fails, `gh` has lost the `ganobrega` login: ask the user to run `gh auth login`.
- **Commit messages:** Conventional Commits (`feat:`, `fix:`, `docs:`…), in English.
- **When:** commit and push only when the user asks. Never force-push without an explicit request.
