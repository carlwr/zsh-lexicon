---
audience: maintainer
read-when: designing the crate's tools, adapters, schemas or CLI
---

# Design — `zshref`

Crate-owned rationale; lexicon, resolvers and the TS↔Rust mirror: root `dev-docs/design.md`.

## Schemas

- Each tool's `inputSchema` and `outputSchema` are generated beside its implementation (`src/tools/schema.rs`).
- `subKind` enums and the record total come from the loaded lexicon; the feedback schema from `index.json`.
- Cross-cutting "co-released schema precision" rationale: root `dev-docs/principles.md`.
- Drift guards, at test time:
  - `outputSchema` — integration tests validate CLI and MCP responses against it (`tests/common/`)
  - `inputSchema` — probed per field against the typed `Input` decode (`src/tools.rs` tests)

Per MCP spec, tools register `outputSchema`; responses carry `structuredContent` for schema-aware clients and JSON in `content[0].text` for legacy ones.

## Adapters of the shared tool surface

Two adapters over the same `ToolSet`: the CLI and the MCP server. Judge changes as for unknown further adapters.

Adapters walk the tool set (`src/tools.rs`) and dispatch through it; nothing else — one shared request path, `Tool::call`.

Structural lock on the tool layer (the spec for its own claim): **scope fence** — `tests/scope_fence.rs`.

Tools are intent-split — lookup with markdown body, fuzzy discovery, enumeration, literal-text mentions — and stay separate: "search with no query" would be a silent footgun. A uniform output envelope keeps adapters simple. Per-tool surface: `src/tools/prose.rs`.

Rejected alternatives:

- mega-tool with a `kind` enum
- one tool per category

One crate with a lib target and two bins; rejected shapes:

- the MCP as its own crate or repo over a `zshref` lib: a public lib API to semver for one consumer; three version bumps per change
- a TS MCP fed by a Rust-emitted metadata artifact: two behaviour implementations, so an oracle is still needed
- prose and limits as committed YAML + JSON Schema: one consumer once the MCP is Rust; constants and strings in Rust are the source

MCP throughput trails `zshref batch` — a benchmark once showed roughly 3–10× on `zsh_docs`, from per-message overhead in rmcp and its stdio transport. Writing stdout inline, bypassing `rmcp::transport::stdio()`, recovered only part of the gap; rejected: tens of lines of workaround for a gap unnoticeable at agent pace.

## `zsh_docs` takes `key`, not `id`

`key` is resolver input — raw tokens and surface forms (`AUTO_CD`, `> word`) as well as ids.

Ids round-trip: a returned `id` fed back as `key` with its `category` returns exactly that record (`tests/cli_invariants.rs`); unscoped, the resolver walk may decline it (history word designators, modifiers).

## `zsh_docs`: `otherCategories` on a scoped miss

A `category` miss lists the walk's hits as entries — category, id, display; no body.

- a scoped miss is ambiguous — the key may match elsewhere; the walk says where, at no extra call
- no list means the unscoped walk finds nothing too, not "undocumented": the walk declines some scoped hits (bare history modifiers)
- a structured fact, not advice — the shape of `zsh_mentions`' `alsoSearched`
- `matches` stays scoped: an empty one still means "not in this category"
- rejected: falling back into `matches` — silent widening; a membership check (`echo` as an `option`) would read a hit

## Fuzzy search rationale

`zsh_search` walks four tiers — exact → resolver → prefix → fuzzy.

- Earlier tiers score `1.0`; fuzzy is `< 1.0` — the tier is recoverable from the score (`src/tools/search.rs`).
- Id-only tools (`zsh_search`, `zsh_list`) omit rendered markdown; compose with `zsh_docs` for bodies.

Why fuzzy at all:

- Lexicon spelling of identities can drift benignly — fuzzy decouples agent intent from exact strings.
- Option shapes vary (`no_errreturn` vs `NOERRRETURN`). Resolver handles the category-specific cases; fuzzy covers the rest.

## `zsh_mentions`: literal text

Where else a token is documented, beyond its own record. A complement to the structured tools, not a relevance engine; `zsh_docs` stays the entry point.

- **Exact, case-sensitive substring** — every hit is explainable, nothing to tune; phrases rarely match, since markup sits between words.
- **Repeated `text` means AND** — narrows, as `category` does; OR is separate calls.
- **Option-name widening**, per term (`ksharrays` → `KSH_ARRAYS`):
  - option name forms only, to the canonical display name only
  - skipped when the text names a non-option record
  - echoed in `alsoSearched`: the response shows what was searched
- **`hits`, not a score** — a count is all literal matching can honestly claim.
- **Snippets, not bodies** — at most two per record; the body is one `zsh_docs` call away.
- **Default `limit` 10**, below the other tools' default — snippet rows cost more; a preliminary eval found the wanted record within ten in 94% of calls.

---

## CLI as a consumer

External coverage:

- `README.md`
- `dev-docs/data-sync.md`
- `dev-docs/cli-policy.md`

Rust, not a TS CLI: several TS CLI frameworks were tried and each fought `--help` quality; clap did not. A small, fast, self-contained binary is the product for a tool agents invoke hundreds of times per session; single-binary TS routes give large binaries and slow startup. The experiments and reasons in full: root `dev-docs/decisions/rust-cli.md`.

The tool set keeps the marginal cost of "another adapter" low — the CLI assembles its `clap::Command` by walking it (`src/cli.rs`), tool and field prose included.

Cross-adapter notes:

- **Lexicon metadata** — `zshref info`; MCP `initialize` carries only the suite preamble (`instructions`) and the crate version.
- **`zshref schema`** — one bundle, no per-tool subcommand: that would fight clap conventions.
- **Output framing** — one JSON value per response (per request in `batch`), not one line per match:
  - `matchesTotal` and the shared `outputSchema` need the whole envelope
  - overrides `dev-docs/cli-policy.md`'s line-per-record SHOULD
- **Maintenance posture**:
  - re-vendor cadence measured in years
  - no runtime plugins
