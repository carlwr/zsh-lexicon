// MIRRORED-IN: crates/zshref/src/resolver.rs

/**
 * @module
 * Resolver layer: untrusted raw user-code text → lexicon identity, plus
 * feedback when the normalization was lossy.
 *
 * `resolve(lexicon, cat, raw)` is the sole sanctioned brand-boundary crossing
 * for raw strings: direct lexicon-key lookup first, then the category's
 * resolver — per-category, lexicon-aware parsing with two durable jobs:
 *
 * - Close the gap between live zsh syntax and lexicon identity. Option lookup
 *   is the canonical case: zsh ignores underscores, treats a leading
 *   `NO_`/`NO` as negation and names options by single-letter flags, so
 *   `auto_cd`, `NO_AUTO_CD`, `au_to_cd` and `-J` all identify the same
 *   documented option record.
 * - Bridge documentation chunk shape. Some upstream zsh sections document a
 *   family as operator + form, not one record per surface operator. Redirection
 *   records, for example, are keyed by signatures like `>& number`, `>& -`,
 *   and `<<[-] word`; resolving `2>&1` or `<<EOF` therefore has to identify
 *   the operand shape before it can name a doc record.
 *
 * Template-like categories follow the same identity rule: the resolver maps a
 * live token to the documented template record (`!42` → `!n`,
 * `TRAPINT` → `TRAPNAL`) while the direct step keeps exact keys
 * round-tripping (`!n`, `TRAPNAL`, `%number`).
 *
 * The hit carries the resolved record and feedback for lossy normalization
 * (`setopt NO_AUTO_CD` resolving to `autocd` discards the `NO_` prefix that
 * carries semantic meaning); the `Documented<K>` brand itself stays
 * identity-only. One parametric entry rather than per-category APIs:
 * dispatch lives in the resolver table, so consumers never branch on the
 * category.
 */

import { escapeRegExp, isDefined, isSingle } from "@carlwr/typescript-extra"
import { redirSlugFromSig } from "./brands.ts"
import type { Lexicon } from "./lexicon.ts"
import { normalizeOptName } from "./normalize-option.ts"
import {
  classifyOrder,
  type DocCategory,
  type DocRecordMap,
  docCategories,
} from "./taxonomy.ts"
import type { RedirectionDoc } from "./types.ts"

// --- Resolvers --------------------------------------------------------------

type Resolver<K extends DocCategory> = (
  lexicon: Lexicon,
  raw: string,
) => ResolvedHit<K> | undefined

/**
 * The hit for `id` when `lexicon[cat]` has it — membership check and record
 * fetch in one, so no resolver answers an id the lexicon lacks. `id` is
 * looked up as given: callers normalize. Centralizes the brand-peel cast
 * needed when `cat` is generic.
 */
function hitAt<K extends DocCategory>(
  lexicon: Lexicon,
  cat: K,
  id: string,
  feedback?: ResolverFeedback,
): ResolvedHit<K> | undefined {
  const record = (lexicon[cat] as ReadonlyMap<string, DocRecordMap[K]>).get(id)
  if (record === undefined) return undefined
  return feedback ? { record, feedback } : { record }
}

/** Resolver for categories whose raw-to-key mapping is a trim. */
function simpleResolver<K extends DocCategory>(cat: K): Resolver<K> {
  return (lexicon, raw) => hitAt(lexicon, cat, raw.trim())
}

/**
 * Envelope for resolvers whose raw-to-key step is a pure string projection:
 * trim → match → lexicon lookup. `matchKey` returns `undefined` to opt out.
 */
function resolveByKey<K extends DocCategory>(
  lexicon: Lexicon,
  cat: K,
  raw: string,
  matchKey: (t: string) => string | undefined,
): ResolvedHit<K> | undefined {
  const t = raw.trim()
  if (!t) return undefined
  const key = matchKey(t)
  if (!key) return undefined
  return hitAt(lexicon, cat, key)
}

/**
 * Redirection resolver. Decomposes a raw token (`"1>&2"`) into group-op +
 * tail. Candidates are the records whose group-op is the longest prefix of
 * the token — zsh lexes the longest operator, so `>&` never falls back to
 * `>` — and the user-input tail shape against each doc's literal tail word
 * ("number", "word", `-`, `p`, ...) picks one of them.
 */
function resolveRedir(
  lexicon: Lexicon,
  raw: string,
): ResolvedHit<"redirection"> | undefined {
  return (
    // Sig-form close-variant: doc sig (`> word`) → id (`>_word`).
    hitAt(lexicon, "redirection", redirSlugFromSig(raw.trim())) ??
    resolveByKey(lexicon, "redirection", raw, t => matchRedirKey(lexicon, t))
  )
}

/** Literal tail word from a doc sig ("number" / "word" / "-" / "p" / ""). */
function docTail(sig: string, groupOpLen: number): string {
  return sig.slice(groupOpLen).trimStart()
}

function matchRedirKey(lexicon: Lexicon, t: string): string | undefined {
  const text = t.replace(/^[0-9]+/, "")
  const docs = [...lexicon.redirection.values()]
  const longest = Math.max(
    0,
    ...docs.map(doc => groupOpPrefixLen(doc.groupOp, text)),
  )
  if (longest === 0) return undefined
  const hit = docs.filter(
    doc =>
      groupOpPrefixLen(doc.groupOp, text) === longest &&
      redirTailMatches(doc, text.slice(longest)),
  )
  return isSingle(hit) ? hit[0].id : undefined
}

/** Length of `groupOp` as a prefix of `text`, 0 when it is none; `<<[-]` stands for `<<-` or `<<`. */
function groupOpPrefixLen(groupOp: string, text: string): number {
  const ops = groupOp === "<<[-]" ? ["<<-", "<<"] : [groupOp]
  return ops.find(op => text.startsWith(op))?.length ?? 0
}

function redirTailMatches(
  { sig, groupOp }: RedirectionDoc,
  tail: string,
): boolean {
  const pat =
    groupOp === "<<[-]"
      ? String.raw`\s*\S.*`
      : redirTailPattern(groupOp, docTail(sig, groupOp.length))
  return new RegExp(`^${pat}$`, "s").test(tail)
}

function redirTailPattern(groupOp: string, tail: string): string {
  if (tail === "number") return String.raw`\s*\d+`
  if (tail === "-" || tail === "p") return String.raw`\s*${escapeRegExp(tail)}`
  if (tail !== "word") return ""
  return groupOp === ">&" || groupOp === "<&"
    ? String.raw`\s*(?!(?:\d+|-|p)$)\S.*`
    : String.raw`(?:\s*\S.*)?`
}

/**
 * History resolver. An expansion composes `<event>[:<word>][:<modifier>…]`;
 * a token names one record:
 *
 * - led by an event designator: that event (`!42` → `!n`), whatever word
 *   designators and modifiers follow — the tail is not validated (`!42:p` →
 *   `!n`; `!$` → `!`, the event-less form)
 * - led by `:`: one word designator or modifier, in the form zsh writes it
 *   after an event, in `${name:…}` and in `*(:…)` (`:h2` → `h`, `:2-$` →
 *   `x-y`); a chain (`:a:h`) is no single record and misses
 *
 * A bare word designator or modifier (`0`, `h`) is no history token: only
 * the direct step finds it, and the walk declines it (`walkAdmits`).
 */
function resolveHistory(
  lexicon: Lexicon,
  raw: string,
): ResolvedHit<"history_expn"> | undefined {
  const t = raw.trim()
  return t.startsWith(":")
    ? resolveHistoryComponent(lexicon, t.slice(1))
    : resolveByKey(lexicon, "history_expn", t, historyEventKey)
}

// What may follow an event: `:` and a word designator or modifiers, or a
// word designator whose `:` zsh lets drop (`!!$`) — one starting `^`, `$`,
// `*` or `%`; `-` (`!!-2`) is left out, as after a bare `!` it starts `!-n`.
const EVENT_TAIL = String.raw`(?::.+|[\^$*%].*)`

// `!str`'s word cannot start with what starts another event form or turns
// expansion off (`!=`, `!(`), and ends where a tail starts.
const EVENT_STR = String.raw`[^\s!:^$*%=(#?{\d-][^\s!:^$*%]*`

/** First-match-wins lookup over anchored regex sources and their keys. */
function keyTable(
  rows: readonly (readonly [string, string])[],
): (t: string) => string | undefined {
  const res = rows.map(
    ([src, key]) => [new RegExp(`^${src}$`, "s"), key] as const,
  )
  return t => res.find(([re]) => re.test(t))?.[1]
}

// Order matters (e.g. `!!` before `!str`). Text that starts no tail is
// literal text after the expansion (`!!foo`, `!42a`): a miss.
const historyEventKey = keyTable([
  [`!!${EVENT_TAIL}?`, "!!"],
  [`!#${EVENT_TAIL}?`, "!#"],
  [String.raw`!\{.+\}`, "!{...}"], // braces insulate: modifiers go inside
  [String.raw`!\?[^?]+(?:\?${EVENT_TAIL}?)?`, "!?str[?]"],
  [String.raw`!-\d+${EVENT_TAIL}?`, "!-n"],
  [String.raw`!\d+${EVENT_TAIL}?`, "!n"],
  [`!${EVENT_STR}${EVENT_TAIL}?`, "!str"],
  [`!${EVENT_TAIL}`, "!"],
  [String.raw`\^[^^]+\^.+`, "!!"], // `^foo^bar^` is `!!:s^foo^bar^`; modifiers may follow
])

/**
 * One word designator or modifier, its leading `:` stripped. A modifier key
 * must name a modifier record: the bare-letter form would otherwise reach
 * the word designator `n`.
 */
function resolveHistoryComponent(
  lexicon: Lexicon,
  c: string,
): ResolvedHit<"history_expn"> | undefined {
  const historyHit = (key: string) => hitAt(lexicon, "history_expn", key)
  const word = wordDesignatorKey(c)
  if (word !== undefined) return historyHit(word)
  const mod = modifierKey(c)
  const hit = mod === undefined ? undefined : historyHit(mod)
  return hit?.record.subKind === "modifier" ? hit : undefined
}

// A range endpoint: a word number, `^` or `$`.
const WORD = String.raw`(?:\d+|[\^$])`

// A word number before the ranges.
const wordDesignatorTemplateKey = keyTable([
  [String.raw`\d+`, "n"],
  [`${WORD}?-${WORD}`, "x-y"],
  [String.raw`${WORD}\*`, "x*"],
  [`${WORD}-`, "x-"],
])

function wordDesignatorKey(c: string): string | undefined {
  return /^[0^$%*]$/.test(c) ? c : wordDesignatorTemplateKey(c)
}

// Beyond the bare letter: `h` and `t` take a digit run; `s` takes a
// delimiter, then operands — not parsed, as they may hold `:` (`s/a:b/c/`),
// so a chain after them goes unnoticed; `s` and `&` take a `g` prefix.
function modifierKey(c: string): string | undefined {
  if (/^g?s./s.test(c)) return "s"
  if (/^g?&$/.test(c)) return "&"
  const digitsTaker = c.match(/^([ht])\d+$/)?.[1]
  if (digitsTaker) return digitsTaker
  return c.length === 1 && c !== "s" ? c : undefined
}

// Single-letter flag categories. Lexicon keys are letters (`e`, `U`, `i`);
// user tokens may wrap in parens (`(e)`, `(#i)`, `(#qX)`) or trail args
// (`j:string:`). Helpers narrow further when behaviour diverges.
type FlagCategory =
  | "subscript_flag"
  | "param_expn_flag"
  | "glob_flag"
  | "glob_qualifier"

// Subset whose flags take delimited arguments (`j:string:`).
const DELIM_ARG_FLAG_CATS: ReadonlySet<FlagCategory> = new Set([
  "param_expn_flag",
  "subscript_flag",
])

/**
 * Resolver factory for flag categories whose lexicon keys are single letters
 * but whose user tokens may appear wrapped in parens or with a category-
 * specific marker prefix (`#` for `glob_flag`, `#q` for `glob_qualifier`).
 *
 * Tries raw verbatim; on miss, retries the inner form after stripping the
 * marker prefix, then the category's own `formKey` (`(#a1)`, `(qq)`). A
 * bare letter that is NOT a documented flag never cross-resolves into an
 * unrelated category.
 */
function parensAgnosticFlagResolver<K extends FlagCategory>(
  cat: K,
  formKey?: (t: string) => string | undefined,
): Resolver<K> {
  return (lexicon, raw) => {
    const t = raw.trim()
    const direct = tryFlagKey(lexicon, cat, t, false)
    if (direct) return direct
    const inner = flagInnerKey(cat, t)
    const wrapped = inner ? tryFlagKey(lexicon, cat, inner, true) : undefined
    return wrapped ?? (formKey && resolveByKey(lexicon, cat, t, formKey))
  }
}

/**
 * Try a key against the flag map. For `DELIM_ARG_FLAG_CATS`, also accepts
 * an argument-taking flag in its display form, the manual's heading
 * (`g:opts:`), or with arguments as zsh delimits them (`flagArgs`): `j:,:`,
 * and inside parens `(s.:.)`, `(j[,])`. An argument zsh rejects misses
 * (`(g:x:)`), as does one the enclosing construct cannot hold (`(j},})`).
 */
function tryFlagKey<K extends FlagCategory>(
  lexicon: Lexicon,
  cat: K,
  key: string,
  inParens: boolean,
): ResolvedHit<K> | undefined {
  const direct = hitAt(lexicon, cat, key)
  if (direct || !DELIM_ARG_FLAG_CATS.has(cat)) return direct
  const hit = hitAt(lexicon, cat, key.slice(0, 1))
  const arity = hit?.record.args.length ?? 0
  if (!hit || arity === 0) return undefined
  if (key === hit.record.display) return hit
  const args = flagArgs(key.slice(1), inParens)
  const check = FLAG_ARG_CHECK[cat]?.[hit.record.id]
  const ok =
    args !== undefined &&
    args.length <= arity &&
    (check === undefined || args.every(a => check.test(a))) &&
    balancedInEnclosing(cat, key)
  return ok ? hit : undefined
}

// The construct a flag sits in — `${…}`, `[…]` — closes at its first
// unbalanced closer: `(j{,})` lexes, `(j},})` and `(j:}:)` do not.
const ENCLOSING_PAIR: {
  readonly [K in FlagCategory]?: readonly [string, string]
} = {
  param_expn_flag: ["{", "}"],
  subscript_flag: ["[", "]"],
}

function balancedInEnclosing(cat: FlagCategory, key: string): boolean {
  const pair = ENCLOSING_PAIR[cat]
  if (pair === undefined) return true
  let depth = 0
  for (const c of key) {
    if (c === pair[0]) depth++
    else if (c === pair[1] && --depth < 0) return false
  }
  return depth === 0
}

// Arguments zsh checks (`subst.c`): the letters `g` and `Z` take; `_` takes
// none yet.
const FLAG_ARG_CHECK: {
  readonly [K in FlagCategory]?: Readonly<Record<string, RegExp>>
} = {
  param_expn_flag: { g: /^[eoc]*$/, Z: /^[cCn]*$/, _: /^$/ },
}

// `get_strarg` (zsh `subst.c`): an opening bracket closes with its partner,
// any other delimiter with itself; no nesting, no escapes.
const CLOSING: Readonly<Record<string, string>> = {
  "(": ")",
  "[": "]",
  "{": "}",
  "<": ">",
}

// zsh takes any character; resolved: visible ASCII.
const PAREN_ARG_DELIM_RE = /^[!-~]$/

/**
 * A flag's arguments, each delimited as `get_strarg` reads one, all opened
 * by the first one's delimiter: inside parens any `PAREN_ARG_DELIM_RE` char;
 * bare `:` only, else `lala` would read as `l` with an argument. `undefined`
 * unless they span `rest` exactly.
 */
function flagArgs(
  rest: string,
  inParens: boolean,
): readonly string[] | undefined {
  const open = rest[0]
  if (open === undefined) return undefined
  if (inParens ? !PAREN_ARG_DELIM_RE.test(open) : open !== ":") return undefined
  const close = CLOSING[open] ?? open
  const args: string[] = []
  for (let i = 0; i < rest.length; ) {
    if (rest[i] !== open) return undefined
    const end = rest.indexOf(close, i + 1)
    if (end < 0) return undefined
    args.push(rest.slice(i + 1, end))
    i = end + 1
  }
  return args
}

/**
 * `glob_flag` arguments, in the `(#…)` form zsh writes (`pattern.c`): `a`
 * takes an error count up to 254, `c` optional bounds `N,M`. Bare `a1` and
 * `(a1)` miss: as a glob qualifier, `(a1)` is an access time.
 */
function globFlagArgKey(t: string): string | undefined {
  const m = t.match(/^\(#(?:a(\d+)|c\d*(?:,\d*)?)\)$/)
  if (!m) return undefined
  if (m[1] === undefined) return "c"
  return Number(m[1]) <= 254 ? "a" : undefined
}

// `param_expn_flag` letters repeated as the manual documents, inside parens:
// `q` two to four times or once with `-` / `+`; `%`, `A`, `m` twice; `~`
// toggling, any number of times.
const repeatedParamFlagKey = keyTable([
  [String.raw`\((?:q{2,4}|q[-+])\)`, "q"],
  [String.raw`\(%%\)`, "%"],
  [String.raw`\(AA\)`, "A"],
  [String.raw`\(mm\)`, "m"],
  [String.raw`\(~{2,}\)`, "~"],
])

function flagInnerKey(cat: FlagCategory, t: string): string | undefined {
  const inner = t.match(/^\((.+)\)$/s)?.[1]
  if (!inner) return undefined
  if (cat === "glob_flag") return inner.replace(/^#/, "")
  if (cat === "glob_qualifier") return inner.replace(/^#q/, "")
  return inner
}

const SUBSCRIPTED_PARAM_RE = /^([A-Za-z_][A-Za-z0-9_]*)\[(.+)\]$/s

/**
 * Strip a `$` / `${…}` parameter sigil, returning the bare name. `undefined`
 * when `t` is not sigiled or the sigil wraps nothing (`$`, `${}`). Mirrors the
 * `strip_prefix('$')` branch of resolver.rs `resolve_special_param`.
 */
function stripParamSigil(t: string): string | undefined {
  if (!t.startsWith("$")) return undefined
  const rest = t.slice(1)
  const inner =
    rest.startsWith("{") && rest.endsWith("}") ? rest.slice(1, -1) : rest
  return inner === "" ? undefined : inner
}

/**
 * Close-variant `IDENT[inner]` → `IDENT` (`compstate[context]` → `compstate`,
 * `words[CURRENT]` → `words`). Lossy — the subscript surfaces as
 * `subscripted` feedback. Mirrors resolver.rs `resolve_param_subscript`.
 */
function resolveParamSubscript(
  lexicon: Lexicon,
  raw: string,
): ResolvedHit<"special_param"> | undefined {
  const m = raw.trim().match(SUBSCRIPTED_PARAM_RE)
  if (!m) return undefined
  return hitAt(lexicon, "special_param", m[1] ?? "", {
    kind: "subscripted",
    subscript: m[2] ?? "",
  })
}

/**
 * Special-parameter resolver. A `$NAME` / `${NAME}` sigil is stripped and the
 * bare name resolved — the only path that reaches the punctuation params
 * (`$#`, `$?`, `$!`, …), which have no leading letter to anchor a literal
 * lookup, and which also accepts `$PATH`, `${HOME}`, etc. Then, sigiled or
 * not, the `[...]` subscript close-variant. Wider user-expression parsing
 * stays out of scope.
 */
function resolveSpecialParam(
  lexicon: Lexicon,
  raw: string,
): ResolvedHit<"special_param"> | undefined {
  const name = stripParamSigil(raw.trim())
  if (name === undefined) return resolveParamSubscript(lexicon, raw)
  return (
    hitAt(lexicon, "special_param", name) ??
    resolveParamSubscript(lexicon, name)
  )
}

/**
 * Job-spec resolver. Literal first for `%%`, `%+`, `%-`; template matches
 * for `%n`, `%?str`, `%str`.
 */
function resolveJobSpec(
  lexicon: Lexicon,
  raw: string,
): ResolvedHit<"job_spec"> | undefined {
  return resolveByKey(lexicon, "job_spec", raw, t =>
    t.startsWith("%") ? jobSpecKey(t) : undefined,
  )
}

const JOB_LITERAL_RE = /^%(?:%|\+|-)$/
const JOB_NUMBER_RE = /^%\d+$/
const JOB_CONTAINS_RE = /^%\?.+$/s
const JOB_STRING_RE = /^%.+$/s

function jobSpecKey(t: string): string | undefined {
  if (JOB_LITERAL_RE.test(t)) return t
  if (JOB_NUMBER_RE.test(t)) return "%number"
  if (JOB_CONTAINS_RE.test(t)) return "%?string"
  if (t !== "%?" && JOB_STRING_RE.test(t)) return "%string"
  return undefined
}

/**
 * Prompt-escape resolver: one escape with its arguments, as zsh's
 * `putpromptchar` (`prompt.c`) reads it, names its record. Every escape
 * takes a numeric prefix `%[-][N]`:
 *
 * - `%2v`, `%-1~`: `%v`, `%~`
 * - `%F{red}`, `%K{…}`: `%F`, `%K`; `%D{…}`, `\` escaping `}`: `%D{string}`
 * - `%{…%}`, nesting counted: `%{...%}`
 * - `%(x.true.false)`, a documented test `x`, any separator, branches read
 *   as zsh reads them: `%(x.true-text.false-text)`
 * - `%N<str<`, `%N>str>`, `%[N<str]`, `\` escaping the terminator: the
 *   truncation records
 *
 * The whole token must be one escape: a chain (`%~%#`) misses; `%12` is a
 * job, not an escape.
 */
function resolvePromptEscape(
  lexicon: Lexicon,
  raw: string,
): ResolvedHit<"prompt_escape"> | undefined {
  return resolveByKey(lexicon, "prompt_escape", raw, promptEscapeKey)
}

function promptEscapeKey(t: string): string | undefined {
  if (!t.startsWith("%")) return undefined
  const i = promptPrefixEnd(t, 0)
  const x = t[i]
  if (x === undefined) return undefined
  const arg = t.slice(i + 1)
  if (arg === "") return `%${x}`
  switch (x) {
    case "F":
    case "K":
      return /^\{[^}]*\}$/.test(arg) ? `%${x}` : undefined
    case "D":
      return arg.startsWith("{") && termIsLast(arg.slice(1), "}")
        ? "%D{string}"
        : undefined
    case "{":
      return braceClosesAtEnd(t, i + 1) ? "%{...%}" : undefined
    case "(":
      return promptCondEnd(t, i) === t.length
        ? "%(x.true-text.false-text)"
        : undefined
    case "<":
    case ">":
      return termIsLast(arg, x) ? `%${x}string${x}` : undefined
    case "[":
      return truncBracket(arg) ? "%[xstring]" : undefined
    default:
      return undefined
  }
}

const isDigit = (c: string | undefined): boolean =>
  c !== undefined && c >= "0" && c <= "9"

/** Index past the `%[-][N]` prefix of the escape whose `%` is at `i`. */
function promptPrefixEnd(t: string, i: number): number {
  let j = i + 1
  if (t[j] === "-") j++
  while (isDigit(t[j])) j++
  return j
}

/** Whether `s`'s first `term` not escaped by `\` is its last char. */
function termIsLast(s: string, term: string): boolean {
  for (let i = 0; i < s.length; i++) {
    if (s[i] === "\\" && i + 1 < s.length) i++
    else if (s[i] === term) return i === s.length - 1
  }
  return false
}

/** Whether the `%{` before `from` closes, nesting counted, at the end. */
function braceClosesAtEnd(t: string, from: number): boolean {
  let depth = 1
  for (let i = from; i < t.length; ) {
    if (t[i] !== "%") {
      i++
      continue
    }
    const j = promptPrefixEnd(t, i)
    if (t[j] === "{") depth++
    else if (t[j] === "}" && --depth === 0) return j === t.length - 1
    i = j + 1
  }
  return false
}

/** `%[N<str]`'s part after `[`: `N`, the side, `str`, the `]`. */
function truncBracket(arg: string): boolean {
  let i = 0
  while (isDigit(arg[i])) i++
  return (arg[i] === "<" || arg[i] === ">") && termIsLast(arg.slice(i + 1), "]")
}

// The tests `%(x…)` documents (`prompt.c` reads any char, testing false).
const PROMPT_TESTS: ReadonlySet<string> = new Set("!#?_C/c.~DdegjLlSTtvVw")

/**
 * Index past the conditional whose `(` is at `i`: `N`, the test, an ASCII
 * separator, the true text up to it, the false text up to `)`.
 */
function promptCondEnd(t: string, i: number): number | undefined {
  let j = i + 1
  while (isDigit(t[j])) j++
  const test = t[j]
  const sep = t[j + 1]
  if (test === undefined || !PROMPT_TESTS.has(test)) return undefined
  if (sep === undefined || sep > "\x7f") return undefined
  const t1 = promptTextEnd(t, j + 2, sep)
  const t2 = t1 === undefined ? undefined : promptTextEnd(t, t1 + 1, ")")
  return t2 === undefined ? undefined : t2 + 1
}

/**
 * Index of the `end` closing the prompt text from `i`. `end` wins over an
 * escape, as in zsh; an escape is one char after its prefix, or a nested
 * conditional.
 */
function promptTextEnd(t: string, i: number, end: string): number | undefined {
  while (i < t.length) {
    if (t[i] === end) return i
    if (t[i] !== "%") {
      i++
      continue
    }
    const j = promptPrefixEnd(t, i)
    if (t[j] !== "(") i = j + 1
    else {
      const k = promptCondEnd(t, j)
      if (k === undefined) return undefined
      i = k
    }
  }
  return undefined
}

/**
 * Special-function resolver; hook names and literal TRAP* names hit the
 * direct step. Two compositional fallbacks for the patterns zsh exposes:
 *
 * - a hook record's `hookArray` (`precmd_functions`) → that hook record
 *   (companion array is the same concept).
 * - `^TRAP[A-Z0-9]+$` → `TRAPNAL` template record.
 *
 * No signal-name validation: `kill -l` is host-level (zsh-aware, not
 * environment-aware).
 */
function resolveSpecialFunction(
  lexicon: Lexicon,
  raw: string,
): ResolvedHit<"special_function"> | undefined {
  return resolveByKey(lexicon, "special_function", raw, t =>
    matchSpecialFunctionKey(lexicon, t),
  )
}

const TRAP_TEMPLATE_RE = /^TRAP[A-Z0-9]+$/

function matchSpecialFunctionKey(
  lexicon: Lexicon,
  t: string,
): string | undefined {
  const hook = [...lexicon.special_function.values()].find(
    d => d.hookArray === t,
  )
  if (hook) return hook.id
  if (TRAP_TEMPLATE_RE.test(t)) return "TRAPNAL"
  return undefined
}

const NO_PREFIX_RE = /^no_?/i
const OPT_FLAG_RE = /^([+-])([A-Za-z0-9])$/

const INPUT_NEGATED: ResolverFeedback = { kind: "input-negated" }

/**
 * Option resolver. Literal first (so `NOTIFY` → `notify`, not stripped
 * `tify`); then the `no_`-stripped form; then a single-letter flag (`-J`,
 * `+J`). Negated pathways — `no_` prefix, or a flag whose sign is the
 * option's off state — carry `input-negated` feedback.
 */
function resolveOption(
  lexicon: Lexicon,
  raw: string,
): ResolvedHit<"option"> | undefined {
  const literal = hitAt(lexicon, "option", normalizeOptName(raw))
  if (literal) return literal
  const trimmed = raw.trim()
  const m = trimmed.match(NO_PREFIX_RE)
  if (m) {
    const stripped = hitAt(
      lexicon,
      "option",
      normalizeOptName(trimmed.slice(m[0].length)),
      INPUT_NEGATED,
    )
    if (stripped) return stripped
  }
  return resolveOptionFlag(lexicon, trimmed)
}

/**
 * `-J` / `+J` against the plain-zsh single-letter table: the first option in
 * lexicon order with a `zsh`-table alias of that letter. Case is significant
 * (`-J` ≠ `-j`), so the raw letter is matched, not the normalized id.
 * sh/ksh-only letters (`-b`) never resolve — they are errors in plain zsh.
 */
function resolveOptionFlag(
  lexicon: Lexicon,
  trimmed: string,
): ResolvedHit<"option"> | undefined {
  const m = trimmed.match(OPT_FLAG_RE)
  const sign = m?.[1]
  const char = m?.[2]
  if (!sign || !char) return undefined
  for (const opt of lexicon.option.values()) {
    const alias = opt.flags.find(
      f => f.char === char && f.emulations.includes("zsh"),
    )
    if (!alias) continue
    return alias.on === sign
      ? { record: opt }
      : { record: opt, feedback: INPUT_NEGATED }
  }
  return undefined
}

// Default: `simpleResolver(cat)` — trim + lexicon lookup. Only lexicon-aware
// categories override.
//
// `param_expn`: ids are literal template strings (`${name:-word}`), so the
// default will essentially never match a live token. Reached via search/docs;
// the default path is harmless.
const resolverOverrides: { readonly [K in DocCategory]?: Resolver<K> } = {
  option: resolveOption,
  special_param: resolveSpecialParam,
  redirection: resolveRedir,
  subscript_flag: parensAgnosticFlagResolver("subscript_flag"),
  param_expn_flag: parensAgnosticFlagResolver(
    "param_expn_flag",
    repeatedParamFlagKey,
  ),
  history_expn: resolveHistory,
  glob_flag: parensAgnosticFlagResolver("glob_flag", globFlagArgKey),
  glob_qualifier: parensAgnosticFlagResolver("glob_qualifier"),
  prompt_escape: resolvePromptEscape,
  job_spec: resolveJobSpec,
  special_function: resolveSpecialFunction,
}

const resolvers: { [K in DocCategory]: Resolver<K> } = Object.fromEntries(
  docCategories.map(cat => [
    cat,
    resolverOverrides[cat] ?? simpleResolver(cat),
  ]),
) as { [K in DocCategory]: Resolver<K> }

/**
 * What `resolve` answers: the lexicon record — which carries its own
 * identity, `category` and `id` — plus `feedback` when reaching it
 * normalized away something meaningful (absent on loss-free paths and for
 * non-lossy categories). `record` is what the renderers take, so a hit
 * never has to be looked up again.
 */
export type ResolvedHit<K extends DocCategory> = {
  readonly record: DocRecordMap[K]
  readonly feedback?: ResolverFeedback
}

/**
 * Resolve a raw user-code token against the lexicon: direct lexicon-key lookup
 * (trimmed `raw` as the key, never lossy), then the category's resolver —
 * lexicon-aware parsing such as `option`'s `no_`-stripping and `-J`/`+J`
 * flags, or redirections decomposed into group-op + tail; most categories
 * add nothing to the direct step.
 *
 * Direct precedence is load-bearing for template-key categories, where the
 * literal key and a live token resolved through templates must not collide:
 * `job_spec` `%number` vs `%5 → %number`, `history_expn` `!n` vs `!42`,
 * `special_function` `TRAPZERR` vs `TRAPINT → TRAPNAL`. Non-template
 * categories miss the direct step and resolve (`AUTO_CD` → `autocd`).
 *
 * The sole public brand-boundary crossing for untrusted raw strings; the
 * other route to an identity is lexicon iteration.
 */
export function resolve<K extends DocCategory>(
  lexicon: Lexicon,
  cat: K,
  raw: string,
): ResolvedHit<K> | undefined {
  const key = raw.trim()
  return (
    (key ? hitAt(lexicon, cat, key) : undefined) ?? resolvers[cat](lexicon, raw)
  )
}

// --- Category walk ----------------------------------------------------------

/**
 * Per-category admission to the category walk (`resolveAll`): a category
 * declines a scoped hit whose input does not make its record a token on its
 * own. Absent admits every hit.
 */
const walkAdmits: {
  readonly [K in DocCategory]?: (
    record: DocRecordMap[K],
    raw: string,
  ) => boolean
} = {
  // Word designators and modifiers only mean something after an event
  // designator: a bare `h` or `0` is not a history token, `:h` names the
  // modifier. The scoped lookup keeps finding bare ones — `history_expn`
  // stays total over its keys.
  history_expn: (rec, raw) =>
    rec.subKind === "event-designator" || raw.trim().startsWith(":"),
}

/**
 * Resolve a raw token in every category, `classifyOrder` first to last, and
 * keep the hits the categories admit to a walk — one per category at most,
 * so `for` yields its complex-command record before its reserved-word one.
 * Empty when nothing resolves. The first element is the tie-broken answer
 * to "what is this token?"; a scoped `resolve` is the answer for a known
 * category. Each hit's `record` is a `DocRecord`: `record.category`
 * narrows it.
 *
 * The walk order and the admission rule are lexicon properties, owned here
 * and pinned by the resolver fixture — consumers neither re-walk nor
 * re-filter.
 */
export function resolveAll(
  lexicon: Lexicon,
  raw: string,
): readonly ResolvedHit<DocCategory>[] {
  return classifyOrder
    .map(cat => resolveAdmitted(lexicon, cat, raw))
    .filter(isDefined)
}

/** Scoped `resolve` under the walk's admission rule. */
function resolveAdmitted<K extends DocCategory>(
  lexicon: Lexicon,
  cat: K,
  raw: string,
): ResolvedHit<K> | undefined {
  const hit = resolve(lexicon, cat, raw)
  if (!hit) return undefined
  const admits = walkAdmits[cat] as
    | ((record: DocRecordMap[K], raw: string) => boolean)
    | undefined
  return admits === undefined || admits(hit.record, raw) ? hit : undefined
}

// --- Resolver feedback ------------------------------------------------------

// The JSON Schema generated from this type takes the doc comment as its
// `description`, so the comment is worded for any schema reader. One line per
// bullet: the generator keeps a wrapped line's indent.

/**
 * Lossy-resolution feedback: what was normalized away to reach the record.
 * Tagged by `kind`, to route on.
 *
 * - `input-negated`: the input denotes the option's off state (`NO_` prefix, flipped-sign flag letter); an option's own name never carries it
 * - `subscripted`: a trailing `[...]` was stripped to reach the parent record (`compstate[context]` → `compstate`); `subscript` holds the inner text
 */
export type ResolverFeedback =
  | { readonly kind: "input-negated" }
  | {
      readonly kind: "subscripted"
      /** @minLength 1 */
      readonly subscript: string
    }
