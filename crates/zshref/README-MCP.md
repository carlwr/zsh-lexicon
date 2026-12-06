# `zshref-mcp` — _an [MCP] reference for zsh syntax_

[![ci](https://img.shields.io/github/actions/workflow/status/carlwr/zsh-lexicon/ci-rust.yml?branch=main&logo=github&label=ci)](https://github.com/carlwr/zsh-lexicon/actions/workflows/ci-rust.yml)
[![license](https://img.shields.io/github/license/carlwr/zsh-lexicon)](https://github.com/carlwr/zsh-lexicon/blob/main/crates/zshref/LICENSE)

[![npm](https://img.shields.io/npm/v/@carlwr/zshref-mcp?logo=npm)](https://www.npmjs.com/package/@carlwr/zshref-mcp)
[![MCP Registry](https://img.shields.io/badge/dynamic/json?url=https%3A%2F%2Fregistry.modelcontextprotocol.io%2Fv0%2Fservers%2Fio.github.carlwr%252Fzshref-mcp%2Fversions%2Flatest&query=%24.server.version&prefix=v&label=MCP%20Registry)](https://registry.modelcontextprotocol.io/?q=zshref)
[![crates.io](https://img.shields.io/crates/v/zshref?logo=rust)](https://crates.io/crates/zshref)
[![Homebrew](https://img.shields.io/badge/Homebrew-carlwr%2Ftap%2Fzshref-informational?logo=homebrew)](https://github.com/carlwr/homebrew-tap)

[![macOS](https://img.shields.io/badge/macOS-arm64%20%7C%20x64-informational?logo=apple)](https://github.com/carlwr/zsh-lexicon/releases?q=zshref-v&expanded=true)
[![Linux](https://img.shields.io/badge/Linux-arm64%20%7C%20x64-informational?logo=linux)](https://github.com/carlwr/zsh-lexicon/releases?q=zshref-v&expanded=true)
[![Windows](https://img.shields.io/badge/Windows-x64-informational)](https://github.com/carlwr/zsh-lexicon/releases?q=zshref-v&expanded=true)

> [!NOTE]
>
> This readme file is written entirely by me, Carl, a human developer.
>
> Details: section _[`README.md` by a human, code by LLMs](#ref_ai)_

_`zshref-mcp`_ is a **structured [zsh] (_the Z Shell_) reference**, in the shape of an [MCP] server.

_Also see: the [CLI sibling][`zshref`] of this MCP server._

`zshref-mcp` speaks JSON-RPC over stdio, letting agents query the reference. The reference itself is derived from the sources of the zsh manual.

`zshref-mcp` in the MCP registry: https://registry.modelcontextprotocol.io/?q=zshref

> [!NOTE]
>
> `zshref-mcp` has the same set of tools as its sibling, the [`zshref` CLI][`zshref`]: actually, they share most of the implementation code. The `zshref` has the richer [`README`][`zshref`] of the two - refer to that for a deeper dive on the tooling layer of both.

## Add to an agentic tool

These examples use `npx` and so needs no separate install step.

[Claude Code]: run this command in a terminal:
```sh
claude mcp add zshref -- npx -y @carlwr/zshref-mcp
```

[![Install in VS Code](https://img.shields.io/badge/VS%20Code-install%20MCP%20server-informational)][vscode-install]

_VS Code_, _Cursor_: add the following block to a file, depending on the editor:
- _VS Code_: `.mcp.json` in a workspace, or a user-global `~/.copilot/mcp-config.json`
- _Cursor_: `.cursor/mcp.json` in a workspace, or a user-global `~/.cursor/mcp.json`
```jsonc
{
  "mcpServers": {
    "zshref": {
      "type": "stdio",
      "tools": ["*"], // add for VS Code only, not Cursor
      "command": "npx",
      "args": ["-y", "@carlwr/zshref-mcp"]
    }
  }
}
```

To use with other agentic tools/MCP clients, see its own documentation (or ask it).

## ...or: install/use directly

Use one of:
```sh
brew   install carlwr/tap/zshref               # homebrew/linuxbrew [1]
npm -g install @carlwr/zshref                  # npm global install [1]
cargo  install zshref --locked --features mcp  # from crates.io
cargo binstall zshref --locked --features mcp  # from the GitHub Release

# [1]: installs both zshref and zshref-mcp
```

...or run without installing with [`npx`]:
```sh
npx -y @carlwr/zshref-mcp
```

...or download a [GitHub Release][gh-releases] (pre-built binaries for macOS arm64/x64, Linux (glibc) arm64/x64 and Windows x64).

<a name="ref_verify"></a>

_GitHub Releases_ have SHA-256 checksums and build-provenance attestation which the user can check with:
```sh
gh attestation verify <FILE> --repo carlwr/zsh-lexicon
```

## Trust surface

- ✅ self-contained binary
- ❌ [shell execution][scope-fence]
- ❌ [subprocess-spawning][scope-fence]
- ❌ [network][scope-fence]
- ❌ [filesystem writes or reads][scope-fence]
- ❌ environment reads[^env-reads]
- ❌ logs
- ❌ config files
- ❌ telemetry

[^env-reads]: exception: some `RUST_` environment variables that Rust libs might read

(Linked items: tests that back up or guard the claim.)

Tool names, description and schemas are all compiled into the binary and can't change at runtime. Other than these, responses only contain documentation text (and/or a mechanical markdown-rendering of them) vendored from the official zsh repo - there's no other 3rd party material. This should reduce the prompt-injection surface.

MCP [`ToolAnnotations`](https://modelcontextprotocol.io/specification/2025-11-25/server/tools):

```yaml
readOnly:    true
destructive: false
idempotent:  true
openWorld:   false
```
<!-- intended to be descriptive, not exact names. YAML fence just to get sensible highlighting. -->

## Why `zshref-mcp`?

This MCP differs from most other shell-flavoured MCPs[^shell-mcp-landscape] in that it never executes shell code and never reads the user's environment. It does not need and won't use any system zsh.

[^shell-mcp-landscape]: at least as of autumn of 2026

### Why not `man zshall`?

A _human_ prefers `man zsh*`: with `less` keybindings in muscle-memory, and the human capability of visually scanning large quantities of text quickly, navigation is fast.

[_Agents_/_LLMs_ benefit][agents-first] from _structured_ information. An agent using `zshref-mcp` consumes less tokens while being at least as accurate compared to trained knowledge + reaching for `man zshall | col -b | grep ..`[^agent-qa].

Note: the `zsh` manual is large; about 30k lines or 310k tokens[^zshall-size].

[^agent-qa]: These results were consistent over the mainstream LLM models as of summer 2026, on blindly written zsh-domain questions and tasks. The tests were performed with the [`agent-vivisection`] skill.

[^zshall-size]: ref.: `man zshall | col -b | tee >(wc -l) | token-count`

### Why not a CLI?

I have also released [`zshref`] — similar to `zshref-mcp` but with a CLI interface.

If you...
- ...are human, you likely prefer `man zshall` or the `zshref` CLI
- ...are writing a script, you likely prefer `zshref`
- ...want agents to make use of the structured zsh knowledge, you can either instruct them to use `zshref` or configure them to use `zshref-mcp`

## Companion projects

- [`zsh-lexicon`] — a TypeScript library; creates the zsh reference that `zshref` bundles
- [`zsh-lexicon-web`] — web app for natural-language retrieval from the zsh docs corpus
- [`zshref`] — a CLI
- [`vscode-better-zsh`] — a VS Code extension

## Q&A

_**Where does the actual documentation text come from?**_

> From the [official zsh repo][zsh-repo-docs] — from the same text that drives the `zsh` manual.
>
> This means that this project has no hand-authored zsh documentation text. Rather, the zsh documentation source is vendored, parsed and markdown-formatted mechanically (see [`zsh-lexicon`]).

_**Does the bundled reference include the full zsh manual?**_

> No — some parts, like section/subsection introductions, cannot be parsed into something lookup-friendly and therefore are not included. Further, some peripheral parts like contrib functions, completion styles and the TCP, FTP and calendar systems are left out. All syntax-like constructs, at the minimum, are included.
>
> Also see: [Categories]

_**Will the MCP perform reasonably for a higher number of batched queries?**_

> The MCP is capable of processing at least around _10k requests/second_ for the `zsh_docs` tool. `zsh_search` is a bit slower than that.

<a name="ref_build-from-source"></a>

## Build from source

```sh
git clone https://github.com/carlwr/zsh-lexicon && cd zsh-lexicon/
npm install -g corepack && corepack enable
pnpm install --frozen-lockfile
make cli                                                     # [1]
(cd crates/zshref/ && cargo build --release --features mcp)  # [2]

# [1] builds the CLI binary at crates/zshref/target/release/zshref
# [2] builds the MCP binary at crates/zshref/target/release/zshref-mcp
```

Requirements:
- Rust toolchain
- TypeScript toolchain (Node.js ≥ 22 + `corepack`)

> [!NOTE]
>
> Building from source requires a full monorepo checkout and a dual Rust + TypeScript toolchain: the bundled zsh knowledge is generated from the TypeScript side and embedded at compile time.

<a name="ref_ai"></a>

## `README.md` by a human, code by LLMs

This readme file is written entirely by me, Carl, a human developer. Agentic tools have [not been allowed][readme-policy] to make edits, suggest phrasing or even suggest corrections to its prose, except for spelling fixes. Agentic tab-complete has been disabled. The same goes for any `README*.md` and any `SECURITY.md` within this repo.

Other than that, almost everything in this repo is written by LLMs. I-the-human have directed the development, designed the data structures and made the architectural choices. Further, I _have_ closely reviewed (at minimum:) all code related to security surfaces; to the best of my ability.

The models used, at least up until the public _0.1.0_ release, were mostly _Opus 5.x 1M_ and _GPT-{5.6..6.2}_, with dashes of _DeepSeek V4 Pro_. These models were used through [Claude Code], [Codex], [`opencode`] and occasionally [Cursor].


<!-- this repo -->
[gh-releases]: https://github.com/carlwr/zsh-lexicon/releases
[scope-fence]: https://github.com/carlwr/zsh-lexicon/blob/snapshot-for-readmes-0/crates/zshref/tests/scope_fence.rs
[agents-first]: https://github.com/carlwr/zsh-lexicon/blob/main/crates/zshref/README.md#ref_agents-first
[readme-policy]: https://github.com/carlwr/zsh-lexicon/blob/snapshot-for-readmes-0/dev-docs/readme-policy.md
[Categories]: https://github.com/carlwr/zsh-lexicon/blob/main/crates/zshref/README.md#ref_categories

<!-- companion projects -->
[`zsh-lexicon`]: https://github.com/carlwr/zsh-lexicon/tree/main/packages/zsh-lexicon#readme
[`zsh-lexicon-web`]: https://github.com/carlwr/zsh-lexicon/tree/main/packages/zsh-lexicon-web#readme
[`zshref`]: https://github.com/carlwr/zsh-lexicon/tree/main/crates/zshref#readme
[`vscode-better-zsh`]: https://github.com/carlwr/zsh-lexicon/tree/main/packages/vscode-better-zsh#readme

<!-- external -->
[`agent-vivisection`]: https://github.com/carlwr/agent-vivisection
[Claude Code]: https://github.com/anthropics/claude-code
[Codex]: https://openai.com/codex/
[`opencode`]: https://opencode.ai/
[Cursor]: https://www.cursor.com
[`npx`]: https://docs.npmjs.com/cli/commands/npx
[vscode-install]: https://vscode.dev/redirect?url=vscode%3Amcp%2Finstall%3F%257B%2522name%2522%253A%2522zshref%2522%252C%2522type%2522%253A%2522stdio%2522%252C%2522command%2522%253A%2522npx%2522%252C%2522args%2522%253A%255B%2522-y%2522%252C%2522%2540carlwr%252Fzshref-mcp%2522%255D%257D
[zsh]: https://en.wikipedia.org/wiki/Z_shell
[zsh-repo-docs]: https://github.com/zsh-users/zsh/tree/master/Doc
[MCP]: https://en.wikipedia.org/wiki/Model_Context_Protocol
