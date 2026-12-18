<div align="center">
  <h1>_hypermarkup</h1>

  <p>The HTML you write is the HTML you ship</p>
</div>

<div align="center">
  <!-- Stability -->
  <img src="https://badgen.net/badge/stability/experimental/orange" alt="Stability: experimental" />
  <!-- Rust -->
  <img src="https://badgen.net/badge/rust/1.98/b7410e?icon=rust" alt="Rust 1.98" />
  <!-- Dependencies -->
  <img src="https://badgen.net/badge/dependencies/none/green" alt="Dependencies: none" />
  <!-- License -->
  <a href="LICENSE">
    <img src="https://badgen.net/github/license/ganobrega/_hypermarkup" alt="License" />
  </a>
  <!-- Last commit -->
  <a href="https://github.com/ganobrega/_hypermarkup/commits/main">
    <img src="https://badgen.net/github/last-commit/ganobrega/_hypermarkup/main?icon=github" alt="Last commit" />
  </a>
  <!-- Stars -->
  <a href="https://github.com/ganobrega/_hypermarkup/stargazers">
    <img src="https://badgen.net/github/stars/ganobrega/_hypermarkup?icon=github" alt="Stars" />
  </a>
  <!-- Open issues -->
  <a href="https://github.com/ganobrega/_hypermarkup/issues">
    <img src="https://badgen.net/github/open-issues/ganobrega/_hypermarkup" alt="Open issues" />
  </a>
  <!-- Security issues (open issues labeled "security") -->
  <a href="https://github.com/ganobrega/_hypermarkup/issues?q=is%3Aissue+is%3Aopen+label%3Asecurity">
    <img src="https://badgen.net/github/label-issues/ganobrega/_hypermarkup/security/open?label=security%20issues" alt="Open security issues" />
  </a>
</div>

## Features

- 🌐 Native HTML
- ⚡ No build step
- 🧩 Editable regions
- 🔍 Change previews
- 🛡️ Conflict detection
- 🤖 JSON output
- 📦 Zero dependencies
- ~~🧱 Native Web Components~~ `WIP`
- ~~🖥️ Local dev server~~ `WIP`
- ~~⚡ Live reload~~ `WIP`
- ~~🔄 Sync shared sections~~ `WIP`
- ~~🧠 MCP server for AI agents~~ `WIP`

## Why should I use this?

No build step, no `dist/`, no templates. Your pages stay plain HTML, and the file in the repository is the file you serve.

HTML comments mark editable regions. People, tools and AI agents edit a region in place, and every other byte of the file stays exactly as it was: indentation, line endings, everything. Git diffs show only what really changed.

```html
<!-- @region hero -->
<h1>Software Engineering</h1>
<!-- @end hero -->
```

**I hope you enjoy!**

## Quick Start

First, install **_hypermarkup** with [mise](https://mise.jdx.dev):

`mise use -g cargo:https://github.com/ganobrega/_hypermarkup@branch:main`

Or with cargo:

`cargo install --git https://github.com/ganobrega/_hypermarkup`

Then, in a folder with HTML files:

```bash
$ hypermarkup regions
$ printf '<h1>Hello</h1>' | hypermarkup set index.html#hero --dry-run
$ printf '<h1>Hello</h1>' | hypermarkup set index.html#hero
$ hypermarkup check
```

## Documentation

- [playground/](playground/README.md): a sample site to try every command
- [How it works and why](docs/README.md)
- [docs/](docs/): design notes and decisions for each stage
- [AGENTS.md](AGENTS.md): instructions for coding agents (Codex, Claude Code)

## Inspired by

- [_hyperscript](https://hyperscript.org): readable, almost-English instructions that live right next to what they act on
- [sniplicity](https://github.com/davebalmer/sniplicity): snippets and directives written as plain HTML comments

## License

MIT © [ganobrega](https://github.com/ganobrega)
