import * as fcu from "@carlwr/fastcheck-utils"
import { isNonEmpty } from "@carlwr/typescript-extra"
import fc from "fast-check"
import { describe, expect, test } from "vitest"
import { buildResolverFixture } from "../../scripts/resolver-fixture"
import { mkDocumented } from "../docs/brands"
import { loadLexicon } from "../docs/lexicon"
import { flipOptFlagSign } from "../docs/normalize-option"
import { type ResolverFeedback, resolve, resolveAll } from "../docs/resolver"
import { type DocCategory, docCategories } from "../docs/taxonomy"
import { readVendoredYo } from "./yodl/test-util"

const lexicon = loadLexicon()

// Per-cat helpers: `.hit(raw, id, feedback?)` asserts the resolved hit;
// `.miss(raw)` asserts unresolved.
function cases<K extends DocCategory>(cat: K) {
  return {
    hit: (raw: string, id: string, feedback?: ResolverFeedback) => {
      const key = mkDocumented(cat, id)
      expect(resolve(lexicon, cat, raw)).toEqual({
        record: lexicon[cat].get(key),
        feedback,
      })
    },
    miss: (raw: string) => expect(resolve(lexicon, cat, raw)).toBeUndefined(),
  }
}

const NEGATED: ResolverFeedback = { kind: "input-negated" }

describe("resolveOption (single-letter flags)", () => {
  const option = cases("option")
  // Plain-zsh letter table only: `-X` is LIST_TYPES (MARK_DIRS under sh/ksh),
  // `+f` is RCS (GLOB under sh/ksh), `-T` is CDABLE_VARS (TRAPS_ASYNC). A
  // flipped sign is the option's off state: `input-negated` feedback.
  test.each([
    ["-X", "listtypes"],
    ["+f", "rcs"],
    ["-f", "rcs", NEGATED],
    ["-T", "cdablevars"],
    ["-e", "errexit"],
  ])("%s -> %s", option.hit)

  test("every zsh-table flag resolves to its option; flipped sign negated", () => {
    for (const o of lexicon.option.values())
      for (const f of o.flags.filter(f => f.emulations.includes("zsh"))) {
        expect(resolve(lexicon, "option", f.on + f.char)).toEqual({ record: o })
        expect(
          resolve(lexicon, "option", flipOptFlagSign(f.on) + f.char),
        ).toEqual({ record: o, feedback: NEGATED })
      }
  })

  test.each([
    // sh/ksh-only letter (NOTIFY): a bad option in plain zsh
    "-b",
    // case-sensitive: `-J` is AUTO_CD, `-j` nothing
    "-j",
    // combined letters and command words are analysis, not identity
    "-ex",
    "set -J",
  ])("%s -> undefined", option.miss)
})

describe("resolveHistory", () => {
  const hist = cases("history_expn")
  test.each([
    ["!!", "!!"],
    ["!42", "!n"],
    ["!-3", "!-n"],
    ["!foo", "!str"],
    ["!?bar", "!?str[?]"],
    ["!?bar?", "!?str[?]"],
    ["!#", "!#"],
    ["!{...}", "!{...}"],
    ["!{foo}", "!{...}"],
    // ^old^new shorthand resolves to the `!!` record
    ["^old^new", "!!"],
    ["^old^new^", "!!"],
    // text after the final `^`: modifiers, or an empty rhs
    ["^old^new^:G", "!!"],
    ["^old^^", "!!"],
    // whitespace is trimmed
    ["  !42  ", "!n"],
    // word-designators / modifiers are documented records: their literal key
    // hits directly
    ["0", "0"],
    ["a", "a"],
    ["n", "n"],
    ["h", "h"],
    ["^", "^"],
    ["!", "!"],
  ])("%s -> %s", hist.hit)

  // An event heads its expansion: the record whatever tail follows — `:`
  // and words/modifiers, or a word designator whose `:` zsh lets drop.
  test.each([
    ["!!:h", "!!"],
    ["!!$", "!!"],
    ["!!:s/a/b/", "!!"],
    ["!42:p", "!n"],
    ["!42$", "!n"],
    ["!-2:h", "!-n"],
    ["!-1*", "!-n"],
    ["!foo:h", "!str"],
    ["!foo$", "!str"],
    ["!#:0", "!#"],
    ["!?foo?:h", "!?str[?]"],
    // without its closing `?`, `!?`'s string runs to the end
    ["!?foo:h", "!?str[?]"],
    ["!-1:a:h", "!-n"],
    // event-less: `!` followed by a word designator or modifier
    ["!$", "!"],
    ["!^", "!"],
    ["!*", "!"],
    ["!:2", "!"],
    ["!:h", "!"],
  ])("event + tail: %s -> %s", hist.hit)

  // One word designator or modifier in its `:` form.
  test.each([
    [":h", "h"],
    [":h2", "h"],
    [":t3", "t"],
    [":P", "P"],
    [":x", "x"],
    [":&", "&"],
    [":g&", "&"],
    [":s/a/b/", "s"],
    [":s/a/b", "s"],
    [":s:a:b:", "s"],
    [":gs/a/b/", "s"],
    [":s/a/b/:G", "s"],
    // operands are not parsed: may hold `:`
    [":s/a:b/c/", "s"],
    [":0", "0"],
    [":2", "n"],
    [":^", "^"],
    [":$", "$"],
    [":%", "%"],
    [":*", "*"],
    [":2-3", "x-y"],
    [":-3", "x-y"],
    [":^-$", "x-y"],
    [":2*", "x*"],
    [":^*", "x*"],
    [":2-", "x-"],
    // an id, even where zsh rejects the form
    [":n", "n"],
    [":x-y", "x-y"],
    [":s", "s"],
  ])("component: %s -> %s", hist.hit)

  test.each([
    // caret shorthand needs two `^` and a body before the second
    "^^",
    "^foo",
    // text after the expansion that starts no tail: literal, not a token
    "!!bogus",
    "!42a",
    "!#x",
    "!{foo}:h",
    "!?foo?bar",
    "!!:",
    // `-` after `!` starts `!-n` only
    "!-a",
    // not history expansions at all
    "!=",
    "!=x",
    "!(x)",
    "!?",
    "!??",
    // a chain is no single record
    ":a:h",
    ":h:t",
    // a letter no record names
    ":H",
    ":g",
    // event designators take no `:`
    ":!!",
    // `gs` needs a delimiter; digits only after `h`/`t`
    ":gs",
    ":a2",
    ":",
    "::h",
    ": h",
    ":-",
    // unrelated tokens
    "unrelated",
    "",
    "   ",
  ])("%s -> undefined", hist.miss)
})

describe("resolveRedir", () => {
  const redir = cases("redirection")
  test.each([
    // operator + tail
    ["> file", ">_word"],
    ["2>& 1", ">&_number"],
    ["<<EOF", "<<[-]_word"],
    ["<< EOF", "<<[-]_word"],
    ["<<-EOF", "<<[-]_word"],
    ["2<<EOF", "<<[-]_word"],
    ["2<<-EOF", "<<[-]_word"],
    // full sig form maps to the slug id
    ["> word", ">_word"],
    [">& number", ">&_number"],
    ["<<[-] word", "<<[-]_word"],
    // the longest operator wins; `>` / `<` never claim a longer operator's token
    [">>", ">>_word"],
    ["<>", "<>_word"],
    [">|", ">|_word"],
    ["&>", "&>_word"],
    [">&file", ">&_word"],
    [">&-", ">&_-"],
    // a word may span lines
    [">a\nb", ">_word"],
  ])("%s -> %s", redir.hit)

  test.each([
    // incomplete here-doc
    "<<",
    "<<-",
    // `>&` / `<&` without an operand, or `<&` with one no record documents
    ">&",
    "<&",
    "2>&",
    "<&file",
    "<& file",
  ])("%s does not resolve", redir.miss)

  test("a leading fd number never changes the answer", () => {
    const ops = [
      ...new Set(
        [...lexicon.redirection.values()].flatMap(d =>
          d.groupOp === "<<[-]" ? ["<<", "<<-"] : [d.groupOp],
        ),
      ),
    ]
    if (!isNonEmpty(ops)) throw new Error("no redirections")
    // Generated tails, not ids: a literal id (`>&_number`) hits verbatim,
    // while its fd-prefixed form resolves through tail matching.
    const tail = fcu.element(["", "file", " file", "1", " 2", "-", "p", "EOF"])
    const raw = fc.tuple(fcu.element(ops), tail).map(([op, t]) => op + t)
    fc.assert(
      fc.property(fc.stringMatching(/^\d+$/), raw, (fd, r) => {
        expect(resolve(lexicon, "redirection", fd + r)).toEqual(
          resolve(lexicon, "redirection", r),
        )
      }),
    )
  })
})

describe("parens-agnostic flag resolvers", () => {
  // Lexicon keys are bare (`w` subscript, `@` param, `i` glob); user code
  // writes them parenthesized.
  test.each([
    ["subscript_flag", ["(%)"]],
    ["param_expn_flag", ["(%)"]],
    ["glob_flag", ["(%)", "(#%)"]],
    ["glob_qualifier", ["(%)", "(#q%)"]],
  ] as const)("every %s id resolves in its wrapped forms %j", (cat, wraps) => {
    const { hit } = cases(cat)
    for (const id of lexicon[cat].keys())
      for (const w of wraps)
        hit(
          w.replaceAll("%", () => id),
          id,
        )
  })

  // Arguments as zsh delimits them: `:` bare; inside parens any visible
  // ASCII, a bracket closing with its partner; one group per argument at
  // most; the enclosing `${…}` or `[…]` left balanced.
  describe("subscript_flag", () => {
    const sub = cases("subscript_flag")
    test.each([
      ["s:string:", "s"],
      ["(s.:.)", "s"],
      ["(n:2:)", "n"],
      ["n:2:", "n"],
      ["(b[3])", "b"],
      ["(s[x])", "s"],
      // `}` closes no `$a[…]`
      ["(s}x})", "s"],
    ])("%s -> %s", sub.hit)
    test.each([
      ...["Z", "(Z)", "()", "(", ")", ""],
      // no argument to take
      ...["e:string:", "(e:string:)", "I:2:"],
      // bare: `:` only
      ...["n[2]", "s/a/"],
      // whitespace inside the parens
      "( e )",
      // an unbalanced `]` closes the `[…]`
      ...["(s]x])", "(s:]:)"],
    ])("%s -> undefined", sub.miss)
  })

  describe("param_expn_flag", () => {
    const par = cases("param_expn_flag")
    test.each([
      ["j:string:", "j"],
      ["(j:string:)", "j"],
      ["(s.:.)", "s"],
      ["(j(,))", "j"],
      ["(j[,])", "j"],
      ["(j<,>)", "j"],
      ["(j{,})", "j"],
      ["(jx,x)", "j"],
      ["(j1,1)", "j"],
      ["(jj,j)", "j"],
      ["(j:{}:)", "j"],
      ["(Z+C+)", "Z"],
      ["(l.7..0..+.)", "l"],
      ["(s::)", "s"],
      ["(j:\n:)", "j"],
      ["I:2:", "I"],
      // manual headings of flags whose arguments zsh checks
      ["g:opts:", "g"],
      ["(_:flags:)", "_"],
      // an empty argument, which zsh accepts
      ["(Z::)", "Z"],
      // repeated as documented
      ["(qq)", "q"],
      ["(qqqq)", "q"],
      ["(q-)", "q"],
      ["(q+)", "q"],
      ["(%%)", "%"],
      ["(AA)", "A"],
      ["(mm)", "m"],
      ["(~~)", "~"],
      ["(~~~)", "~"],
    ])("%s -> %s", par.hit)
    test.each([
      ...["Y", "(Y)", ""],
      // no argument to take
      ...["e:string:", "(e:string:)", "(n:2:)", "a:h"],
      // unclosed, mixed delimiters, too many arguments, trailing text
      ...["j:,", "(l.7.:0:)", "(j:a::b:)", "(j:,:x)"],
      // combined flags
      "(ps:\\n:)",
      // a space delimiter, bare non-`:`
      ...["(j ,)", "s/a/", "lala"],
      // an unbalanced brace closes or opens the `${…}`
      ...["(j},})", "(j:}:)", "(j{{})"],
      // arguments zsh rejects
      ...["(g:wheel:)", "(Z+x+)", "(_:x:)"],
      // repeated beyond the documented counts, mixed, or bare
      ...["(qqqqq)", "(qq-)", "(q-q)", "(UU)", "(%%%)", "(mmm)", "qq"],
    ])("%s -> undefined", par.miss)
  })

  describe("glob_flag", () => {
    const glob = cases("glob_flag")
    // numeric arguments, in the `(#…)` form only
    test.each([
      ["(#a0)", "a"],
      ["(#a254)", "a"],
      ["(#a007)", "a"],
      ["(#c)", "c"],
      ["(#c2)", "c"],
      ["(#c1,3)", "c"],
      ["(#c,3)", "c"],
      ["(#c2,)", "c"],
      ["(#c,)", "c"],
    ])("%s -> %s", glob.hit)
    test.each([
      ...["Z", "(Z)", "(#Z)", "(#)", ""],
      // out of range, combined flags, too many bounds, a sign
      ...["(#a255)", "(#a99999999999999999999)", "(#a1i)", "(#c1,3,4)"],
      ...["(#a-1)", "(#c-1)", "(#c 1)"],
      // not the `(#…)` form
      ...["(a1)", "#a1", "a1"],
      // whitespace inside the parens
      "(# i)",
    ])("%s -> undefined", glob.miss)
  })

  test.each(["Z", "(Z)", "(#qZ)", "(#q)", "(#q /)", ""])(
    "glob_qualifier: %s -> undefined",
    cases("glob_qualifier").miss,
  )
})

describe("resolveJobSpec", () => {
  const job = cases("job_spec")
  test.each([
    ["%%", "%%"],
    ["%+", "%+"],
    ["%-", "%-"],
    ["%1", "%number"],
    ["%42", "%number"],
    ["%bash", "%string"],
    ["%?foo", "%?string"],
    ["  %1  ", "%number"],
    ["%a\nb", "%string"],
    ["%?a\nb", "%?string"],
  ])("%s -> %s", job.hit)

  test.each(["", "   ", "foo", "1", "%", "%?", "not-a-spec"])(
    "%s -> undefined",
    job.miss,
  )
})

describe("resolvePromptEscape", () => {
  const pe = cases("prompt_escape")
  const COND = "%(x.true-text.false-text)"
  test.each([
    // numeric prefix
    ["%2v", "%v"],
    ["%-1~", "%~"],
    ["%-v", "%v"],
    ["%2%", "%%"],
    ["%3)", "%)"],
    ["%2F", "%F"],
    // braced arguments
    ["%F{red}", "%F"],
    ["%K{}", "%K"],
    ["%D{%H\\}x}", "%D{string}"],
    ["%{%{x%}%}", "%{...%}"],
    ["%3{x%}", "%{...%}"],
    // conditionals: any separator, escapes and nesting in the branches
    ["%(?..err)", COND],
    ["%1(2V.y.n)", COND],
    ["%-1(l.a.b)", COND],
    ["%(?.a.b%))", COND],
    ["%(?.%F{red}x%f.%(1j.j.n))", COND],
    // `)` as the separator; `\` escapes nothing
    ["%(?)a)b)", COND],
    ["%(?.a\\.b.c)", COND],
    // truncation
    ["%<<", "%<string<"],
    ["%-0<<", "%<string<"],
    ["%5>..>", "%>string>"],
    ["%[5<..]", "%[xstring]"],
    ["%5[<..]", "%[xstring]"],
  ])("%s -> %s", pe.hit)

  test.each([
    // a job, not an escape
    ...["%12", "%", "%-", "%bash", "%?foo"],
    // unclosed
    ...["%F{red", "%{", "%(?.", "%(?.a)", "%D{", "%<a", "%[<a"],
    // chains and trailing text
    ...["%~%#", "%F{a}b", "%D{a}%D{b}", "%{a%}%{b%}", "%(?.a.b)%(1j.x.y)"],
    "%10<...<%~%<<",
    // a sign after `(`, an undocumented test, side
    ...["%(-1V.y.n)", "%(sleep 10)", "%[5x..]"],
    // a stray close, an argument `%f` does not take
    ...["%{%}%}", "%f{x}"],
  ])("%s -> undefined", pe.miss)

  // A docs bump adding a test fails here.
  test("%(x.a.b) resolves for exactly the documented tests x", () => {
    const yo = readVendoredYo("prompt.yo")
    const item = yo.slice(yo.indexOf("item(tt(%LPAR())var(x)"))
    const tests = item.slice(0, item.indexOf("endsitem()"))
    const documented = [...tests.matchAll(/^sx?item\(tt\((.)\)\)/gm)]
      .flatMap(m => m[1] ?? [])
      .sort()
    expect(documented.length).toBeGreaterThan(0)
    const visible = Array.from({ length: 0x7e - 0x20 }, (_, i) =>
      String.fromCharCode(0x21 + i),
    )
    const resolving = visible.filter(
      x => resolve(lexicon, "prompt_escape", `%(${x}.a.b)`)?.record.id === COND,
    )
    expect(resolving.sort()).toEqual(documented)
  })
})

describe("resolveSpecialFunction", () => {
  const fn = cases("special_function")
  test.each([
    ["chpwd", "chpwd"],
    ["precmd", "precmd"],
    ["TRAPDEBUG", "TRAPDEBUG"],
    ["TRAPEXIT", "TRAPEXIT"],
    ["TRAPZERR", "TRAPZERR"],
    // hook array → hook record
    ["precmd_functions", "precmd"],
    ["chpwd_functions", "chpwd"],
    // TRAP* template fallback — any uncategorized signal name
    ["TRAPHUP", "TRAPNAL"],
    ["TRAPUSR1", "TRAPNAL"],
    ["TRAPINT", "TRAPNAL"],
    // TRAPERR: not a literal lexicon record (upstream treats it as xindex on
    // TRAPZERR), so it lands on the template.
    ["TRAPERR", "TRAPNAL"],
  ])("%s -> %s", fn.hit)

  test.each([
    "",
    "   ",
    // `_functions` only resolves as a hook record's `hookArray`
    "foo_functions",
    "bar_functions",
    // TRAP must be followed by an uppercase/digit tail
    "TRAP",
    "TRAPfoo",
    "unrelated",
  ])("%s -> undefined", fn.miss)
})

describe("prompt_escape paired sigs (lexicon-wide property)", () => {
  // Catches the regression where a `%X (%x)` header is parsed but only the
  // starter glyph is emitted. Pre-fix this failed on `%f`, `%b`, `%u`, `%s`,
  // `%k`. Scoped to paired sigs only — the lexicon also contains keys that
  // legitimately include parentheses (e.g. `%)`, `%(x.true.false)`), so a
  // blanket `%\S+` scan over all sigs would be ambiguous.
  test("every paired '%X (%x)' sig has both glyphs resolvable", () => {
    const pair = /^(%\S+)\s+\(\s*(%\S+)\s*\)\s*$/
    const pe = cases("prompt_escape")
    let n = 0
    for (const doc of lexicon.prompt_escape.values()) {
      const m = pair.exec(doc.sig)
      // Both groups are mandatory in the regex; guard each to narrow TS.
      if (!m?.[1] || !m[2]) continue
      n++
      for (const tok of [m[1], m[2]]) {
        try {
          pe.hit(tok, tok)
        } catch (err) {
          throw new Error(
            `sig=${doc.sig} token=${tok}: ${(err as Error).message}`,
          )
        }
      }
    }
    expect(n).toBeGreaterThan(0)
  })
})

describe("resolve round-trip (lexicon-wide)", () => {
  // Every documented id round-trips through `resolve` to itself, and the hit
  // carries the lexicon's own record — pins the direct-key step ahead of the
  // resolvers, without which template-key matching would shadow a literal id
  // (history `!n` recognized as `!str`).
  test.each(docCategories)("%s ids are stable under resolve", cat => {
    const map = lexicon[cat] as ReadonlyMap<string, unknown>
    if (map.size === 0) return
    const mismatched: { id: string; got: string | undefined }[] = []
    for (const [id, rec] of map) {
      const hit = resolve(lexicon, cat, id)
      if (hit?.record.id !== id || hit.record !== rec)
        mismatched.push({ id, got: hit?.record.id })
    }
    expect(mismatched).toEqual([])
  })

  // Categories whose id is a shell-safe slug distinct from the human-readable
  // `sig` (whitespace, argument placeholders): the close-variant resolver
  // must take the full-sig form (a flag's also parenthesized) to the slug id.
  test.each([
    ["redirection", ["%"]],
    ["param_expn_flag", ["%", "(%)"]],
    ["subscript_flag", ["%", "(%)"]],
  ] as const)(
    "%s sigs, in forms %j, resolve to their slug id",
    (cat, wraps) => {
      const map = lexicon[cat] as ReadonlyMap<string, { readonly sig: string }>
      const mismatched: { sig: string; id: string; got: string | undefined }[] =
        []
      let n = 0
      for (const [id, rec] of map) {
        if (!rec.sig || rec.sig === id) continue
        n++
        for (const sig of wraps.map(w => w.replaceAll("%", () => rec.sig))) {
          const got = resolve(lexicon, cat, sig)?.record.id as
            | string
            | undefined
          if (got !== id) mismatched.push({ sig, id, got })
        }
      }
      expect(n).toBeGreaterThan(0)
      expect(mismatched).toEqual([])
    },
  )
})

describe("resolve properties (lexicon-wide)", () => {
  const opts = [...lexicon.option.values()]
  if (!isNonEmpty(opts)) throw new Error("no options")
  // per-char random case, optional `_` before each char
  const spelled = fcu.element(opts).chain(o =>
    fc
      .tuple(
        ...[...o.id].map(ch => {
          const up = ch.toUpperCase()
          return fcu.element([ch, up, `_${ch}`, `_${up}`])
        }),
      )
      .map(cs => ({ o, raw: cs.join("") })),
  )

  test("every special param resolves through $id and ${id}", () => {
    for (const [id, record] of lexicon.special_param)
      for (const raw of [`$${id}`, `\${${id}}`])
        expect(resolve(lexicon, "special_param", raw)).toEqual({ record })
  })

  // Sound only while no option `x` coexists with an option `nox`.
  test("any case/underscore spelling of an option id resolves to it", () => {
    fc.assert(
      fc.property(spelled, ({ o, raw }) => {
        expect(resolve(lexicon, "option", raw)).toEqual({ record: o })
      }),
    )
  })

  test("a no-prefixed spelling resolves input-negated", () => {
    fc.assert(
      fc.property(
        spelled,
        fcu.element(["no", "NO", "no_", "No_"]),
        ({ o, raw }, no) => {
          expect(resolve(lexicon, "option", no + raw)).toEqual({
            record: o,
            feedback: NEGATED,
          })
        },
      ),
    )
  })

  test.each([
    ["job_spec", "%", "%number"],
    ["history_expn", "!", "!n"],
    ["history_expn", "!-", "!-n"],
  ] as const)("%s: %s + any digit run hits %s", (cat, pre, id) => {
    const { hit } = cases(cat)
    fc.assert(fc.property(fc.stringMatching(/^\d+$/), n => hit(pre + n, id)))
  })

  test("TRAP + [A-Z0-9]+ resolves to its literal record, else TRAPNAL", () => {
    const fn = (id: string) =>
      lexicon.special_function.get(mkDocumented("special_function", id))
    const literals = [...lexicon.special_function.keys()]
      .filter(id => /^TRAP[A-Z0-9]+$/.test(id))
      .map(id => id.slice("TRAP".length))
    if (!isNonEmpty(literals)) throw new Error("no TRAP records")
    const tail = fc.oneof(
      fcu.element(literals),
      fc.stringMatching(/^[A-Z0-9]+$/),
    )
    const cov = fcu.coverage({ literal: 20, fallback: 20 })
    fc.assert(
      fc.property(tail, tail => {
        const raw = `TRAP${tail}`
        const literal = fn(raw)
        cov.hit(literal ? "literal" : "fallback")
        expect(resolve(lexicon, "special_function", raw)?.record).toBe(
          literal ?? fn("TRAPNAL"),
        )
      }),
      { plugins: [cov.plugin] },
    )
  })

  // ASCII only: JS `trim` and Rust `str::trim` disagree beyond it (U+FEFF, U+0085).
  test("surrounding ASCII whitespace never changes the answer", () => {
    const { cases } = buildResolverFixture(lexicon, {
      packageVersion: "0",
      dataHash: "0",
    })
    const catRaw = fcu.element(docCategories).chain(cat => {
      const inputs = cases[cat].map(c => c.input)
      const raw = isNonEmpty(inputs)
        ? fc.oneof(fcu.element(inputs), fc.string())
        : fc.string()
      return raw.map(r => [cat, r] as const)
    })
    const ws = fc.string({
      unit: fcu.element([" ", "\t", "\n", "\r", "\v", "\f"]),
    })
    const cov = fcu.coverage({ hit: 15, miss: 25 })
    fc.assert(
      fc.property(catRaw, ws, ws, ([cat, raw], w1, w2) => {
        const bare = resolve(lexicon, cat, raw)
        const padded = resolve(lexicon, cat, w1 + raw + w2)
        expect(padded?.record).toBe(bare?.record)
        expect(padded?.feedback).toEqual(bare?.feedback)
        cov.hit(bare ? "hit" : "miss")
      }),
      { plugins: [cov.plugin] },
    )
  })
})

describe("resolveAll (category walk)", () => {
  const categoriesOf = (raw: string) =>
    resolveAll(lexicon, raw).map(hit => hit.record.category)

  test("walks classifyOrder: the richer record first on overlap", () => {
    expect(categoriesOf("for")).toEqual(["complex_command", "reserved_word"])
  })

  test.each<[string, DocCategory, DocCategory]>([
    // documented tie-breaks: tight identity resolvers beat option's
    // no_-stripping and job_spec's %string fallback
    ["nocorrect", "precmd_modifier", "option"],
    ["noglob", "precmd_modifier", "option"],
    ["TRAPHUP", "special_function", "option"],
    ["precmd_functions", "special_function", "option"],
    ["%n", "prompt_escape", "job_spec"],
    ["%2v", "prompt_escape", "job_spec"],
  ])("%s -> %s before %s", (raw, winner, loser) => {
    const cats = categoriesOf(raw)
    const w = cats.indexOf(winner)
    const l = cats.indexOf(loser)
    expect(w).toBeGreaterThanOrEqual(0)
    expect(l === -1 || l > w).toBe(true)
  })

  test("hits carry their records and feedback", () => {
    const [hit] = resolveAll(lexicon, "NO_AUTO_CD")
    if (hit?.record.category !== "option") {
      throw new Error("expected an option hit")
    }
    expect(hit.record).toBe(lexicon.option.get(hit.record.id))
    expect(hit.feedback).toEqual({ kind: "input-negated" })
  })

  test("history: a bare word designator or modifier is no token in a walk", () => {
    // Scoped lookup keeps the modifier/word-designator records reachable.
    expect(resolve(lexicon, "history_expn", "h")?.record.subKind).toBe(
      "modifier",
    )
    expect(categoriesOf("h")).not.toContain("history_expn")
    expect(categoriesOf("!42")).toContain("history_expn")
  })

  test.each([
    [":h", "h"],
    [":P", "P"],
    [":0", "0"],
    [":2-$", "x-y"],
  ])("history: %s names %s alone in a walk", (raw, id) => {
    expect(
      resolveAll(lexicon, raw).map(h => [h.record.category, h.record.id]),
    ).toEqual([["history_expn", id]])
  })

  test("nothing resolves: empty", () => {
    expect(resolveAll(lexicon, "not-a-real-token")).toEqual([])
    expect(resolveAll(lexicon, "")).toEqual([])
  })
})
