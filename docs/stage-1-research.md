# Stage 1 — Research and architecture

Status: **approved**, with the changes recorded in section 11.
Date: 2026-12-18.

The principle behind every decision below: **the HTML is the product, not a generated artifact.** Every proposal was tested against one question: "does this create a second representation of the HTML?" If it does, it was rejected or kept as an optional helper.

---

## 0. Starting point: what already exists

Two existing tools shape the decisions below.

| Project | What it does | Lesson |
|---|---|---|
| `hashi/hashi-html` (Rust, ~300 lines, no dependencies) | Fills `<!-- html-include: x.html -->…<!-- /html-include -->` **in the file itself**, idempotently, with `--check` for CI | In-place editing between markers already works and is small. Its README lists the known limits: it does not understand `<script>`/`<pre>`, has no named regions and no protection against concurrent edits |
| `ganobrega.github.io/tools/html-include` (Go, ~250 lines plus tests) | A Go port of the same idea, run with `go run` inside the site's repository | The site **switched from Rust to Go** for its own tools. The reason for that switch is the strongest evidence for the language decision (section 3) |
| The site's `mise.toml` | `miniserve` as the server, `lychee` for links | The current workflow has no live reload: that is what _hypermarkup adds |

_hypermarkup **does not start from scratch**. It generalizes `html-include`: from "copy a file between markers" to "an engine of named regions, editable by people, tools and agents, with a server and live reload".

---

## 1. Existing technologies with similar ideas

| Technology | Mechanism | Generates other HTML? | What to reuse | What to reject |
|---|---|---|---|---|
| **Server Side Includes** (Apache `mod_include`, nginx `ssi`) | `<!--#include virtual="/nav.html" -->` resolved by the server on every request | Yes, in the HTTP response. The file on disk is not what the browser sees | Directives inside HTML comments, so the file stays valid HTML | The dependency on a server. The page does not open directly in the browser (success criterion 1) |
| **Dreamweaver Templates and Library Items** (Adobe, 2000s) | `<!-- InstanceBeginEditable name="content" -->` and `<!-- #BeginLibraryItem "/Library/nav.lbi" -->`. The editor rewrites **the files themselves** when the template changes | No. The published HTML is the edited file | **The closest precedent.** Named regions in comments, batch updates in place, no `dist/`. Used in production for about 15 years | The dependency on a proprietary IDE, and the parent template as the source of truth |
| **sniplicity** (Dave Balmer, JS, MIT, 2016–2017; a Python port, `sniplicity_py`, exists) | `<!-- set -->`, `<!-- if -->`, `<!-- cut/paste -->`, `<!-- copy nav -->…<!-- end -->`, `<!-- include -->`, `--title--` variables | **Yes.** It reads `-i in` and writes `-o out`, with a `--watch` mode | The minimal syntax in comments. Its `copy … end` is, in practice, a named region | The `in → out` flow, variables and conditionals. That is a template engine inside comments: the road to "Hugo under another name" |
| **cog** (Ned Batchelder, Python) | Generates text between `[[[cog … ]]]` and `[[[end]]]` **in the file itself**, with `--check` | No | The idempotent in-place model checked in CI, like `hashi-html` | Executable code inside the comment |
| **markdown-magic, embedme, mdsh** | Blocks between comments kept in sync inside the file | No | They confirm that "region synced in place" is an established pattern | — |
| **11ty WebC, Enhance, Lit SSR** | Web Components rendered at build time or on the server | Yes | Declarative Shadow DOM as a target | The compile step |
| **LiveReload** (protocol and `livereload.js`) | WebSocket. CSS is swapped without reloading; HTML reloads the page | — | **CSS swapped without a reload**, and the simple protocol | Browser plugin, legacy protocol |
| **BrowserSync, live-server** | A server that injects a script into served HTML and notifies over WebSocket | It injects a tag into the response | Script injection **in development only** is the industry standard | Proxying, click and scroll syncing (out of scope) |
| **Vite HMR** | Hot update per module | — | The idea of updating only what changed | The module graph and the bundler |

**Conclusion:** "named regions in comments, edited in place, no build" has solid precedent (Dreamweaver, cog, `hashi-html`). What is new here is combining it with **per-region live reload** and **an API for AI agents**. No existing tool does that, but the low-level pieces exist and should be reused.

### About sniplicity

It matches the **syntax** and the spirit (comments, no heavy template engine) but differs on the central point: it **generates** its output in another folder. The idea worth keeping is `copy nav … end`, reinterpreted as a **region synced in place** (section 6.3): the block is copied into the files themselves, as `hashi-html` already does. `set`, `if`, `global` and `--var--` are **explicitly out**: they are the first step towards becoming a static site generator.

---

## 2. Open-source references

| Piece | Rust | Go | Use |
|---|---|---|---|
| Byte-preserving HTML lexer | `lol_html` (Cloudflare; streaming rewriter: untouched content passes through byte for byte) | `golang.org/x/net/html` `Tokenizer.Raw()`; `tdewolff/parse/v2/html` (lexer that exposes raw bytes) | Reference. A small custom lexer is probably enough (see 5.2) |
| DOM parser (only to validate, never to write) | `html5ever`, `tl` | `x/net/html` `Parse` | Optional validation and tests |
| File watcher | `notify` + `notify-debouncer-full` | `fsnotify` | Live engine |
| HTTP and SSE | `axum`/`hyper` (tokio) or `tiny_http` | `net/http` in the standard library (SSE is a `Flusher`) | Dev server |
| Atomic write | `tempfile::persist` | `os.CreateTemp` + `os.Rename` (standard library) | Editing engine |
| MCP | Official SDK `rmcp` | Official SDK `modelcontextprotocol/go-sdk` | AI integration (Stage 6) |
| Diff for dry runs | `similar` | `go-difflib` or external `diff` | Dry run |
| Reference tools | `miniserve` (already in use) | `caddy` (`file_server`) | Expected behavior of a static server |

---

## 3. Rust vs Go

### 3.1 Comparison against the project's criteria

| Criterion | Weight | Rust | Go | Edge |
|---|---|---|---|---|
| File I/O | High | Excellent; `&[u8]` and `Vec<u8>` make "bytes, not text" explicit | Excellent; `[]byte` in the standard library | Tie |
| File watcher | High | `notify` is mature, with a separate debouncer | `fsnotify` is mature; debouncing is ~20 lines with `time.Timer` | Tie |
| HTTP server and SSE | High | Needs tokio + axum (dozens of crates) or a hand-written server | **Standard library**: `net/http`, `http.FileServer`, native SSE | **Go** |
| Byte-preserving HTML parsing | High | `lol_html` is the best piece in either ecosystem | `Tokenizer.Raw()` is enough; a custom lexer is trivial in both | Rust, slightly |
| Byte preservation | **Critical** | The type system helps model `Span` and avoid using `String` by mistake | Discipline and tests do the job; `[]byte` does not force UTF-8 | Tie (the guarantee comes from **invariance tests**, not the language) |
| Concurrency (watcher + server + SSE clients) | High | Powerful async/tokio, at a cost in complexity | Goroutines and channels are the canonical use case | **Go** |
| Memory | Medium | Lower | Small enough (GC irrelevant at this scale) | Rust, irrelevant |
| Startup | High | ~1 ms | ~5 ms | Tie in practice |
| CLI distribution | High | Single binary; cross-compiling needs toolchains | Single binary; `GOOS=… go build`; `go run` without installing | **Go** |
| Maintenance | High | Slow compiles, more ceremony, great refactoring | Instant compiles, uniform code, easy for agents | **Go** |
| AI integration | High | Official `rmcp` | Official `go-sdk`; agents write idiomatic Go with fewer mistakes | Go, slightly |

### 3.2 Local evidence

- hashi v1 was written in Rust **with no dependencies** by choice. Under that rule, the HTTP server and SSE would have to be written by hand in Rust. In Go they come with the standard library.
- The site moved `html-include` from Rust to Go. The reason matters (decision D1): if it was "`go run` with no install step", "simpler to maintain" or "slow compiles", those reasons apply even more to this project.

### 3.3 Recommendation (superseded by section 11)

**Go.** Not for speed, but because the three heavy parts that do not involve bytes (server, SSE, watcher concurrency) come from the standard library, the only required external dependency would be `fsnotify`, and the project's own history already moved that way. The critical part (byte preservation) is a lexer of a few hundred lines that is equally safe in both languages when covered by property tests and fuzzing.

Rust remains viable. It would be the choice if the project wanted to **rewrite** HTML while streaming (where `lol_html` shines), but the proposal here is precisely **not** to rewrite.

---

## 4. Minimal architecture

One binary and one module, with internal packages that match the conceptual modules of the brief. No microservices, no multiple executables. (Written for Go; section 11.3 and `stage-2.md` describe the Rust layout.)

```
cmd/hashi/            # CLI: flag parsing, human or --json output
internal/
├── scan/             # HTML analyzer: lexer → []Token{Kind, Start, End}; finds comments,
│                     #   markers and custom elements; knows where <!-- is not a comment
├── region/           # Model: Region{ID, OpenSpan, InnerSpan, CloseSpan}, validation
├── edit/             # Editing engine: replace/insert/delete by span, hash precondition,
│                     #   atomic write, dry run (diff), undo journal
├── project/          # Core: project root, page discovery, ignores
├── serve/            # Dev server: net/http, routes, live client injection (dev only)
├── live/             # Live engine: watcher + debounce → events → SSE hub
└── agent/            # AI integration: structured operations (JSON); MCP later
client/live.js        # ~100 lines: SSE, CSS swap, reload, per-region hot update
examples/site/        # Demo site (header/footer/nav as Web Components)
docs/
```

Dependencies flow one way: `scan → region → edit → agent`, and `project → serve ← live`. `serve` does **not** depend on `edit`: the server never writes files.

### Proposed CLI (for people and agents alike)

```
regions [PATH…]                 # list regions (id, file, lines, hash)
get FILE#id                     # print a region's content
set FILE#id [--from F|-]        # replace it; --expect HASH; --dry-run prints the diff
check [PATH…]                   # validate markers; exit 1 on errors (CI, pre-commit)
sync [--check]                  # synced regions (section 6.3), successor of html-include
undo [N]                        # undo from the journal
serve [--port 8000]             # server + live reload
```

Every command can print `--json`. That is the contract Stage 6 wraps in MCP.

---

## 5. Byte preservation strategy

### 5.1 The golden rule

> The file is read as bytes and is **never** decoded, normalized or re-serialized. An edit is a *splice*: `output = original[:a] + new + original[b:]`.

No DOM parser takes part in writing. BOMs, CRLF, tabs, trailing spaces, entities, unquoted attributes and invalid HTML outside the region survive by construction.

### 5.2 A lexer, not a parser

Finding regions only needs a lexer that knows the contexts where `<!--` does **not** open a comment:

- the content of `<script>` and `<style>` (raw text);
- the content of `<textarea>` and `<title>` (escapable raw text);
- attribute values.

A marker inside `<pre>` is valid (it is a real comment there). This fixes the limit documented in `hashi-html` ("markers inside `<script>`… are treated like any other"). The lexer returns byte offsets; line and column are computed only for error messages.

### 5.3 Marker syntax

```html
<!-- @region header -->
<header>…</header>
<!-- @end header -->
```

- Shorter than `@region:header:start` / `@region:header:end`, and it repeats the id when closing, so pairing can be checked.
- Optional attributes follow the id: `<!-- @region nav sync="partials/nav.html" -->` (section 6.3).
- Ids are letters, digits, `-` and `_`, and unique within a file.
- A region's content starts at the byte after `-->` and ends at the byte before `<!-- @end`. The newlines and indentation around the markers belong to the region, predictably.

The brief's syntax (`@region:header:start`) is accepted too (decision D2).

### 5.4 Validation (`check`)

Errors: a region without a closing marker, a closing marker without an opening one, a duplicate id in the file, crossing regions (`a` opens, `b` opens, `a` closes), a malformed marker. Strict nesting (`b` entirely inside `a`) is **allowed**. Replacing the outer region replaces the inner one.

### 5.5 Write integrity

1. **Optimistic precondition:** every edit carries the `sha256` of the region the editor saw, like HTTP's `If-Match`. If the region changed on disk, the edit fails with a conflict and nothing is written. This protects against the "agent vs. person in an editor" race.
2. **Atomic write:** a temporary file in the **same folder**, `fsync`, `rename`, keeping permissions. A reader sees either the old version or the new one, never half.
3. **Post-validation:** after the splice, the file is scanned again in memory **before** the rename. If a marker would break, the edit is aborted.
4. **Invariant checked in tests and at runtime:** `new[:a] == original[:a]` and `new[len(new)-(len(original)-b):] == original[b:]`.
5. **Journal:** `.hypermarkup/journal/` keeps the previous content of every edited region, with hashes before and after, for `undo` and auditing. The folder is ignored by Git and holds no publishable HTML.
6. **Dry run:** `--dry-run` prints a unified diff and writes nothing.
7. **Git:** only the region's bytes change, so Git diffs stay minimal, and `check` works well as a pre-commit hook.

### 5.6 Tests that guarantee it

Case tables (CRLF, BOM, tabs, Latin-1, markers inside `<script>`, a file without a final newline), property tests (for N random edits, the bytes outside the spans are identical) and fuzzing of the lexer ("never panics; spans always in bounds and ordered").

---

## 6. Web Components strategy

### 6.1 The central dilemma

An empty `<site-header></site-header>` filled in by JavaScript removes repetition, but **without JS** the page has no header and no navigation. That hurts SEO, screen readers on first paint and crawlers without JS, and it causes layout shift. It also weakens criterion 1 ("opens directly in the browser" assumes real content in the file).

### 6.2 Proposal: two patterns, each in its place

| Pattern | When | How |
|---|---|---|
| **A. Light DOM enhancement** (default for structure) | Header, footer, nav: content that must exist without JS | The real HTML stays **inside** the tag: `<site-header><header><nav>…</nav></header></site-header>`. The component only adds behavior (mobile menu, `aria-current` on the active page, focus). Global CSS applies and the landmarks (`<header>`, `<nav>`) stay in the document |
| **B. Self-contained Shadow DOM component** | Interactive widgets with their own style (search, carousel, player, theme toggle) | `attachShadow`, `<template>`, `<slot>` for the author's content. Style isolation where it actually helps |

The rule of thumb: **Shadow DOM when isolation is the goal; Light DOM when the content belongs to the document.** Declarative Shadow DOM (`<template shadowrootmode="open">`) is documented as an option for Shadow DOM without JS, but it is not the default, because it duplicates the shadow markup in every page.

### 6.3 Pattern A brings repetition back: the tool handles it in place

With pattern A the header markup exists in every page. That is **intentional repetition**, in the spirit of section 4 of the brief, maintained by the tool:

```html
<site-header>
  <!-- copy header from partials/header.html -->
  <header>…</header>
  <!-- end header -->
</site-header>
```

`sync` copies `partials/header.html` into every matching region **in the files themselves**, as `html-include` and Dreamweaver's Library Items do. There is no `dist/`: the file on disk is the file served. `sync --check` fails in CI when a page is out of date.

This is **not** an include in the brief's sense (section 2.2): nothing is resolved at serve time and there is no empty placeholder. It is **batch editing** of regions that share content, the "helper for batch edits" that section 4 of the brief allows. Deliberate limits: no variables, no conditionals, no nested `sync`. `{{root}}` from v1 survives only if sites served under a sub-path need it (decision D6).

### 6.4 Loading

- Native ES modules (`<script type="module" src="/components/index.js">`), one file per component, with `customElements.define` guarded by `customElements.get`.
- Import maps only if third-party dependencies show up.
- `:not(:defined)` in CSS avoids the flash of not-yet-registered pattern-B components.
- Accessibility: pattern A inherits native semantics. In pattern B, `delegatesFocus`, roles and ARIA go on the host when needed. axe and keyboard testing come in Stage 3.

---

## 7. Live editing strategy

### 7.1 Transport: SSE

The flow is one-way (server → browser), so SSE is enough: `EventSource` reconnects on its own and the server side is simple. WebSocket would only pay off with browser-to-server commands, which are out of scope.

### 7.2 Delivering the client

In HTTP responses for HTML pages, **only under the dev server**, the server adds `<script type="module" src="/__hypermarkup/live.js"></script>` before `</body>` (or at the end if there is no `</body>`). The file on disk does not change and production gets nothing.

This is the only content change the server makes, and it is an explicit decision (D5), because it touches the rule "the server does not generate an alternative version". Alternatives considered:

- (a) the author adds the tag by hand, which pollutes production;
- (b) a browser extension, too much friction;
- (c) a Service Worker that injects the tag, more complex and still an injection.

Injection is what BrowserSync and live-server do, and it can be turned off with `--no-live`.

### 7.3 Events by kind of change

| Changed | Browser action |
|---|---|
| `.css` | Swap the `<link>`'s `href` with `?t=` (no reload; state is kept) |
| `.html` of the current page, with regions | **Per-region hot update:** the server compares old and new regions and sends `{id, html}` for the ones that changed. The client finds the `@region id`/`@end id` comments in the DOM with a `TreeWalker(SHOW_COMMENT)` (comments survive in the DOM) and swaps the nodes between them |
| `.html` outside regions, `<head>`, or a failed hot update | Full reload (safe fallback) |
| `.js` / components | Full reload (`customElements.define` cannot redefine an element) |
| Other pages | Nothing |

The MVP delivers **only** the CSS swap and the full reload. Per-region hot update is the first increment after the MVP, and the design above fits it without refactoring.

### 7.4 Watcher

The watcher watches **folders**, not files, because editors save through `rename` and the inode changes. It debounces each path for about 75 ms and ignores `.git`, `.hypermarkup`, `node_modules` and editor temp files (`*.swp`, `*~`, `4913`). Edits made by the tool itself go through the same path, so the browser sees them like any other change.

---

## 8. Risks and limits

| Risk | Impact | Mitigation |
|---|---|---|
| Formatters (Prettier, editor extensions) move or reformat markers | Broken regions | `check` as a pre-commit hook; document how to exclude `.html` from the formatter or use `<!-- prettier-ignore -->` |
| A marker inside `<script>`/`<template>`/an attribute | False positives | Context-aware lexer (5.2) with dedicated tests |
| Concurrent edits: the editor's buffer keeps the old content after an agent's edit | The person overwrites it without noticing | The hash precondition protects the tool's side; the editor's side depends on its own "file changed on disk" prompt. Document it |
| Web Components without JS, and SEO | Invisible content | Pattern A as the rule for structure (6.2) |
| Injecting the live reload script | Philosophical tension | Dev only, can be turned off, documented (D5) |
| WSL2: inotify does not work under `/mnt/c/...` | Silent watcher | Detect it and fall back to polling, with a warning. Projects under `~` (ext4) work |
| Non-UTF-8 encodings | Corrupted ids | Markers are ASCII and the splice works on bytes. Nothing to decode |
| **Scope creep into a static site generator** | Losing the point of the project | A "never" list in the agent instructions: variables, conditionals, loops, markdown → HTML, `dist/`. Every new feature answers the question at the top of this document |
| A per-region hot update breaks the state of components inside the region | Inconsistent behavior | Fall back to a reload when the region contains pattern-B custom elements |
| Two tools in the same site (`html-include` and `sync`) | Confusion | `sync` reads the old `html-include` markers (compatibility mode) and offers a migration |

---

## 9. MVP proposal

**Goal:** prove the whole loop, "edit a region, see the rest of the file untouched and the browser update", on `ganobrega.github.io` itself.

| Increment | Stage | Delivers | Acceptance |
|---|---|---|---|
| M1 | 2 | `scan`, `region`, `edit` + `regions/get/set/check` with `--json`, `--dry-run`, `--expect` | 100% of byte invariance tests pass; the lexer survives random input; the real site passes `check` |
| M2 | 3 | Example site with header, footer and nav in pattern A and one widget in pattern B | Works with JS disabled (A); keyboard navigation; no serious axe violations |
| M3 | 4 | Dev server: static files, `index.html` for folders, custom 404, correct MIME types, no caching | Serves the site exactly as `miniserve` does today (byte-for-byte responses, apart from the injected tag) |
| M4 | 5 | Watcher + SSE + `live.js`: CSS without reload, HTML/JS with reload | Saving a file updates the browser in under 300 ms; `set` triggers it too |
| M5 | 5/6 | `sync` (replaces `html-include`) + per-region hot update | `sync --check` equivalent to `html-include:check` on the site |

Out of the MVP: MCP (Stage 6, over the existing `--json` contract), `undo` with a full journal, polling fallback, Declarative Shadow DOM, benchmarks.

Each increment gets its own short document (goal, decisions, alternatives, structure, acceptance, tests, risks), as section 11 of the brief asks.

---

## 10. Decisions to approve

| # | Decision | Recommendation |
|---|---|---|
| **D1** | Language | Go (superseded: see D1′) |
| **D2** | Marker syntax | `<!-- @region id -->` … `<!-- @end id -->`, also accepting `@region:id:start/end` (superseded: see D2′) |
| **D3** | Relation to hashi v1 | A new, independent binary; `hashi-html` and the site's `html-include` are replaced by `sync` (with a compatibility mode). `hashi-vendors` stays separate |
| **D4** | Web Components | Pattern A (Light DOM + real HTML in the page + `sync`) for structure; pattern B (Shadow DOM) only for widgets |
| **D5** | Live reload client | Inject the `<script>` tag only under the dev server, and allow turning it off |
| **D6** | `{{root}}` in synced regions | Drop it and use absolute paths (`/assets/...`); keep it only if the site must work under a prefix |
| **D7** | Transport | SSE |
| **D8** | AI interface | CLI with `--json` first; MCP in Stage 6 over the same contract |
| **D9** | License | ✅ **Decided: MIT** (`LICENSE` at the root) |

---

## 11. Addendum (same day): _hypermarkup, 100% Rust

After this analysis the direction became **_hypermarkup**, inspired by sniplicity and _hyperscript and written 100% in Rust. This **replaces the Go recommendation in D1** and needed a new syntax decision.

### 11.1 The parallel with _hyperscript

| | _hyperscript | _hypermarkup |
|---|---|---|
| Where it lives | In the attribute `_="on click toggle .open"` | In the comment `<!-- copy nav from partials/nav.html -->` |
| Style | Readable, almost-English phrases | Readable, almost-English phrases (like sniplicity's `copy`, `cut`/`paste` and `include`) |
| Principle | *Locality of behaviour*: the behavior sits next to the element | *Locality of markup*: the directive sits next to the content it maintains |
| When it runs | In the browser, at runtime | In the tool, **in place**, writing to the file itself |

### 11.2 Watch out: sniplicity writes to `out/`

The sniplicity syntax stays, with **in-place** semantics: the directive comment **stays in the file** and the result is written right below it, up to `end`. Running it again changes nothing (idempotent).

```html
<!-- copy nav from partials/nav.html -->
<nav>…real content, served as is…</nav>
<!-- end nav -->
```

| sniplicity directive | In _hypermarkup | Why |
|---|---|---|
| `copy X … end`, `include file` | ✅ Become regions synced in place | That is what `hashi-html` already does |
| `cut X … end` / `paste X` | ✅ Feasible: `paste` becomes a region `<!-- paste X -->…<!-- end X -->` filled in place | Same mechanism |
| `set`, `global`, `--title--` | ⚠️ **Not as in sniplicity**: replacing `--title--` destroys the placeholder in the file, so the next run cannot find it | Works only if the value also lives in a region: `<!-- title -->Hello<!-- end title -->` |
| `if` / `if !x` | ❌ Out | It removes content from the file irreversibly, or needs an `out/`. The first step towards a static site generator |

### 11.3 Rust, revisited

With Rust, hashi v1's "no dependencies" rule stays viable:

- **Server + SSE:** `std::net::TcpListener` with one thread per connection. A dev-only HTTP/1.1 static server fits in a few hundred lines.
- **Watcher:** the `notify` crate (the only justifiable dependency) or `mtime` polling with the standard library only.
- **Injecting `live.js`:** no need for `lol_html`; finding `</body>` in the bytes is enough.
- **Lexer, splice, atomic write:** standard library, starting from `hashi-html`'s `expand.rs`.

### 11.4 Decisions

| # | Decision | Status |
|---|---|---|
| **D1′** | Language | ✅ **Rust** |
| **D2′** | Syntax | ✅ **Both, as one model.** Every directive is a region. `<!-- @region id -->`…`<!-- @end id -->` is the neutral form, without a verb, for manual and agent edits. `<!-- copy nav from partials/nav.html -->`…`<!-- end nav -->` is a region with a verb, maintained by `sync`. The lexer, validation, editing and live reload treat both the same way |
| **D10** | Repository and binary name | ✅ Repository renamed to **`_hypermarkup`**; binary `hypermarkup` |
| **D11** | `set`/variables | ⏸️ Deferred. Decided later, outside the MVP |
