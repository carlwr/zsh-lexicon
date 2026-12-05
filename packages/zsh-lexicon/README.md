# `zsh-lexicon` TypeScript library/npm package

[![ci](https://img.shields.io/github/actions/workflow/status/carlwr/zsh-lexicon/ci.yml?branch=main&logo=github&label=ci)](https://github.com/carlwr/zsh-lexicon/actions/workflows/ci.yml)
[![API docs](https://img.shields.io/website?url=https%3A%2F%2Fcarlwr.github.io%2Fzsh-lexicon%2Fdocs%2F&label=API%20docs)](https://carlwr.github.io/zsh-lexicon/docs/)
[![license](https://img.shields.io/github/license/carlwr/zsh-lexicon)](https://github.com/carlwr/zsh-lexicon/blob/main/packages/zsh-lexicon/LICENSE)

[![npm](https://img.shields.io/npm/v/@carlwr/zsh-lexicon?logo=npm)](https://www.npmjs.com/package/@carlwr/zsh-lexicon)
[![types](https://img.shields.io/npm/types/@carlwr/zsh-lexicon?logo=typescript)](https://www.npmjs.com/package/@carlwr/zsh-lexicon)
[![node](https://img.shields.io/node/v/@carlwr/zsh-lexicon?logo=nodedotjs)](https://www.npmjs.com/package/@carlwr/zsh-lexicon)
[![JSON](https://img.shields.io/github/v/release/carlwr/zsh-lexicon?filter=zsh-lexicon-v*&label=JSON&logo=json)](https://github.com/carlwr/zsh-lexicon/releases?q=zsh-lexicon-v&expanded=true)

> [!NOTE]
>
> This `README.md` file is written entirely by me, Carl, a human developer.
>
> Details: section _[`README.md` by a human, code by LLMs](#ref_ai)_

A strongly typed interface to structured zsh knowledge.

The knowledge itself is parsed from the sources of the [zsh 5.9] manual in the [upstream zsh official repo][zsh-repo-docs].

Additionally, the structured knowledge (records) are available in rendered markdown form.

This package/library powers other parts of this project:
- [a CLI][`zshref`]
- [an MCP server][`zshref-mcp`]
- [a VS Code extension][`vscode-better-zsh`]
- [a live web app][`zsh-lexicon-web`] with retrieval through natural-language search

## Install

```sh
npm install @carlwr/zsh-lexicon  # or:
pnpm add @carlwr/zsh-lexicon

# Deno:
deno add npm:@carlwr/zsh-lexicon
# (run with `--allow-read` — the vendored data is read at runtime)
```

## Usage example

```ts
import { loadLexicon } from "@carlwr/zsh-lexicon"
import { resolve } from "@carlwr/zsh-lexicon/resolver"
import { renderRecord } from "@carlwr/zsh-lexicon/render"

const lexicon = loadLexicon()

// resolve() is where a raw string meets the lexicon:
const hit = resolve(lexicon, "option", "NO_AUTO_CD")
if (!hit) throw new Error("not a zsh option")

console.log(hit.record.id)         // → autocd
console.log(hit.feedback)          // → { kind: "input-negated" }
const { title, mdBody } = renderRecord(lexicon, hit.record)
console.log(`${title}\n\n${mdBody}`)
```

After `if (!hit) throw ..` above, no further lookups or checks are needed, since after that, the compiler knows `hit` represents a valid, existing record.

---

Below we create a custom function that demands a record id within the `option` category. We then call the function with the `hit` value from the code block above.

```ts
import type { Documented } from "@carlwr/zsh-lexicon"

function optionLink(id: Documented<"option">): string {
  return `#option-${id}`
}

optionLink(hit.record.id)  // ✓
optionLink("autocd")       // ✗ compile error, even with the right string
```

---

In `zsh`, `unset` is both a shell option and a builtin so below, both `resolve()` calls will return a record. The compiler will only let us call `optionLink()` in the correct way:

```ts
const unsetOptionHit  = resolve(lexicon, "option" , "unset")
const unsetBuiltinHit = resolve(lexicon, "builtin", "unset")

if (unsetOptionHit)  optionLink(unsetOptionHit.record.id)   // ✓
if (unsetBuiltinHit) optionLink(unsetBuiltinHit.record.id)  // ✗ compile error
```

---

Some records cross-reference other records. The type of those cross-references says that the record exists and what category it belongs to. Therefore, below we can call our function with the cross-reference value directly, once we have checked that our call to `resolve()` indeed returned a record, and that the record has the optional `aliasOf` field:

```ts
const dotglobAlias = resolve(lexicon, "option", "DOT_GLOB")?.record.aliasOf
if (dotglobAlias) optionLink(dotglobAlias.target)   // ✓ → "#option-globdots"
```

## The library API

Full documentation: https://carlwr.github.io/zsh-lexicon/docs/

This library is:
- **rich in types, poor in functions**
- **pure**, **static** and **[side-effect-free][static-scope]**[^side-effects-caveats]

General structure:

- Pieces of documentation live in _records_.
  - e.g. one record for the `AUTO_CD` shell option

- Records are organized in _categories_.
  - e.g. the category `option` for the `AUTO_CD` record

- Look-up happens through category-specific _resolvers_.
  - e.g. a look-up for both `autocd` and `NO_auto_cd` will return the record for `AUTO_CD`
  - _The resolvers encode zsh domain knowledge to make life easier for consumers._

- Different _categories_ may have different _data shapes_ on top of some fields that are always shared. This is all encoded in static types.

- The _category taxonomy_ is _closed_, meaning completeness can be enforced by the compiler.

- Per-category quirks are generally hidden. Consumers generally won't need to branch on categories.

When `loadLexicon()` is called, it returns immediately without doing any work. All processing happens only later, as needed. The bundled data is processed the first time it is needed, per-category, and is cached. In other words: **behind-the-scenes, everything happens lazily on-demand per-category, with caching**.

## For non-TS consumers: JSON + schema

These are available as _[GitHub Release Assets][gh-releases]_. The data is the same as that provided by the TypeScript library. The JSON Schema encodes the structure, and to some extent, the invariants.

<a name="ref_verify"></a>

The _GitHub Release Assets_ have SHA-256 checksums and build-provenance attestation which the user can check with:
```sh
gh attestation verify <FILE> --repo carlwr/zsh-lexicon
```

## Trust surface

- ❌ [shell execution][static-scope]
- ❌ [subprocess-spawning][static-scope]
- ❌ [network][static-scope]
- ❌ [environment reads][static-scope]
- ❌ logs
- ❌ telemetry
- ❌ npm install scripts

(Linked items: tests that back up or guard the claim.)

There is a single dependency: [`@carlwr/typescript-extra`][typescript-extra] (same maintainer as this package), which itself has _no_ dependencies.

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

## Node requirement and versioning policy

All major Node.js versions that haven't reach end-of-life are supported. Currently that means Node ≥ 22.

Dropping support for a Node.js line that has reached its end-of-life is a _minor release_ of this package.

<a name="ref_ai"></a>

## `README.md` by a human, code by LLMs

This `README.md` file is written entirely by me, Carl, a human developer. Agentic tools have [not been allowed][readme-policy] to make edits, suggest phrasing or even suggest corrections to its prose, except for spelling fixes. Agentic tab-complete has been disabled. The same goes for any `README*.md` and any `SECURITY.md` within this repo.

Other than that, almost everything in this repo is written by LLMs. I-the-human have directed the development, designed the data structures and made the architectural choices. Further, I _have_ closely reviewed (at minimum:) all code related to security surfaces; to the best of my ability.

The models used, at least up until the public _0.1.0_ release, were mostly _Opus 5.x 1M_ and _GPT-{5.6..6.2}_, with dashes of _DeepSeek V4 Pro_. These models were used through [Claude Code], [Codex], [`opencode`] and occasionally [Cursor].

<!-- footnotes -->

[^side-effects-caveats]: Some bundled files are read lazily, so if [Deno] is used, `--allow-read`. There is also one function for writing the bundled data files to a given directory; this function is included to make life easier for bundlers.

<!-- this repo -->
[gh-releases]: https://github.com/carlwr/zsh-lexicon/releases
[static-scope]: https://github.com/carlwr/zsh-lexicon/blob/snapshot-for-readmes-0/packages/zsh-lexicon/src/test/static-scope.test.ts
[readme-policy]: https://github.com/carlwr/zsh-lexicon/blob/snapshot-for-readmes-0/dev-docs/readme-policy.md

<!-- companion projects -->
[`zsh-lexicon-web`]: https://github.com/carlwr/zsh-lexicon/tree/main/packages/zsh-lexicon-web#readme
[`zshref`]: https://github.com/carlwr/zsh-lexicon/tree/main/crates/zshref#readme
[`zshref-mcp`]: https://github.com/carlwr/zsh-lexicon/blob/main/crates/zshref/README-MCP.md
[`vscode-better-zsh`]: https://github.com/carlwr/zsh-lexicon/tree/main/packages/vscode-better-zsh#readme

<!-- external -->
[zsh-repo-docs]: https://github.com/zsh-users/zsh/tree/master/Doc
[Deno]: https://deno.com
[typescript-extra]: https://www.npmjs.com/package/@carlwr/typescript-extra
[zsh 5.9]: https://github.com/zsh-users/zsh/tree/zsh-5.9/Doc
[Claude Code]: https://github.com/anthropics/claude-code
[Codex]: https://openai.com/codex/
[`opencode`]: https://opencode.ai/
[Cursor]: https://www.cursor.com
