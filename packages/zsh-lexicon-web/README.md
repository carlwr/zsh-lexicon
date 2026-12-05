# `zsh-lexicon-web` — _showcasing natural-language retrieval from [`zsh-lexicon`]'s structured zsh knowledge_

[![web app](https://img.shields.io/website?url=https%3A%2F%2Fcarlwr.github.io%2Fzsh-lexicon%2F&label=web%20app)](https://carlwr.github.io/zsh-lexicon/)
[![ci](https://img.shields.io/github/actions/workflow/status/carlwr/zsh-lexicon/ci.yml?branch=main&logo=github&label=ci)](https://github.com/carlwr/zsh-lexicon/actions/workflows/ci.yml)
[![license](https://img.shields.io/github/license/carlwr/zsh-lexicon)](https://github.com/carlwr/zsh-lexicon/blob/main/packages/zsh-lexicon-web/LICENSE)

> [!NOTE]
>
> This `README.md` file is written entirely by me, Carl, a human developer.
>
> Details: section _[`README.md` by a human, code by LLMs](#ref_ai)_

> [!TIP]
>
> The web app is live at [carlwr.github.io/zsh-lexicon][live web app].
>
> My writings _[An anecdote from the real world: agents and ML][anecdote]_ is from development within this project.

## Example

**Question:** `how to automatically accept a completion if it matches exactly`

Resulting top match:

> `REC_EXACT`
>
> ```zsh
> setopt rec_exact     # on
> unsetopt rec_exact   # off
> set -S               # on
> set +S               # off
> ```
>
> **Default in zsh: `off`**
>
> If the string on the command line exactly matches one of the possible completions, it is accepted, even if there is another completion (i.e. that string with something else added) that also matches.

> [!TIP]
>
> - You can also search on an exact token - if you type "REC_EXACT" in the search box you still get the above record as the top match.
>
> - Every record has a shareable link. It is the plan for all such links to stay live/active indefinitely.
>
> - The documentation shown is straight from the [zsh 5.9] manual, but with proper formatting applied. To achieve this, the web app uses the [`zsh-lexicon`] library.

## Privacy

There is no back-end - the search runs entirely in your own browser. Queries never leave your device.

No analytics, no cookies.

On the first page visit, your browser will download the model from the [Hugging Face Hub] and ORT-Web from [jsDelivr]. Both are version-pinned.

## Companion projects

- [`zsh-lexicon`] — a TypeScript library; creates the zsh reference
- [`zshref`] — a CLI
- [`zshref-mcp`] — an MCP server
- [`vscode-better-zsh`] — a VS Code extension

<a name="ref_ai"></a>

## `README.md` by a human, code by LLMs

This `README.md` file is written entirely by me, Carl, a human developer. Agentic tools have [not been allowed][readme-policy] to make edits, suggest phrasing or even suggest corrections to its prose, except for spelling fixes. Agentic tab-complete has been disabled. The same goes for any `README*.md` and any `SECURITY.md` within this repo.

Other than that, almost everything in this repo is written by LLMs. I-the-human have directed the development, designed the data structures and made the architectural choices. Further, I _have_ closely reviewed (at minimum:) all code related to security surfaces; to the best of my ability.

The models used, at least up until the public _0.1.0_ release, were mostly _Opus 5.x 1M_ and _GPT-{5.6..6.2}_, with dashes of _DeepSeek V4 Pro_. These models were used through [Claude Code], [Codex], [`opencode`] and occasionally [Cursor].

## APPENDIX: How does it work?

The [`zsh-lexicon`] TypeScript library provides zsh documentation in a structured, record-like shape. All documentation text is parsed from the zsh manual. The library additionally provides the documentation text with markdown formatting.

Within this sub-project, a[^record-vectors] _semantic vector_ is calculated for each of the records (_"embeddings"_) using the sentence-embedding model [`bge-small`] (33M parameters). These embeddings are pre-computed; this computation happens when the web app is deployed. The results are cached, so in reality embeddings are only computed if anything that might affect them has changed.

A user query typed into the top text box of the web app is also _embedded_ into a semantic vector. This and all subsequent computations happen in users' browsers. For calculating embeddings in a browser, _[ONNX Runtime Web]_ engine is used through the [Transformers.js] library.

With one[^record-vectors] vector for each of the records (about 1300) and a single vector for the user queries, the records are _ranked_ - the more similar a record's vector is to the user query vector, the higher the rank. For this, a standard _[cosine similarity]_ measure is used. Some additional logic is applied, e.g. so that a raw zsh token ("AUTO_CD", "REC_EXACT" etc.) typed into the text box ranks matching records the highest.

[^record-vectors]:
    In reality, _three_ vectors per record: one for the documentation text and two for metadata like the record's name, category etc. That results in _three_ similarity measures when combined with the vector of a user query. The three measures are combined (weighted - with weights also depending on the length of the documentation text) to eventually give a net _relevance score_ for the record. These are then used to _rank_ the records.

After the above, the web page shows the highest ranked records; rendered in a readable way using the markdown rendering the `zsh-lexicon` library provides.

The computations described above requires a number of choices and numerical parameters. To help with that, a simple custom terminal-based tuning dashboard is used. This is an example of its output:

```
[base override] ZL_TUNE_BASE="cat=0.04,exact_inc=0.04"

=== nlp tuning dashboard ===
[sentence]  all=0.497  train=0.495  holdout=0.540  (282 entries)
[sanity] 5/5 hold  floor≥0.7 (worst 0.932)  margin≥0.03 (worst 0.114)
[contract] 1715 bare entries, 0 failures
[mechanical] 0.950  (5754 entries)
[combined]  λ·train + (1−λ)·mech = 0.500·0.495 + 0.500·0.950 = 0.722
  holdout = overfit watch; never tune on it.

churn vs committed baseline (gross counts — a small score Δ hides large churn):
  curated train  33 moved │   4 fail→pass   4 pass→fail │ Σgain Δ +1.100 (net)
  mechanical    153 moved │  60 fail→pass  10 pass→fail │ Σgain Δ +38.382 (net)

component decomposition (lookup-map ON in all rows):
  −embed = embedder off (boosts only); −boost = boosts off (embedder only)
                 full  −embed  −boost
  cur.train     0.495   0.174   0.394
  cur.hold      0.540   0.131   0.520
  mechanical    0.950   0.930   0.596

per category — curated split vs mechanical:
  mech=mechanical  fix=cur.train  hold=cur.holdout  all=cur.both
┌──────────────────┬───────┬───────┬───────┬───────┬───────┬───────┐
│ category         │  mech │   fix │  hold │   all │ n:mec │ n:cur │
├──────────────────┼───────┼───────┼───────┼───────┼───────┼───────┤
│ arith_op         │     — │ 0.224 │ 0.200 │ 0.220 │     — │     6 │
│ builtin          │ 0.919 │ 0.340 │ 0.533 │ 0.418 │   392 │    72 │
│ comp_utility     │ 0.996 │ 0.795 │ 0.503 │ 0.665 │   220 │     8 │
│ complex_command  │ 0.957 │ 0.316 │ 0.195 │ 0.299 │    56 │    31 │
│ conditional_op   │     — │ 0.256 │ 0.578 │ 0.381 │     — │    12 │
│ glob_flag        │     — │ 0.000 │     — │ 0.000 │     — │     1 │
│ glob_qualifier   │     — │ 0.190 │ 0.126 │ 0.172 │     — │     7 │
│ history_expn     │     — │ 0.350 │ 0.509 │ 0.403 │     — │     6 │
│ job_spec         │     — │ 0.000 │     — │ 0.000 │     — │     1 │
│ keymap           │ 0.962 │ 0.834 │ 1.000 │ 0.847 │    32 │    13 │
│ mathfunc         │ 1.000 │ 0.879 │ 1.000 │ 0.913 │   235 │     7 │
│ option           │ 0.857 │ 0.582 │ 0.786 │ 0.623 │  2167 │    38 │
│ param_expn       │     — │ 0.501 │ 0.570 │ 0.522 │     — │    10 │
│ param_expn_flag  │     — │ 0.654 │ 0.563 │ 0.628 │     — │     7 │
│ precmd_modifier  │ 0.892 │ 0.547 │ 0.733 │ 0.617 │    24 │     9 │
│ process_subst    │     — │ 1.000 │ 0.001 │ 0.667 │     — │     3 │
│ prompt_escape    │     — │ 0.402 │ 0.586 │ 0.451 │     — │     8 │
│ redirection      │     — │ 0.796 │ 0.724 │ 0.770 │     — │    40 │
│ reserved_word    │ 0.922 │ 0.133 │ 0.813 │ 0.405 │   155 │     5 │
│ special_function │ 1.000 │ 0.867 │     — │ 0.867 │    40 │     6 │
│ special_param    │ 0.946 │ 0.629 │ 0.457 │ 0.610 │  1428 │    76 │
│ subscript_flag   │     — │ 0.700 │ 0.255 │ 0.477 │     — │     4 │
│ zle_widget       │ 0.996 │ 0.385 │ 0.670 │ 0.469 │  1005 │    11 │
└──────────────────┴───────┴───────┴───────┴───────┴───────┴───────┘

hard slices (mechanical; fail = expected record not #1):
  cross-cutting & overlapping (a 1-char punct id is in both)
┌──────────────────┬───────┬────────────┐
│ id slice         │ score │ fail/total │
├──────────────────┼───────┼────────────┤
│ id length 1      │ 0.729 │      30/93 │
│ id length 2      │ 0.725 │      27/81 │
│ id length 3      │ 0.983 │      5/179 │
│ id length 4      │ 0.966 │     19/350 │
│ punctuation-only │ 0.787 │      26/93 │
└──────────────────┴───────┴────────────┘
[qa] avg 43.4%, hard-check score 90.8% (held-out — never tune on this)
```

<!-- this repo -->
[live web app]: https://carlwr.github.io/zsh-lexicon/
[anecdote]: https://github.com/carlwr/zsh-lexicon/blob/main/README.md#ref_anecdote
[readme-policy]: https://github.com/carlwr/zsh-lexicon/blob/snapshot-for-readmes-0/dev-docs/readme-policy.md

<!-- companion projects -->
[`zsh-lexicon`]: https://github.com/carlwr/zsh-lexicon/tree/main/packages/zsh-lexicon#readme
[`zshref`]: https://github.com/carlwr/zsh-lexicon/tree/main/crates/zshref#readme
[`zshref-mcp`]: https://github.com/carlwr/zsh-lexicon/blob/main/crates/zshref/README-MCP.md
[`vscode-better-zsh`]: https://github.com/carlwr/zsh-lexicon/tree/main/packages/vscode-better-zsh#readme

<!-- external -->
[zsh 5.9]: https://github.com/zsh-users/zsh/tree/zsh-5.9/Doc
[`bge-small`]: https://huggingface.co/BAAI/bge-small-en-v1.5
[ONNX Runtime Web]: https://onnxruntime.ai/docs/tutorials/web/
[Transformers.js]: https://huggingface.co/docs/transformers.js
[cosine similarity]: https://en.wikipedia.org/wiki/Cosine_similarity
[Hugging Face Hub]: https://huggingface.co/
[jsDelivr]: https://www.jsdelivr.com/
[Claude Code]: https://github.com/anthropics/claude-code
[Codex]: https://openai.com/codex/
[`opencode`]: https://opencode.ai/
[Cursor]: https://www.cursor.com
