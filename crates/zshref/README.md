<!-- Not maintained during pre-release dev; re-derive at release time. -->

# zshref

MCP server (`zshref-mcp`): [README-MCP.md](https://github.com/carlwr/zsh-lexicon/blob/main/crates/zshref/README-MCP.md).

> **Status: pre-release (alpha).** This crate is developed inside the [`zsh-lexicon`](https://github.com/carlwr/zsh-lexicon) monorepo. Stable install docs are not live yet; alpha crates.io packages exist for packaging validation.

A reference for zsh syntax, as a command-line tool and as a [Model Context Protocol](https://modelcontextprotocol.io) server. Ask what a token is, search the manual, or print the docs for a known element — from a terminal, a script, an agent pipeline, or an MCP-aware client. CLI tool subcommands emit one compact JSON line on stdout per invocation (pass `--pretty` for indented multi-line) — pipe into `jq` for projection. `zshref info` emits pretty-printed JSON; `zshref completions` emits its shell script on stdout instead.

## Why zshref?

Built for agents, acceptable for humans. One crate, two faces over the same parsed zsh reference: the `zshref` CLI and the `zshref-mcp` MCP server. What the CLI adds:

- **Single-file executable** — no Node, Python, or zsh at runtime; drops into containers, air-gapped CI, and minimal base images.
- **Pipes and scripts.** Parseable output stays on stdout; errors and warnings stay on stderr. Explicit help/version also uses stdout. Exit codes are stable. `zshref docs --key AUTO_CD | jq ...` is the intended shape, including for LLM agents composing through `sh`.
- **Protocol-independent.** MCP is young; POSIX CLIs have fifty years of backward-compat. Insurance against whichever agent protocol comes next.

What both share — and, for most users, the reason to pick either over `man zshall | grep`:

- **Structured, not textual.** Parsed from upstream Yodl source into typed per-category records, not regex-scraped from `man`. Every record carries its own shape; every category carries its own resolver.
- **Non-trivial resolvers.** `NO_*` negation checked against the real option names (including the `NOTIFY` / `NO_NOTIFY` edge case), single-letter option flags (`-J` / `+J`), redirection decomposition into `groupOp` + tail, parameter-expansion sig matching. The real value-add.
- **Token-efficient.** `search` and `list` return identity-only rows (no `mdBody`), `mentions` adds short snippets; only `docs` returns the rendered markdown body. The closed category enum surfaces as shell-completion values and clap `PossibleValues`, not prose — callers don't burn tokens recalling category names.
- **No trust surface.** No shell execution, no subprocess, no network, no filesystem writes, no logs, no caches, no config files, no telemetry, no environment-variable reads beyond terminal presentation — the CLI's `NO_COLOR` / `CLICOLOR_FORCE` color gates, and clap's color and help-width detection (`TERM`, `CLICOLOR`, `CI`, `COLUMNS`, `LINES`). Structurally enforced by a scope-fence test, not policy.

Primary audience: agent pipelines (Claude Code, Codex CLI, Cursor, shell-wrapped LLM flows). Humans aren't locked out, but every design trade-off picks the agent-first answer.

## What it covers

Documented zsh syntax such as options, builtins, redirections, parameter expansion, prompt escapes, and ZLE widgets. Use `zshref list`, `zshref search`, completions, or `zshref schema` to discover the current category surface.

If you need to introspect a live shell (`setopt` output, `$commands`, aliases), that is a different tool.

## At a glance

<!-- README-examples TODO: add a small dev-only harness that extracts fenced
     shell blocks below, runs them against the built binary + jq, and fails on
     output drift. For now these examples are verified by hand; jq is an
     acceptable dev-time dep. -->

```sh
# One compact JSON line by default. Pick fields with jq, or pass --pretty for indented output.
zshref docs --key AUTO_CD | jq '.matches[0] | {category, display}'
# → { "category": "option", "display": "AUTO_CD" }

# Fuzzy search + docs, piped as an agent would.
zshref search --query autoc --limit 1 \
  | jq -r '.matches[0] | "--category \(.category) --key \(.id)"' \
  | xargs zshref docs \
  | jq -r '.matches[0].mdBody' \
  | head -3

# NO_* negation resolves to the base option; `feedback` records the path taken.
zshref docs --key NO_AUTO_CD --category option | jq '.matches[0] | {display, feedback}'
# → { "display": "AUTO_CD", "feedback": { "kind": "input-negated" } }
```

## Install

Prebuilt binaries for macOS (arm64, x64), Linux (x64, arm64) and Windows (x64):

```sh
# npm: both commands, or only the MCP server
npm i -g @carlwr/zshref          # zshref + zshref-mcp
npx -y @carlwr/zshref-mcp        # the MCP server, no install (client setup: README-MCP.md)

# the GitHub Release archives, via cargo-binstall (no compile; pinned while no stable release exists)
cargo binstall zshref@0.1.0-alpha.5
```

The npm packages carry every platform's binaries; the `zshref` / `zshref-mcp` commands they install are small launchers that spawn the bundled binary for the current platform, and nothing else — the binaries themselves spawn no subprocess. Install one of the two packages globally, not both: both own `zshref-mcp`. Archives and checksums: the [releases page](https://github.com/carlwr/zsh-lexicon/releases).

From crates.io, with a stable Rust toolchain (for alpha package testing only, while no stable release exists):

```sh
cargo install zshref --version 0.1.0-alpha.5                  # the CLI
cargo install zshref --version 0.1.0-alpha.5 --features mcp   # CLI + MCP server
```

Build from source: requires the full monorepo checkout (the `zsh-lexicon` Node/pnpm workspace), because the bundled JSON reference data is generated from the TypeScript side and embedded at compile time:

```sh
git clone https://github.com/carlwr/zsh-lexicon
cd zsh-lexicon
corepack enable     # Node 25+ no longer bundles corepack: first `npm install -g corepack`
pnpm install --frozen-lockfile
make cli            # release binary at crates/zshref/target/release/zshref
(cd crates/zshref && cargo build --release --features mcp)   # adds target/release/zshref-mcp
```

Homebrew distribution is also planned, via the `carlwr/tap` tap. Once released, install via:

```sh
brew install carlwr/tap/zshref
```

## Usage

```sh
zshref --help
zshref --version

# Look up the docs for a zsh key across every category. Default output
# is one compact JSON line; pass `--pretty` for indented multi-line.
zshref docs --key AUTO_CD
zshref docs --key AUTO_CD --pretty
zshref docs --key '<<<'

# Constrain to one category (e.g. resolve `for` as a complex command,
# not as a reserved word).
zshref docs --key for --category complex_command

# `NO_*` option negation: same canonical id, plus `feedback: { kind: "input-negated" }`.
zshref docs --key NO_AUTO_CD --category option

# Fuzzy search; optionally narrow by category. Pair with `docs` for the body.
zshref search --query echo --category builtin --limit 5

# Enumerate records in a category — id-only, no `mdBody`.
zshref list --category option --limit 200

# Exact text across all records: where else a token is documented.
# Repeated --text: a record must contain every one.
zshref mentions --text '(#b)' --text '$match'

# Emit version, reference + upstream metadata.
zshref info

# Emit JSON Schema for tool inputs + outputs (codegen / programmatic
# validation only — not for human or agent reading; large, see
# `zshref schema --help`).
zshref schema

# Streaming JSONL mode for cross-language tests / IPC: one request per
# stdin line, one compact-JSON response per stdout line.
printf '%s\n' '{"tool":"zsh_docs","input":{"key":"AUTO_CD"}}' | zshref batch
```

## Exit codes

| Code | Meaning |
|------|---------|
| 0 | Well-formed invocation (including empty matches); also when stdout's reader stops early (`\| head`). |
| 1 | Unexpected internal error. |
| 2 | Bad input (unknown flag, bad `--category` value, type mismatch, missing required). |

`batch` reports per-request validation errors in-band as `{ "ok": false, ... }`
and exits 0 unless stream I/O fails.

## Shell completions

Recommended: source the generated script on shell start — one line in your rc file, no `$fpath` setup, no silently-ignored files.

```sh
# ~/.zshrc
source <(zshref completions zsh)

# ~/.bashrc
source <(zshref completions bash)

# ~/.config/fish/config.fish
zshref completions fish | source
```

For cached completions (slightly faster startup), write the zsh script to a directory already on your `$fpath` (inspect with `print -l $fpath`), named exactly `_zshref`, with `compinit` running after.

See `zshref completions --help` for other supported shells.

## More

Companion project sharing the same underlying reference: the [`better-zsh`](https://github.com/carlwr/zsh-lexicon/tree/main/packages/vscode-better-zsh) VS Code extension.

## License

MIT. See [LICENSE](./LICENSE). Third-party notices — the zsh documentation behind the embedded data, and the bundled Rust crates: [THIRD_PARTY_NOTICES.md](./THIRD_PARTY_NOTICES.md).
