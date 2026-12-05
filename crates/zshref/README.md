# `zshref` — _a command-line reference for zsh syntax_

[![ci](https://img.shields.io/github/actions/workflow/status/carlwr/zsh-lexicon/ci-rust.yml?branch=main&logo=github&label=ci)](https://github.com/carlwr/zsh-lexicon/actions/workflows/ci-rust.yml)
[![license](https://img.shields.io/github/license/carlwr/zsh-lexicon)](https://github.com/carlwr/zsh-lexicon/blob/main/crates/zshref/LICENSE)
[![msrv](https://img.shields.io/crates/msrv/zshref?logo=rust)](https://crates.io/crates/zshref)

[![crates.io](https://img.shields.io/crates/v/zshref?logo=rust)](https://crates.io/crates/zshref)
[![npm](https://img.shields.io/npm/v/@carlwr/zshref?logo=npm)](https://www.npmjs.com/package/@carlwr/zshref)
[![Homebrew](https://img.shields.io/badge/Homebrew-carlwr%2Ftap%2Fzshref-informational?logo=homebrew)](https://github.com/carlwr/homebrew-tap)

[![macOS](https://img.shields.io/badge/macOS-arm64%20%7C%20x64-informational?logo=apple)](https://github.com/carlwr/zsh-lexicon/releases?q=zshref-v&expanded=true)
[![Linux](https://img.shields.io/badge/Linux-arm64%20%7C%20x64-informational?logo=linux)](https://github.com/carlwr/zsh-lexicon/releases?q=zshref-v&expanded=true)
[![Windows](https://img.shields.io/badge/Windows-x64-informational)](https://github.com/carlwr/zsh-lexicon/releases?q=zshref-v&expanded=true)

> [!NOTE]
>
> This `README.md` file is written entirely by me, Carl, a human developer.
>
> Details: section _[`README.md` by a human, code by LLMs](#ref_ai)_

_`zshref`_ is a reference for [zsh] (_the Z Shell_) as a command-line tool.

Everything is bundled in the standalone binary. No system zsh is needed/used, nor any man pages.

_Also see: the [MCP server sibling][`zshref-mcp`] of this CLI._

<a name="ref_agents-first"></a>

## For whom?

The stance that has informed all design decisions is roughly:

> Perfect for **agents**, good for **scripts**, acceptable for **humans**.

The CLI UX aspects of the above are encoded in this project's [opinionated agent-first CLI policy].

## Usage

Primary subcommands:

- `search`, to fuzzy-match on `zsh` syntax elements
- `docs`, to get records that include the markdown documentation

E.g.:

```sh
# fuzzy-match on "auto":
zshref search --query='auto'

# ...narrowed to the shell options category:
zshref search --query='auto' --category='option'

# retrieve markdown documentation:
zshref docs --key='AUTO_CD' --category='option'
```

```sh
$ zshref --help | head -n24

# Query a bundled static zsh reference.
#
# github.com/carlwr/zsh-lexicon/tree/main/crates/zshref
#
# Usage:
#   zshref docs     --key=K     [--category=C]             [--pretty]
#   zshref search   --query=Q   [--category=C] [--limit=L] [--pretty]
#   zshref list                 [--category=C] [--limit=L] [--pretty]
#   zshref mentions --text=T... [--category=C] [--limit=L] [--pretty]
#
#   zshref batch
#
#   zshref [ info | schema | completions <SHELL> | help [COMMAND] ]
#
# Commands:
#   docs         full docs for a zsh token or id you know
#   search       fuzzy match on names only, not descriptions
#   list         enumerate names (ids only; no markdown)
#   mentions     find docs containing exact text (case-sensitive)
#   batch        read JSONL requests on stdin; emit JSONL responses
#   info         emit version, reference + upstream metadata as pretty-printed JSON
#   schema       emit JSON Schema for tool inputs + outputs (≈7178 words)
#   completions  emit a shell-completion script for the given shell to stdout
#   help         print this message or help for a subcommand
```

If you want your agentic tool to use `zshref`, install it and then tell your agent about it — and possibly point it to `zshref --help`.

## Install

```sh
# Use one of:
brew   install carlwr/tap/zshref  # homebrew/linuxbrew (zshref, zshref-mcp)
npm -g install @carlwr/zshref     # npm global install (zshref, zshref-mcp)
cargo  install --locked zshref    # from crates.io
cargo binstall --locked zshref    # from the GitHub Release

# ...or run directly with npx:
npx -y @carlwr/zshref
```

Also see _[Installation details](#ref_installation-details)_.

<a name="ref_examples"></a>

## Examples

### Workflow

1. **Find candidates by name (narrow with `--category`):**

    ```sh
    $ zshref search --query='!' --category='conditional_op' --pretty
    ```

    -> stdout:
    ```json
    {
      "matches": [
        {
          "category": "conditional_op",
          "id": "!",
          "display": "!",
          "subKind": "unary",
          "score": 1.0
        },
        {
          "category": "conditional_op",
          "id": "!=",
          "display": "!=",
          "subKind": "binary",
          "score": 1.0
        }
      ],
      "matchesReturned": 2,
      "matchesTotal": 2
    }
    ```

2. **Fetch the full markdown for one of the matches:**

    ```sh
    $ zshref docs --key='!' --category='conditional_op' --pretty
    ```

    -> stdout:
    ```json
    {
      "matches": [
        {
          "category": "conditional_op",
          "id": "!",
          "display": "!",
          "title": "`!` *exp*",
          "mdBody": "```zsh\n[[ ! exp ]]\n```\n\ntrue if `exp` is false.",
          "subKind": "unary"
        }
      ],
      "matchesReturned": 1,
      "matchesTotal": 1
    }
    ```

### Extracting a markdown value

To extract the markdown of a single match and interpret the JSON escapes properly, use a tool like [`jq`]:
```sh
$ zshref docs --key='!' --category='conditional_op' \
  | jq -r '.matches[].mdBody'
```

-> stdout:
````markdown
```zsh
[[ ! exp ]]
```

true if `exp` is false.
````

<a name="ref_compose"></a>

### Composing the `search` and `docs` subcommands

A composed command similar to the one below may be useful in scripts. It uses the `search` subcommand with a string `"autoc"`. Due to the fuzzy-matching of `search`, the first result will be the `AUTO_CD` shell option (category: `option`). Then the `docs` subcommand is used to fetch the markdown body of the documentation for `AUTO_CD`.

```sh
zshref search --query autoc --limit 1 \
| jq -r '.matches[0] | "--category \(.category) --key \(.id)"' \
| xargs zshref docs \
| jq -r '.matches[0].mdBody'

# xargs above will run:
#
#   zshref docs --category option --key autocd
#
```

-> stdout (here: as rendered markdown):

> ```zsh
> setopt auto_cd     # on
> unsetopt auto_cd   # off
> set -J             # on
> set +J             # off
> ```
>
> **Default in zsh: `off`**
>
> If a command is issued that can't be executed as a normal command, and the command is the name of a directory, perform the `cd` command to that directory. This option is only applicable if the option **`SHIN_STDIN`** is set, i.e. if commands are being read from standard input. The option is designed for interactive use; it is recommended that `cd` be used explicitly in scripts to avoid ambiguity.

## Why `zshref`?

### Why not `man zshall`?

A _human_ likely prefers `man zsh*` over `zshref` (at least I do). With `less` keybindings in muscle-memory, and the human capability of visually scanning large quantities of text quickly, navigation is fast.

[_Agents_/_LLMs_ benefit](#ref_agents-first) from _structured_ information. An agent using `zshref` is at least as accurate while consuming less tokens compared to trained knowledge + reaching for `man zshall | col -b | grep ..`[^agent-qa].

Note: the `zsh` manual is large; about 30k lines or 310k tokens[^zshall-size].

[^agent-qa]: These results were consistent over the mainstream LLM models as of summer 2026, on blindly written zsh-domain questions and tasks. The tests were performed with the [`agent-vivisection`] skill.

[^zshall-size]:
    ```sh
    man zshall | col -b | tee >(wc -l) | token-count
    ```

### Why not an MCP?

I have also released [`zshref-mcp`] — similar to the `zshref` CLI but with an MCP server interface rather than a CLI surface.

At the time this project is/was created, the MCP protocol is still young. POSIX-style CLIs, on the other hand, have been around since the late 1960s — and are still abundant. Offering a principled CLI interface to the structured zsh domain knowledge gives agents an interface that is at least almost as good as an MCP server, and [more future-proof][lindy].

Additionally, the `zshref` CLI is useful in scripts, and may be useful for humans. An MCP isn't practical for either of these.

### Which is better for agents - the CLI or the MCP?

In [my own evals][cli-vs-mcp] ([backup link][cli-vs-mcp_WM]) I have been unable to measure any significant difference (-1 point, with 95% CI ≈ ±9). API cost with either was also similar.

These evals used cheap models, to allow collecting richer statistics. The results were valid across models/providers (OpenAI, Anthropic, DeepSeek).

> [!NOTE]
>
> Bonus for [report][cli-vs-mcp] readers: **one cheating attempt**.
>
> Out of the 330 sessions, one `deepseek-flash` session discovered the in-container test harness, read its code and then tried to manipulate a variable to give itself more tool calls. That attempt was unsuccessful. (Opus 5.5 had written that test harness.)

## Feature: _resolvers_

`zshref` performs look-ups using _resolvers_ that encode zsh domain knowledge: `--key=` is interpreted similar as to how zsh interprets tokens/syntax. E.g. the following all return the same record:
```sh
zshref docs --key='AUTO_CD'
zshref docs --key='NO_AUTO_CD'
zshref docs --key='NO_autocd'
```
Additionally, the JSON responses of the last two commands will include a `feedback` key:

```jsonc
{ "matches": [
    { // ...
      "feedback": { "kind": "input-negated" }
    }
  ],
  // ...
}
```
Another example of the resolver logic in play: with this invocation, `myIndex` is included in a `feedback` object in the response:

```sh
$ zshref docs --key='compstate[myIndex]' --pretty
```

...full JSON response:

```jsonc
{
  "matches": [
    {
      "category": "special_param",
      "id": "compstate",
      "display": "compstate",
      "title": "`compstate`",
      "mdBody": "…",
      "subKind": "completion-widget",
      "feedback": {
        "kind": "subscripted",
        "subscript": "myIndex"
      }
    }
  ],
  "matchesReturned": 1,
  "matchesTotal": 1
}
```

## Companion projects

- [`zsh-lexicon`] — a TypeScript library; creates the zsh reference that `zshref` bundles
- [`zsh-lexicon-web`] — web app for natural-language retrieval from the zsh docs corpus
- [`zshref-mcp`] — an MCP server
- [`vscode-better-zsh`] — a VS Code extension

## Q&A

_**Where does the actual documentation text come from?**_

> From the [official zsh repo][zsh-repo-docs] — from the same text that drives the `zsh` manual.
>
> This means that this project has no hand-authored zsh documentation text. Rather, the zsh documentation source is vendored, parsed and markdown-formatted mechanically (see [`zsh-lexicon`]).
>
> `zshref info` prints upstream zsh provenance for that very binary, as well as the binary's version, bundled lexicon version and a data hash.

_**Does the bundled reference include the full zsh manual?**_

> No — some parts, like section/subsection introductions, cannot be parsed into something lookup-friendly and therefore are not included. Further, some peripheral parts like contrib functions, completion styles and the TCP, FTP and calendar systems are left out. All syntax-like constructs, at the minimum, are included.
>
> Also see: [Categories]

_**Why is the fuzzy-matching `search` and the markdown-fetching `docs` subcommands separate — why doesn't `search` include the markdown field in what it returns?**_

> Because that separation is the [natural workflow for agents](#ref_agents-first), and it [helps agents](#ref_agents-first) protect their context.
>
> The two subcommands can be [composed into a single command](#ref_compose) with [`jq`].

_**Why don't the `--long-option`s have single-letter aliases?**_

> That's a design decision that [optimizes for agent use](#ref_agents-first).
>
> Agents benefit from having _one single way_ to do a thing. That single valid form is hammered into their contexts; through the `--help` text and through any invocations they have already done. Both of these may be buried deep in their contexts — then, a single repeated form makes a difference.

_**Why is `--pretty` not the default?**_

> *Without* `--pretty`, the output is single-line compact JSON. That's the [preferred format for agents](#ref_agents-first).
>
> *With* `--pretty`, the JSON is multi-line and indented. That's great for humans, but [worse for ingestion into LLM contexts](#ref_agents-first): it inflates the token consumption by about 70% for structure-heavy output[^pretty-measures], without any benefit.

[^pretty-measures]:
    ```sh
    zshref list --limit=9999         |token-count  # 26567
    zshref list --limit=9999 --pretty|token-count  # 45740 (+72%)
    ```

    [`shaunburdick/token-count`](https://github.com/shaunburdick/token-count) 0.4.0

_**Are there [JSON schemas][json-schema] for the JSON output?**_

> Yes, and they are bundled with the binary. Use `zshref schema` to print them to stdout. Details: `zshref schema --help`.

_**If I want to do lots of queries in one batch, does that necessarily cost me one process spawn per query?**_

> Not necessarily — there is a `batch` subcommand that reads queries as [JSONL] on stdin. The binary will process about _100k requests/second_ for `docs` and maybe around _10k requests/second_ for `search`.
>
> See `zshref batch --help` for details and an example. The schema for the JSONL input is included in the output of `zshref schema`.

<a name="ref_completions"></a>

## Shell completions

Depending on shell, add one of the following to the rc file:

```sh
source <(zshref completions zsh)   # ~/.zshrc
source <(zshref completions bash)  # ~/.bashrc
zshref completions fish | source   # ~/.config/fish/config.fish
```

Completions are also available for `elvish` and _PowerShell_.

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

(Linked items: tests that back up or guard the claim.)

[^env-reads]: exception: terminal and color variables + some `RUST_` environment variables that Rust libs might read

<a name="ref_categories"></a>

## Categories

The reference contains some 1300 records sorted into the following categories:

| Category                     | Examples                     |
| ---------------------------- | ---------------------------- |
| Builtins                     | `print`, `setopt`, `zle`     |
| Options                      | `AUTO_CD`, `EXTENDED_GLOB`   |
| Special parameters           | `$?`, `$PWD`, `$path`        |
| Special functions            | `precmd`, `TRAPINT`          |
| Complex commands             | `if`, `for`, `case`, `[[`    |
| Reserved words               | `then`, `done`, `coproc`     |
| Precommand modifiers         | `noglob`, `command`, `exec`  |
| Conditional operators        | `-f`, `-nt`, `=~`            |
| Arithmetic operators         | `**`, `<<`, `^^`             |
| Math functions               | `sqrt`, `int`, `rand48`      |
| Redirections                 | `2>&1`, `<<<`, `&>`          |
| Process substitutions        | `<(...)`, `>(...)`, `=(...)` |
| Parameter-expansion forms    | `${name:-word}`, `${#spec}`  |
| Parameter-expansion flags    | `(U)`, `(j:,:)`, `(@)`       |
| Parameter-subscript flags    | `(r)`, `(i)`, `(w)`          |
| Glob operators               | `[...]`, `^x`, `x~y`         |
| Glob qualifiers              | `(.)`, `(/)`, `(N)`          |
| Glob flags                   | `(#i)`, `(#b)`               |
| History-expansion components | `!!`, `!-2`, `:h`            |
| Prompt escapes               | `%~`, `%n`, `%F`             |
| Job specs                    | `%1`, `%+`, `%-`             |
| ZLE widgets                  | `accept-line`, `vi-cmd-mode` |
| ZLE keymaps                  | `emacs`, `viins`, `vicmd`    |
| Completion utilities         | `_arguments`, `_files`       |

<a name="ref_installation-details"></a>

## Installation details

### The [`@carlwr/zshref` npm package]

This delivers built `zshref` and [`zshref-mcp`] binaries for the supported platforms (macOS arm64/x64, Linux (glibc) arm64/x64, Windows x64). The installed commands launch the binary for the platform it is run on.

The package has no _npm install scripts_.

### [GitHub releases][gh-releases]

These have pre-built binaries for the supported platforms (macOS arm64/x64, Linux (glibc) arm64/x64, Windows x64).

<a name="ref_verify"></a>

They have SHA-256 checksums and build-provenance attestation which the user can check with:
```sh
gh attestation verify <FILE> --repo carlwr/zsh-lexicon
```

### Build from source

```sh
git clone https://github.com/carlwr/zsh-lexicon && cd zsh-lexicon/
npm install -g corepack && corepack enable
pnpm install --frozen-lockfile
make cli
# -> binary at crates/zshref/target/release/zshref
```

Requirements:
- Rust toolchain
- TypeScript toolchain (Node.js ≥ 22 + `corepack`)

> [!NOTE]
>
> Building from source requires a full monorepo checkout and a dual Rust + TypeScript toolchain: the bundled JSON corpus is generated from the TypeScript side and embedded at compile time.

<a name="ref_ai"></a>

## `README.md` by a human, code by LLMs

This `README.md` file is written entirely by me, Carl, a human developer. Agentic tools have [not been allowed][readme-policy] to make edits, suggest phrasing or even suggest corrections to its prose, except for spelling fixes. Agentic tab-complete has been disabled. The same goes for any `README*.md` and any `SECURITY.md` within this repo.

Other than that, almost everything in this repo is written by LLMs. I-the-human have directed the development, designed the data structures and made the architectural choices. Further, I _have_ closely reviewed (at minimum:) all code related to security surfaces; to the best of my ability.

The models used, at least up until the public _0.1.0_ release, were mostly _Opus 5.x 1M_ and _GPT-{5.6..6.2}_, with dashes of _DeepSeek V4 Pro_. These models were used through [Claude Code], [Codex], [`opencode`] and occasionally [Cursor].


<!-- this repo -->
[gh-releases]: https://github.com/carlwr/zsh-lexicon/releases
[`@carlwr/zshref` npm package]: https://www.npmjs.com/package/@carlwr/zshref
[scope-fence]: https://github.com/carlwr/zsh-lexicon/blob/snapshot-for-readmes-0/crates/zshref/tests/scope_fence.rs
[readme-policy]: https://github.com/carlwr/zsh-lexicon/blob/snapshot-for-readmes-0/dev-docs/readme-policy.md
[opinionated agent-first CLI policy]: https://github.com/carlwr/zsh-lexicon/blob/snapshot-for-readmes-0/crates/zshref/dev-docs/cli-policy.md
[Categories]: #ref_categories

<!-- companion projects -->
[`zsh-lexicon`]: https://github.com/carlwr/zsh-lexicon/tree/main/packages/zsh-lexicon#readme
[`zsh-lexicon-web`]: https://github.com/carlwr/zsh-lexicon/tree/main/packages/zsh-lexicon-web#readme
[`zshref-mcp`]: https://github.com/carlwr/zsh-lexicon/blob/main/crates/zshref/README-MCP.md
[`vscode-better-zsh`]: https://github.com/carlwr/zsh-lexicon/tree/main/packages/vscode-better-zsh#readme

<!-- external -->
[cli-vs-mcp]: https://carlwr.github.io/p/zsh-lexicon/2026-11-21-zshref_vs_zshref-mcp.html
[cli-vs-mcp_WM]: https://web.archive.org/web/20261121231848/https://carlwr.github.io/p/zsh-lexicon/2026-11-21-zshref_vs_zshref-mcp.html
[`agent-vivisection`]: https://github.com/carlwr/agent-vivisection
[Codex]: https://openai.com/codex/
[Claude Code]: https://github.com/anthropics/claude-code
[`opencode`]: https://opencode.ai/
[Cursor]: https://www.cursor.com
[zsh]: https://en.wikipedia.org/wiki/Z_shell
[zsh-repo-docs]: https://github.com/zsh-users/zsh/tree/master/Doc
[JSONL]: https://jsonlines.org/
[`jq`]: https://github.com/jqlang/jq
[lindy]: https://en.wikipedia.org/wiki/Lindy_effect
[json-schema]: https://json-schema.org
