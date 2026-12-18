# All you need to know about _hypermarkup

This page explains how _hypermarkup works and why it works that way. The detailed notes for each stage of the project are linked at the end.

## Introduction

_hypermarkup was born from a simple wish: to write a website in plain HTML and publish exactly that HTML, with no build step, no `dist/` folder and no template language in between.

Static site generators and frameworks solve repetition by keeping a second version of every page (templates, partials, components) and compiling it into the HTML that gets published. The file you edit is never the file you ship. _hypermarkup takes the opposite path: **the HTML is the product, not a generated artifact.**

That raises a question: if nothing is compiled, how do people, tools and AI agents change a shared header, a list of projects or a paragraph without rewriting whole files? The answer is **regions**.

## What are the characteristics?

- No build step and no `dist/`: the file in the repository is the file you serve;
- Pages open directly in the browser, before and after any edit;
- Editable regions marked with plain HTML comments;
- Surgical edits: only the bytes inside a region change, everything else stays byte for byte;
- Safe for automation: atomic writes, conflict detection, dry runs and `--json` output for AI agents;
- A single binary with no dependencies.

## Regions

A region is the content between two HTML comments:

```html
<!-- @region hero -->
<h1>Software Engineering</h1>
<!-- @end hero -->
```

Three forms are accepted, and they all mean the same thing to the engine:

| Opening | Closing | Meant for |
|---|---|---|
| `<!-- @region ID -->` | `<!-- @end ID -->` | Manual and agent edits |
| `<!-- copy ID from PATH -->` | `<!-- end ID -->` | Content kept in sync with a shared file (the `sync` command is planned) |
| `<!-- @region:ID:start -->` | `<!-- @region:ID:end -->` | The syntax from the original brief |

Regions may nest but not cross, and an id is unique within a file. Because markers are comments, browsers ignore them and the page stays valid HTML.

## How it works

The engine has three layers. Each one only reads what the previous one produced, and only the last one ever writes.

### Lexer

The lexer (`src/scan.rs`) walks the file **as bytes** and returns the position of every real HTML comment. It is not a parser: it knows only enough HTML to avoid being fooled by text that merely looks like a comment.

```mermaid
flowchart LR
    A[File bytes] --> B{Next tag}
    B -->|comment| C[Record its byte range]
    B -->|script, style, textarea, title| D[Raw text: skip to its end tag]
    B -->|any other tag| E[Skip it, respecting quoted attributes]
    B -->|doctype or CDATA| F[Skip it]
    C --> B
    D --> B
    E --> B
    F --> B
```

So `<script>let s = "<!-- @region x -->";</script>` and `<p title="<!-- @region x -->">` do **not** create regions, and `<svg><title/></svg>` does not swallow the rest of the page.

### Regions

The region layer (`src/region.rs`) reads the comments' text, recognizes markers and pairs them with a stack. It reports every structural problem with its position: a region never closed, an `@end` with no opening, a duplicate id, regions that cross, a malformed marker.

A bare `end ID` only counts when it closes an open region, so ordinary comments such as `<!-- end of header -->` are left alone.

### Editing

The editing layer (`src/edit.rs`) replaces the content of one region. It never writes until every check has passed:

```mermaid
sequenceDiagram
    participant CLI as hypermarkup set
    participant Edit as Editing
    participant Disk

    CLI->>Disk: Read the file (bytes)
    CLI->>Edit: Replace region "hero" with new content
    Edit->>Edit: Find regions, refuse if the file already has problems
    Edit->>Edit: With --expect, refuse if the region changed since it was read
    Edit->>Edit: Splice before + new content + after
    Edit->>Edit: Assert the bytes outside the region are identical
    Edit->>Edit: Scan the result again, refuse if a marker would break
    Edit->>Disk: Read the file again, refuse if it changed meanwhile
    Edit->>Disk: Write a temporary file, fsync, rename over the original
    Edit->>CLI: Old and new sha256 of the region
```

If any step fails, the file on disk is untouched.

## Why it works this way

### Why comments?

Comments are the one place in HTML where you can write anything without changing what the browser renders. They survive every editor, every server and the DOM itself (the browser keeps them as comment nodes, which a future live reload can use to update a single region). Server Side Includes, Dreamweaver templates, cog and [sniplicity](https://github.com/davebalmer/sniplicity) all used comments for the same reason.

### Why not templates or includes?

An include is a placeholder: the page holds `<!-- include nav.html -->` and someone has to resolve it before the page is complete. That is a second representation of the HTML again. In _hypermarkup the real content always lives in the page. A `copy` region holds the full copy of the shared block, and the tool updates every copy in place. The file is always complete and always servable.

For the same reason there are no variables, conditionals or loops. They are where a tool quietly becomes a static site generator.

### Why bytes instead of a parser?

A DOM parser understands HTML perfectly, and that is the problem: to write the file back it serializes its own understanding, which normalizes quotes, whitespace, entities and line endings across the whole document. A one-word edit becomes a diff of every line.

Working on bytes makes the guarantee simple and testable: the output is `before + new content + after`, and `before` and `after` are compared with the original before anything is written. BOMs, CRLF, tabs, unusual encodings and even invalid HTML outside the region survive by construction.

### Why sha256 and `--expect`?

An agent and a person can edit the same file at the same time. `--expect` works like HTTP's `If-Match`: the caller says which version of the region it read, and the edit is refused if the region changed since. The hash covers the region, not the whole file, so an edit elsewhere in the page is not a conflict.

### Why atomic writes?

A crash or a full disk in the middle of a write would leave half a page. Writing to a temporary file in the same folder and renaming it over the original means a reader always sees either the old page or the new one.

### Why Rust and no dependencies?

The critical part of the project is preserving bytes, and Rust's `&[u8]` makes "bytes, not text" explicit in every function. The whole engine fits in the standard library, so the tool is a single small binary that installs anywhere and has no supply chain to audit.

## Roadmap

| Stage | What | Status |
|---|---|---|
| 1 | Research and architecture | ✅ [stage-1-research.md](stage-1-research.md) |
| 2 | Region engine and CLI (`regions`, `get`, `set`, `check`) | ✅ [stage-2.md](stage-2.md) |
| 3 | Native Web Components (header, footer, nav) | Next |
| 4 | Dev server | Planned |
| 5 | Live reload and `sync` for `copy` regions | Planned |
| 6 | AI integration (MCP over the `--json` contract) | Planned |
| 7 | Stabilization | Planned |

To try everything described here, see the [playground](../playground/README.md).
