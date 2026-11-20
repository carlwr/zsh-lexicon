---
audience: maintainer
read-when: reconsidering the CLI's language or framework
---

# Rust and clap for the CLI

Decided 2026-04-21; recorded 2026-11-20 from the commits, the experiments' code and the maintainer's notes. A snapshot: not updated as the repo changes.

## Decision

The CLI is Rust on clap, though the lexicon and resolvers it serves are TypeScript. Accepted: a TS → Rust language crossing.

- the TS experiments and the Rust port, side by side: tag `ts-cli-experiments`
- the TS CLIs' deletion: the commit after it

## The bar

A framework-neutral CLI policy, written while the TS experiments ran — with agents, its central parts hand-authored by the maintainer — judged each implementation. First `CLI-VISUAL-POLICY.md`; today `crates/zshref/dev-docs/cli-policy.md`. Its first version's core:

- streams: stdout for machine output only; help, errors and warnings on stderr; `NO_COLOR`; exit codes 0/1/2
- `--help` layout: wrapped lines keep their indentation, or the text stays within 80 columns
- `--help` content: a truthful usage line, uppercase placeholders, required markers, examples
- subcommands: short lowercase briefs; no repeated version line

A later revision moved explicitly requested help and version output to stdout.

## The experiments

TS implementations preserved at the tag, each with `--help` tests against the policy:

- cliffy — got furthest; patched for:
  - description wrapping, done by hand
  - enum hints overflowing the help column
  - a version line on every subcommand
  - a usage tokenizer that splits `[--flag VALUE]`
  - help and version on stdout
  - piped `--help` truncated by an exit before stderr drained
  - validation errors mapped to exit code 2 by hand
- @stricli/core — the same categories of patches, and policy rules it could not express without forking:
  - root help and version fixed to stdout
  - negative exit-code sentinels
  - its own color variable instead of `NO_COLOR`

A survey of a dozen further npm frameworks named commander the best remaining TS option.

The finding: two frameworks needed near-identical patches — wrapping, streams, enum dumps, exit codes. The maintainer's reading: CLI frameworks with clap's maturity on `--help` quality are not a strength of the npm ecosystem — a judgement against this policy's bar, not a survey result.

With clap the accommodations were few and local — one small handler for the help and version streams, a few builder settings — none a patch layer around the framework.

## Reasons

- _`--help` quality with little framework-fighting_: clap wraps help to the terminal width as the policy wants; the rest took a few local settings
- _crossing over fighting_: a language crossing handled properly costs less than fighting a framework on every help-text change
- _shell completions_: generated for zsh, bash, fish and more; closed-set enums become completion values — discovery by tab, for agents too
- _one self-contained binary_: no Node runtime; small; usable air-gapped; built to last years without upkeep
- _startup and speed_: agents invoke the tool hundreds of times per session; single-binary TS routes give larger and slower binaries considered a negative at least on the margin
- _signal_: a Rust CLI reads to its users as a quality marker

## Alternatives weighed

- cliffy, patched: every fix a workaround against the framework, re-fought on upgrades
- commander, the survey's pick: not built; the two frameworks built had shown the fights were shared
- a TS CLI compiled to a single binary: larger and slower binaries, a negative at least on the margin
- rewriting the lexicon library in Rust, removing the crossing: substantial; the extension and the library's audience need TS

## Consequences

- the crossing: lexicon data embedded in the binary; the resolvers mirrored in Rust, checked against a fixture the library ships
  - principles: `dev-docs/principles.md` §"Cross-project structure"
  - mechanics: `crates/zshref/dev-docs/data-sync.md`
- building from a clone needs both toolchains; installing a release does not
- the shape that grew around the crossing — TS tool definitions consumed by Rust, later binaries as parity oracles — accumulated the coupling the reorg removed: `dev-docs/decisions/reorg.md`
- the MCP server later joined the CLI in one crate: one tool implementation, two adapters
- the policy outlived the experiments: it governs the Rust CLI, and grew a section on which framework fights are worth picking

## Revisit when

- a TS framework meets the policy unpatched, and TS single-binary builds close the size and startup gap
