# Better Zsh

[![ci](https://img.shields.io/github/actions/workflow/status/carlwr/zsh-lexicon/ci.yml?branch=main&logo=github&label=ci)](https://github.com/carlwr/zsh-lexicon/actions/workflows/ci.yml)
[![license](https://img.shields.io/github/license/carlwr/zsh-lexicon)](https://github.com/carlwr/zsh-lexicon/blob/main/packages/vscode-better-zsh/LICENSE)

[![VS Code Marketplace](https://img.shields.io/badge/dynamic/json?url=https%3A%2F%2Fcarlwr.gallery.vsassets.io%2F_apis%2Fpublic%2Fgallery%2Fpublisher%2Fcarlwr%2Fextension%2Fbetter-zsh%2Flatest%2Fassetbyname%2FMicrosoft.VisualStudio.Code.Manifest&query=%24.version&prefix=v&label=VS%20Code%20Marketplace)](https://marketplace.visualstudio.com/items?itemName=carlwr.better-zsh)
[![Open VSX](https://img.shields.io/open-vsx/v/carlwr/better-zsh?label=Open%20VSX)](https://open-vsx.org/extension/carlwr/better-zsh)

[![ubuntu](https://img.shields.io/github/check-runs/carlwr/zsh-lexicon/main?nameFilter=integration&label=ubuntu&logo=ubuntu)](https://github.com/carlwr/zsh-lexicon/actions/workflows/ci.yml?query=branch%3Amain)
[![macOS](https://img.shields.io/github/check-runs/carlwr/zsh-lexicon/main?nameFilter=extension-native%20%28macos-latest%29&label=macOS&logo=apple)](https://github.com/carlwr/zsh-lexicon/actions/workflows/ci.yml?query=branch%3Amain)
[![Windows](https://img.shields.io/github/check-runs/carlwr/zsh-lexicon/main?nameFilter=extension-native%20%28windows-latest%29&label=Windows)](https://github.com/carlwr/zsh-lexicon/actions/workflows/ci.yml?query=branch%3Amain)

> [!NOTE]
>
> This `README.md` file is written entirely by me, Carl, a human developer.
>
> Details: section _[`README.md` by a human, code by LLMs](#ref_ai)_

This extension improves the editing experience for [zsh] (_the Z Shell_) code.


## How to use

Just install the extension - nothing else is needed.

The zsh features will be active for files the editor considers to be zsh files.


## Features

- **Go-to-definition, references, rename, highlights and outline** for user-defined functions (within-file).
- **Completions** for zsh syntax.
  - Example: `setopt ..` offers completions for all zsh shell options.
- **Hovers** show the zsh documentation for any identifiable zsh syntax or special zsh identifiers.
  - The documentation shown is straight from the [zsh 5.9] manual, but with proper formatting applied. To achieve this, the extension depends on the [`zsh-lexicon`] library.
- **Snippets** for common zsh patterns.
- **Improved syntax highlighting** of zsh keywords, builtins, and more; by providing _semantic tokens_.
  - _Note:_ syntax highlighting is not a primary concern of this extension — it is _improved_ over the default, [but still non-perfect](#ref_highlighting).
- **Chat instructions** meaning that agents working on zsh files get a cheat-sheet of zsh syntax and zsh<->bash differences automatically added into context. This text is reasonably token-cheap (approx. 1000 tokens).
  - Related: [_Security_ -> _Chat Instructions_](#ref_security_chat)
- **Detection of zsh files** by some broad heuristics.
  - includes: file names ending with `.zsh` and a few other, file names of startup files like `.zshrc`, the first line being a zsh shebang / `#compdef` / `#autoload` / vim or emacs modeline, and files whose dir match known zsh-code dirs like `**/share/zsh/*/functions/**`.
- **Bracket pairs** used in zsh, including e.g. `((...))`, are advertised to VS Code so they can be matched and highlighted properly.
- **Links** on `source` / `.` paths.
- **Diagnostics (optional, opt-in)** enables syntax checking and error reporting for zsh files.
  - Caveat: often, only the presence - not the location - of reported syntax errors is useful. This is a limitation of zsh itself (the extension invokes a system zsh for this feature).

> [!TIP]
>
> You might also want to install [zshref-mcp][`zshref-mcp`], by the same author as this extension. Adding it to VS Code, or some other code editor, gives agents access to a bundled zsh reference (actually, the same reference that provide the hover docs of this extension).
>
> [![Install in VS Code](https://img.shields.io/badge/VS%20Code-install%20MCP%20server-informational)][vscode-install-mcp]

> [!NOTE]
>
> The extension works fully offline - all docs are bundled.

## New _language ID_: "`zsh`"

The extension registers a new _language ID_ "`zsh`". Features of the extension will be enabled for files associated with this language ID. There are a number of heuristics that should detect most zsh files automatically. If needed, `zsh` for an open file can be forced with the _Change Language Mode_ command.

This also means that:
- if you have existing settings for shellscripts that you want to keep for zsh files, then update `settings.json`: e.g. `"[shellscript]": { .. }` becomes `"[shellscript][zsh]": { .. }`
- extension that are active for the `shellscript` language ID won't be active for zsh scripts

<a name="ref_highlighting"></a>

## Syntax highlighting: mostly a non-feature

The extension bundles the default _bash_ TextMate grammar for syntax highlighting — the one VS Code uses for all shellscripts, including zsh. It generally gives a fair, yet far from perfect, highlighting of zsh code. _On top of that_ this extension makes use of _semantic tokens_ to improve highlighting of zsh specifically. The result is better than the VS Code stock grammar alone, but still far from perfect.

It is beyond the scope of this extension to include a zsh-optimized TextMate grammar.

**Choice of highlighting theme:** This extension will improve the highlighting of zsh files regardless of the theme used. Note however that the default VS Code themes are rather limited in what scopes they highlight. To benefit fully from the richer scoping, use a theme that highlights more ambitiously, e.g.:
- Catppuccin ([marketplace][catppuccin-marketplace], [open-vsx.org][catppuccin-open-vsx])
- XD Theme ([marketplace][xd-theme-marketplace], [open-vsx.org][xd-theme-open-vsx])

<a name="ref_security"></a>

## Security and trust surface

- ❌ [network][scope-fence]
- ❌ [filesystem writes][scope-fence] (exception: opt-in diagnostics writes a temporary private file)
- ❌ [subprocess-spawning][scope-fence] (exception: opt-in diagnostics invokes `zsh -n`)
- ❌ telemetry
- ❌ execution of zsh code

(Linked items: tests that back up or guard the claim.)

**Logging:** The extension uses the logging API of VS Code. Neither contents from opened files nor the user environment is ever leaked into the log.

**Invoking `zsh`:**
- off by default; _opt-in_ through the setting `betterZsh.zshPath`
- enabling unlocks the syntax checking feature, _all other features are available_ without invoking zsh, i.e. without any subprocess spawning
- the `betterZsh.zshPath` setting:
  - is [machine-scoped][manifest-test], meaning that it can't be set through workspace settings
  - [accepts only _absolute_ paths][settings-test]

**The _diagnostics_** feature, if enabled by opt-in, runs `zsh -n -f` on the file to syntax-check it. `-f` means that user startup files are not sourced. zsh will syntax-check the file, but will not execute any zsh code.

**Restricted Mode (Workspace Trust)** is set to **limited** for this extension. In an untrusted workspace, [a system zsh is never invoked][settings-test] regardless of the settings, meaning that the _diagnostics_ feature will stay disabled. All other features keep working.

<a name="ref_security_chat"></a>

**Chat instructions** adds a zsh cheat-sheet and the _snippet list_ into agent contexts. These files can be inspected in the repo, the installed extension or through the `.vsix` bundle. The text is restricted to printable ASCII characters and may not contain links or HTML comments; this is [checked at build time][generate-assets] and/or is [pinned with tests][generate-assets-test].

## Settings

### `betterZsh.zshPath`

Values:
- `"off"` (**default**): never invoke zsh
- empty: `zsh` from `PATH`
- a path to the `zsh` binary

### `betterZsh.diagnostics.enabled`

Values:
- `true` (**default**): syntax-check zsh files (`zsh -n` through a system zsh is used under-the-hood)
- `false`: disable syntax-checking

If the setting `betterZsh.zshPath` is `"off"` (the default), syntax checking is disabled, regardless of the `betterZsh.diagnostics.enabled` value.


## Where to get it

This extension is available through:
- [the VS Code marketplace][marketplace]
- [open-vsx.org][open-vsx]
- [GitHub releases][gh-releases] (`.vsix` file)

<a name="ref_verify"></a>

[GitHub Releases][gh-releases] have SHA-256 checksums and build-provenance attestation which the user can check with:
```sh
gh attestation verify better-zsh.vsix --repo carlwr/zsh-lexicon
```


## Reporting issues

Please use [GitHub issues][gh-issues].


## For theme authors

The semantic highlighting scopes this extension defines can be read in the file [`src/manifest/semantic-tokens.ts`][semantic-tokens.ts].


## Courtesy attribution: `shell-unix-bash.tmLanguage.json`

The extension vendors VS Code's default _shell grammar_: `shell-unix-bash.tmLanguage.json`, which is itself converted from `jeff-hykin/better-shell-syntax`. Please send any grammar improvement requests and bug reports to the [original upstream repo].

This extension copies the VS Code upstream grammar intact, except for a modification to use the zsh scope name.


## Companion projects

- [`zsh-lexicon`] — a TypeScript library; creates the zsh reference that this extension bundles
- [`zsh-lexicon-web`] — web app for natural-language retrieval from the zsh docs corpus
- [`zshref`] — a CLI
- [`zshref-mcp`] — an MCP server

<a name="ref_ai"></a>

## `README.md` by a human, code by LLMs

This `README.md` file is written entirely by me, Carl, a human developer. Agentic tools have [not been allowed][readme-policy] to make edits, suggest phrasing or even suggest corrections to its prose, except for spelling fixes. Agentic tab-complete has been disabled. The same goes for any `README*.md` and any `SECURITY.md` within this repo.

Other than that, almost everything in this repo is written by LLMs. I-the-human have directed the development, designed the data structures and made the architectural choices. Further, I _have_ closely reviewed (at minimum:) all code related to security surfaces; to the best of my ability.

The models used, at least up until the public _0.1.0_ release, were mostly _Opus 5.x 1M_ and _GPT-{5.6..6.2}_, with dashes of _DeepSeek V4 Pro_. These models were used through [Claude Code], [Codex], [`opencode`] and occasionally [Cursor].


<!-- this repo -->
[gh-releases]: https://github.com/carlwr/zsh-lexicon/releases
[gh-issues]: https://github.com/carlwr/zsh-lexicon/issues
[semantic-tokens.ts]: https://github.com/carlwr/zsh-lexicon/blob/snapshot-for-readmes-0/packages/vscode-better-zsh/src/manifest/semantic-tokens.ts
[marketplace]: https://marketplace.visualstudio.com/items?itemName=carlwr.better-zsh
[open-vsx]: https://open-vsx.org/extension/carlwr/better-zsh
[scope-fence]: https://github.com/carlwr/zsh-lexicon/blob/snapshot-for-readmes-0/packages/vscode-better-zsh/src/test/scope-fence.test.ts
[manifest-test]: https://github.com/carlwr/zsh-lexicon/blob/snapshot-for-readmes-0/packages/vscode-better-zsh/src/test/manifest.test.ts
[settings-test]: https://github.com/carlwr/zsh-lexicon/blob/snapshot-for-readmes-0/packages/vscode-better-zsh/src/test/settings.test.ts
[generate-assets]: https://github.com/carlwr/zsh-lexicon/blob/snapshot-for-readmes-0/packages/vscode-better-zsh/src/build/generate-assets.ts
[generate-assets-test]: https://github.com/carlwr/zsh-lexicon/blob/snapshot-for-readmes-0/packages/vscode-better-zsh/src/test/build/generate-assets.test.ts
[readme-policy]: https://github.com/carlwr/zsh-lexicon/blob/snapshot-for-readmes-0/dev-docs/readme-policy.md

<!-- companion projects -->
[`zsh-lexicon`]: https://github.com/carlwr/zsh-lexicon/tree/main/packages/zsh-lexicon#readme
[`zsh-lexicon-web`]: https://github.com/carlwr/zsh-lexicon/tree/main/packages/zsh-lexicon-web#readme
[`zshref`]: https://github.com/carlwr/zsh-lexicon/tree/main/crates/zshref#readme
[`zshref-mcp`]: https://github.com/carlwr/zsh-lexicon/blob/main/crates/zshref/README-MCP.md
[vscode-install-mcp]: https://vscode.dev/redirect?url=vscode%3Amcp%2Finstall%3F%257B%2522name%2522%253A%2522zshref%2522%252C%2522type%2522%253A%2522stdio%2522%252C%2522command%2522%253A%2522npx%2522%252C%2522args%2522%253A%255B%2522-y%2522%252C%2522%2540carlwr%252Fzshref-mcp%2522%255D%257D

<!-- external -->
[zsh]: https://en.wikipedia.org/wiki/Z_shell
[zsh 5.9]: https://github.com/zsh-users/zsh/tree/zsh-5.9/Doc
[original upstream repo]: https://github.com/jeff-hykin/better-shell-syntax/issues
[catppuccin-marketplace]: https://marketplace.visualstudio.com/items?itemName=Catppuccin.catppuccin-vsc
[catppuccin-open-vsx]: https://open-vsx.org/extension/Catppuccin/catppuccin-vsc
[xd-theme-marketplace]: https://marketplace.visualstudio.com/items?itemName=jeff-hykin.xd-theme
[xd-theme-open-vsx]: https://open-vsx.org/extension/jeff-hykin/xd-theme
[Claude Code]: https://github.com/anthropics/claude-code
[Codex]: https://openai.com/codex/
[`opencode`]: https://opencode.ai/
[Cursor]: https://www.cursor.com
