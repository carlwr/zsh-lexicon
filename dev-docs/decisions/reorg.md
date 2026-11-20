---
audience: maintainer
read-when: reconsidering the repo's shape or its dependency arrows
---

# Reorg: one producer, leaf consumers

Decided 2026-09-11, done 2026-09-17; recorded 2026-11-20 from the reorg's records, session transcripts and the maintainer's notes. A snapshot: not updated as the repo changes. Names as of then; renamed since: `zsh-core` → `zsh-lexicon`, `zshref-rs` → `crates/zshref`, `zshref-web` → `zsh-lexicon-web`.

## Decision

Reshape the repo around one producer, `zsh-core`: every other product consumes it and is consumed by nothing in the repo — a star.

- CLI and MCP server: one Rust crate, one tool implementation, two adapters
- deleted: the tool-definitions package `zsh-core-tooldef`, the TS MCP package, the Rust NLP module
- NLP: ported to TS, inside the SPA; the SPA joins the workspace
- the extension: drops its language-model (LM) tools
- the resolver mirror: checked against a fixture `zsh-core` ships, replacing parity tests that spawned binaries

Records:

- the old shape, the plan and its full rationale: tag `pre-reorg` (`.reorg-work/`)
- the work: `pre-reorg..reorg-done^`; complete at tag `reorg-done`

## The problem

The trigger: the maintainer's frustration with "project messiness" — machinery for cross-project coupling:

- artifact freshness, double-build avoidance, illegal monorepo states
- cross-project builds guarded by environment variables
- tests for the build chains: tests testing the tests
- a root `Makefile` bridging two toolchains

The machinery was well built; the need for it was the smell. Its checks turned "unmanageable" into "just barely manageable", at a high cost.

The yardstick for a drastic change: investment now is fine if it lands somewhere non-trivially better. Re-understanding a non-natural organization is the expensive thing, so a clear structure outranks effort already spent.

## Diagnosis

Structural, not the build scripts:

- behaviour crossed the TS↔Rust boundary in both directions, with binaries spawned as the other side's oracle
- a diamond: tooldef's JSON baked in `zsh-core` facts, so `zshref-rs` consumed two producers that had to agree
- peers under a parity test nobody owned: CLI and MCP shared a parent, tooldef, owning their metadata but not their behaviour

Language crossings before and after:

```
before   TS zsh-core ──data: corpus JSON ───────────────────────────────▶ Rust zshref
         TS zsh-core ──behaviour: resolvers (mirror) ───────────────────▶ Rust zshref
         TS tooldef  ──data: tool metadata JSON ────────────────────────▶ Rust zshref
         TS tooldef  ──behaviour: tool semantics (mirror) ──────────────▶ Rust zshref
         TS tooldef  ◀──behaviour: binary as parity oracle ────────────── Rust zshref
         TS web      ◀──data: nlp index, rules, fixtures ──────────────── Rust zshref
         TS web      ◀──behaviour: ranker (mirror) ────────────────────── Rust zshref

after    TS zsh-core ──data: corpus JSON + resolver fixture ────────────▶ Rust zshref
         TS zsh-core ──behaviour: resolvers (mirror, fixture-checked) ──▶ Rust zshref
```

The principles it settled: `dev-docs/principles.md` §"Cross-project structure". The resulting shape and its invariants: `dev-docs/repo-shape.md`.

## Alternatives weighed

- keep tooldef: its diamond survives as two release assets that must agree — the messiness moves to release time
- a TS MCP fed by a Rust-emitted artifact: two behaviour implementations, so still an oracle
- the MCP as its own crate or repo over a `zshref` lib: a public lib API to semver for one consumer; three version bumps per change
- NLP kept in Rust: the query path is browser-side anyway; two languages, two embedders
- rewriting `zsh-core` in Rust: substantial; the extension and the library's audience need TS
- resolvers as data, removing the last mirror: a custom DSL, costlier than a bounded mirror checked against a fixture

## Costs accepted

- the extension's LM tools: a real loss of user value — chat in VS Code lost tools that came with the extension
  - the MCP server serves the need, installed separately
  - registering it from the extension: deferred
- tool semantics Rust-only: a future TS adapter re-implements them
- the SPA's toolchain churn enters the shared lockfile and root `qa`
- effort already spent: the four deleting commits removed about 14K lines, the Rust NLP module the largest share
  - its eval and tuning tooling: ported, not dropped

## Execution

Roughly one session per step, in order:

- tag `pre-reorg`
- the extension drops LM tools
- NLP moves to the SPA
- resolver conformance fixture
- MCP in Rust
- delete tooldef
- evaluate the stamp machinery
- docs consolidation
- npm distribution — added last; planned as out of scope

Every step that moved behaviour was gated by before/after captures — complete `--help` dumps, schemas, batch runs over pinned cases, MCP `initialize` and `tools/list`: equal, or exactly the expected diff. The fixture step found a real bug: redirections now take the longest operator (`1bb048a`).

61 commits over seven days; the working records deleted at `reorg-done`.

## Outcome

- one producer; leaves without consumers; one TS → Rust crossing, carried by data, with one bounded mirror
- gone: build-input fingerprints and their TS re-implementation; the NLP build of the binary and its separate MSRV
- the stamp machinery: evaluated, kept — `scripts/build/README.md`
- three documented repo extractions shrank to one, later dropped too: `dev-docs/decisions/no-repo-split.md`
- the rationale was dispersed into the live docs and its record deleted; this file restores the story in one place

## Revisit when

- a second behaviour crossing appears
- a TS consumer needs the tool layer
