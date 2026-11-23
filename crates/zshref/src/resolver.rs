//! Per-category resolver dispatch, the category walk, and lossy-resolution
//! feedback. See root dev-docs/design.md §"Resolver feedback channel".
//
// MIRROR-OF: packages/zsh-lexicon/src/docs/resolver.ts
// MIRROR-OF: packages/zsh-lexicon/src/docs/normalize-option.ts
// MIRROR-OF: packages/zsh-lexicon/src/docs/types.ts (record fields read by
// name: `sig` / `groupOp` of `RedirectionDoc`, `hookArray` of `SpecialFunctionDoc`,
// `subKind` of `HistoryExpnDoc`)

use crate::lexicon::{CLASSIFY_ORDER, Category, DocCategory, INDEX, Lexicon, Record};
use serde::Serialize;
use serde_json::Value;

/// Lowercased remainder — possibly empty — after stripping a case-insensitive
/// `no_` or `no` prefix from `raw`. `None` if `raw` begins with neither.
pub fn strip_no_prefix(raw: &str) -> Option<String> {
    let lower = raw.trim().to_ascii_lowercase();
    lower
        .strip_prefix("no_")
        .or_else(|| lower.strip_prefix("no"))
        .map(str::to_string)
}

/// Lowercase + strip underscores, then trim. Mirrors `normalizeOptName` in `normalize-option.ts`.
pub fn normalize_option(raw: &str) -> String {
    let norm: String = raw
        .chars()
        .filter(|c| *c != '_')
        .flat_map(char::to_lowercase)
        .collect();
    norm.trim().to_string()
}

/// Lossy-resolution feedback from a per-category resolver: an option input
/// denoting the option's off state (`NO_` prefix or flipped-sign
/// single-letter flag), or a special-parameter name reached by dropping a
/// trailing `[subscript]` (`compstate[context]` → `compstate`).
/// Serializes as the kind-tagged object the tools emit; the `kind` values
/// are the TS union's literals, pinned by the fixture.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum ResolverFeedback {
    InputNegated,
    Subscripted { subscript: String },
}

impl ResolverFeedback {
    /// The union's JSON Schema — zsh-lexicon's, from `index.json`; the tool
    /// output schemas embed it as `Feedback`. A variant per `anyOf` branch,
    /// matched by the branch's `kind` const (the test below).
    pub fn schema() -> Value {
        INDEX.resolver_feedback_schema.clone()
    }
}

/// Resolved lexicon hit from "direct ∥ resolver, direct preferred" dispatch.
/// Carries enough for both docs' `{mdBody, feedback?}` and search's dedup-key + entry.
#[derive(Clone, Debug)]
pub struct ResolvedHit<'lex> {
    pub category: DocCategory,
    pub id: &'lex str,
    pub display: &'lex str,
    pub rec: &'lex Record,
    /// `None` for loss-free paths or non-emitting categories.
    pub feedback: Option<ResolverFeedback>,
}

/// Per-category resolver dispatch. See root dev-docs/design.md §"`resolve`: direct
/// ∥ resolver" and `resolve` in zsh-lexicon.
pub fn resolve_in<'lex>(
    lexicon: &'lex Lexicon,
    cat: DocCategory,
    raw: &str,
) -> Option<ResolvedHit<'lex>> {
    if let Some(h) = direct_lookup(lexicon, cat, raw) {
        return Some(h);
    }
    match cat.as_str() {
        "option" => resolve_option_via_resolver(lexicon, cat, raw),
        "redirection" => resolve_redir(lexicon, cat, raw),
        "history_expn" => resolve_history(lexicon, cat, raw),
        "subscript_flag" | "param_expn_flag" | "glob_flag" | "glob_qualifier" => {
            resolve_parens_agnostic_flag(lexicon, cat, raw)
        }
        "prompt_escape" => resolve_prompt_escape(lexicon, cat, raw),
        "job_spec" => resolve_job_spec(lexicon, cat, raw),
        "special_function" => resolve_special_function(lexicon, cat, raw),
        "special_param" => resolve_special_param(lexicon, cat, raw),
        _ => resolve_literal(lexicon, cat, raw),
    }
}

/// Resolve `raw` in every category, `CLASSIFY_ORDER` first to last, keeping
/// the hits the categories admit to a walk — one per category at most.
/// Mirrors `resolveAll`: the order and the admission rule are lexicon
/// properties, pinned by the fixture's `walk` section.
pub fn resolve_all<'lex>(lexicon: &'lex Lexicon, raw: &str) -> Vec<ResolvedHit<'lex>> {
    CLASSIFY_ORDER
        .iter()
        .filter_map(|&cat| resolve_in(lexicon, cat, raw).filter(|h| walk_admits(h, raw)))
        .collect()
}

/// Per-category admission to the walk: `history_expn` counts for event
/// designators, and for word designators and modifiers in their `:` form —
/// a bare one (`0`, `h`) is not a history token, though the scoped lookup
/// keeps finding it. Mirrors `walkAdmits`.
fn walk_admits(h: &ResolvedHit, raw: &str) -> bool {
    h.category.as_str() != "history_expn"
        || h.rec.sub_kind() == Some("event-designator")
        || raw.trim().starts_with(':')
}

fn make_hit<'lex>(
    cat: &'lex Category,
    rec: &'lex Record,
    feedback: Option<ResolverFeedback>,
) -> ResolvedHit<'lex> {
    ResolvedHit {
        category: cat.name,
        id: rec.id(),
        display: rec.display(),
        rec,
        feedback,
    }
}

fn find_by<'lex>(
    lexicon: &'lex Lexicon,
    cat: DocCategory,
    pred: impl Fn(&Record) -> bool,
    feedback: Option<ResolverFeedback>,
) -> Option<ResolvedHit<'lex>> {
    let cat = lexicon.category(cat);
    let rec = cat.records.iter().find(|r| pred(r))?;
    Some(make_hit(cat, rec, feedback))
}

fn find_by_id<'lex>(
    lexicon: &'lex Lexicon,
    cat: DocCategory,
    id: &str,
    feedback: Option<ResolverFeedback>,
) -> Option<ResolvedHit<'lex>> {
    find_by(lexicon, cat, |r| r.id() == id, feedback)
}

fn direct_lookup<'lex>(
    lexicon: &'lex Lexicon,
    cat: DocCategory,
    raw: &str,
) -> Option<ResolvedHit<'lex>> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    find_by_id(lexicon, cat, trimmed, None)
}

/// One prompt escape with its arguments, as zsh's `putpromptchar` reads it:
/// a numeric prefix `%[-][N]`, then a one-char escape (`%2v` → `%v`), a
/// braced argument (`%F{red}`, `%D{…}`), `%{…%}`, a conditional or a
/// truncation. The whole token must be one escape. Mirrors
/// `resolvePromptEscape`.
fn resolve_prompt_escape<'lex>(
    lexicon: &'lex Lexicon,
    cat: DocCategory,
    raw: &str,
) -> Option<ResolvedHit<'lex>> {
    find_by_id(lexicon, cat, &prompt_escape_key(raw.trim())?, None)
}

fn prompt_escape_key(t: &str) -> Option<String> {
    let b = t.as_bytes();
    if b.first() != Some(&b'%') {
        return None;
    }
    let i = prompt_prefix_end(b, 0);
    let x = t.get(i..)?.chars().next()?;
    let arg = &t[i + x.len_utf8()..];
    if arg.is_empty() {
        return Some(format!("%{x}"));
    }
    match x {
        'F' | 'K' => arg
            .strip_prefix('{')
            .and_then(|a| a.strip_suffix('}'))
            .is_some_and(|c| !c.contains('}'))
            .then(|| format!("%{x}")),
        'D' => arg
            .strip_prefix('{')
            .is_some_and(|a| term_is_last(a, b'}'))
            .then(|| "%D{string}".into()),
        '{' => brace_closes_at_end(b, i + 1).then(|| "%{...%}".into()),
        '(' => (prompt_cond_end(b, i) == Some(b.len())).then(|| "%(x.true-text.false-text)".into()),
        '<' | '>' => term_is_last(arg, x as u8).then(|| format!("%{x}string{x}")),
        '[' => trunc_bracket(arg).then(|| "%[xstring]".into()),
        _ => None,
    }
}

/// Index past the `%[-][N]` prefix of the escape whose `%` is at `i`.
fn prompt_prefix_end(b: &[u8], i: usize) -> usize {
    let mut j = i + 1;
    if b.get(j) == Some(&b'-') {
        j += 1;
    }
    while b.get(j).is_some_and(u8::is_ascii_digit) {
        j += 1;
    }
    j
}

/// Whether `s`'s first `term` not escaped by `\` is its last byte.
fn term_is_last(s: &str, term: u8) -> bool {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\\' && i + 1 < b.len() {
            i += 2;
        } else if b[i] == term {
            return i == b.len() - 1;
        } else {
            i += 1;
        }
    }
    false
}

/// Whether the `%{` before `from` closes, nesting counted, at the end.
fn brace_closes_at_end(b: &[u8], from: usize) -> bool {
    let mut depth = 1;
    let mut i = from;
    while i < b.len() {
        if b[i] != b'%' {
            i += 1;
            continue;
        }
        let j = prompt_prefix_end(b, i);
        match b.get(j) {
            Some(b'{') => depth += 1,
            Some(b'}') => {
                depth -= 1;
                if depth == 0 {
                    return j == b.len() - 1;
                }
            }
            _ => {}
        }
        i = j + 1;
    }
    false
}

/// `%[N<str]`'s part after `[`: `N`, the side, `str`, the `]`.
fn trunc_bracket(arg: &str) -> bool {
    let rest = arg.trim_start_matches(|c: char| c.is_ascii_digit());
    rest.strip_prefix('<')
        .or_else(|| rest.strip_prefix('>'))
        .is_some_and(|s| term_is_last(s, b']'))
}

/// The tests `%(x…)` documents (`prompt.c` reads any char, testing false).
const PROMPT_TESTS: &[u8] = b"!#?_C/c.~DdegjLlSTtvVw";

/// Index past the conditional whose `(` is at `i`: `N`, the test, an ASCII
/// separator, the true text up to it, the false text up to `)`.
fn prompt_cond_end(b: &[u8], i: usize) -> Option<usize> {
    let mut j = i + 1;
    while b.get(j).is_some_and(u8::is_ascii_digit) {
        j += 1;
    }
    let test = *b.get(j)?;
    let sep = *b.get(j + 1)?;
    if !PROMPT_TESTS.contains(&test) || !sep.is_ascii() {
        return None;
    }
    let t1 = prompt_text_end(b, j + 2, sep)?;
    Some(prompt_text_end(b, t1 + 1, b')')? + 1)
}

/// Index of the `end` closing the prompt text from `i`. `end` wins over an
/// escape, as in zsh; an escape is one char after its prefix, or a nested
/// conditional.
fn prompt_text_end(b: &[u8], mut i: usize, end: u8) -> Option<usize> {
    while i < b.len() {
        if b[i] == end {
            return Some(i);
        }
        if b[i] != b'%' {
            i += 1;
            continue;
        }
        let j = prompt_prefix_end(b, i);
        i = if b.get(j) == Some(&b'(') {
            prompt_cond_end(b, j)?
        } else {
            j + 1
        };
    }
    None
}

fn resolve_job_spec<'lex>(
    lexicon: &'lex Lexicon,
    cat: DocCategory,
    raw: &str,
) -> Option<ResolvedHit<'lex>> {
    let t = raw.trim();
    if !t.starts_with('%') {
        return None;
    }
    let key = match t {
        "%%" | "%+" | "%-" => t,
        _ => {
            let body = &t[1..];
            if body.is_empty() {
                return None;
            }
            if body.chars().all(|c| c.is_ascii_digit()) {
                "%number"
            } else if body.starts_with('?') {
                if body.len() > 1 {
                    "%?string"
                } else {
                    return None;
                }
            } else {
                "%string"
            }
        }
    };
    find_by_id(lexicon, cat, key, None)
}

/// Special-parameter resolver. Direct lookup happens in `resolve_in`; this
/// path strips the `$`/`${…}` sigil (the only way the punctuation params
/// `$#`, `$?`, … arrive) and handles the close-variant `IDENT[inner]`
/// subscript (see [`resolve_param_subscript`]).
fn resolve_special_param<'lex>(
    lexicon: &'lex Lexicon,
    cat: DocCategory,
    raw: &str,
) -> Option<ResolvedHit<'lex>> {
    let t = raw.trim();
    if let Some(name) = t.strip_prefix('$') {
        let name = name
            .strip_prefix('{')
            .and_then(|r| r.strip_suffix('}'))
            .unwrap_or(name);
        if !name.is_empty() {
            return find_by_id(lexicon, cat, name, None)
                .or_else(|| resolve_param_subscript(lexicon, cat, name));
        }
    }
    resolve_param_subscript(lexicon, cat, t)
}

/// Close-variant `IDENT[inner]` → `IDENT` (e.g. `compstate[context]` →
/// `compstate`, `words[CURRENT]` → `words`). Stripping is lossy; the
/// inner-subscript text surfaces as `ResolverFeedback::Subscripted`.
fn resolve_param_subscript<'lex>(
    lexicon: &'lex Lexicon,
    cat: DocCategory,
    raw: &str,
) -> Option<ResolvedHit<'lex>> {
    let t = raw.trim();
    let open = t.find('[')?;
    if !t.ends_with(']') || open == 0 || open + 1 >= t.len() - 1 {
        return None;
    }
    let ident = &t[..open];
    let inner = &t[open + 1..t.len() - 1];
    if inner.is_empty() {
        return None;
    }
    let bytes = ident.as_bytes();
    let first_ok = matches!(bytes[0], b'A'..=b'Z' | b'a'..=b'z' | b'_');
    if !first_ok {
        return None;
    }
    if !bytes[1..]
        .iter()
        .all(|b| matches!(b, b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'_'))
    {
        return None;
    }
    find_by_id(
        lexicon,
        cat,
        ident,
        Some(ResolverFeedback::Subscripted {
            subscript: inner.to_string(),
        }),
    )
}

fn resolve_special_function<'lex>(
    lexicon: &'lex Lexicon,
    cat: DocCategory,
    raw: &str,
) -> Option<ResolvedHit<'lex>> {
    let t = raw.trim();
    if t.is_empty() {
        return None;
    }
    // `<hook>_functions`: the hook record whose companion array that is.
    if let Some(h) = find_by(lexicon, cat, |r| r.str("hookArray") == t, None) {
        return Some(h);
    }
    if t.starts_with("TRAP")
        && t.len() > 4
        && t[4..]
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
    {
        return find_by_id(lexicon, cat, "TRAPNAL", None);
    }
    None
}

fn resolve_literal<'lex>(
    lexicon: &'lex Lexicon,
    cat: DocCategory,
    raw: &str,
) -> Option<ResolvedHit<'lex>> {
    find_by_id(lexicon, cat, raw.trim(), None)
}

fn resolve_option_via_resolver<'lex>(
    lexicon: &'lex Lexicon,
    cat: DocCategory,
    raw: &str,
) -> Option<ResolvedHit<'lex>> {
    let norm = normalize_option(raw);
    find_by_id(lexicon, cat, &norm, None)
        .or_else(|| {
            let stripped = strip_no_prefix(raw)?;
            let norm2 = normalize_option(&stripped);
            find_by_id(lexicon, cat, &norm2, Some(ResolverFeedback::InputNegated))
        })
        .or_else(|| resolve_option_flag(lexicon, cat, raw))
}

/// `-J` / `+J` against the plain-zsh single-letter table: the first record
/// in lexicon order with a `zsh`-table alias of that letter. Case is
/// significant (`-J` ≠ `-j`); sh/ksh-only letters never resolve. Negated
/// when the sign is not the alias' on-form.
fn resolve_option_flag<'lex>(
    lexicon: &'lex Lexicon,
    cat: DocCategory,
    raw: &str,
) -> Option<ResolvedHit<'lex>> {
    let t = raw.trim();
    let &[b'+' | b'-', letter] = t.as_bytes() else {
        return None;
    };
    if !letter.is_ascii_alphanumeric() {
        return None;
    }
    let (sign, letter) = t.split_at(1);
    let cat = lexicon.category(cat);
    cat.records.iter().find_map(|rec| {
        let alias = rec
            .flags()
            .find(|f| f.char == letter && f.valid_in("zsh"))?;
        let feedback = (alias.on != sign).then_some(ResolverFeedback::InputNegated);
        Some(make_hit(cat, rec, feedback))
    })
}

/// History resolver: a `:`-led token is one word designator or modifier; any
/// other names the event designator heading it, tail unvalidated. Mirrors
/// `resolveHistory`.
fn resolve_history<'lex>(
    lexicon: &'lex Lexicon,
    cat: DocCategory,
    raw: &str,
) -> Option<ResolvedHit<'lex>> {
    let t = raw.trim();
    if let Some(c) = t.strip_prefix(':') {
        return resolve_history_component(lexicon, cat, c);
    }
    find_by_id(lexicon, cat, history_event_key(t)?, None)
}

/// Mirrors `historyEventKey`: the branches dispatch on the character
/// after `!`, so a `!str` word never starts with one that starts another
/// event form.
fn history_event_key(t: &str) -> Option<&'static str> {
    if let Some(rest) = t.strip_prefix('^') {
        let second = rest.find('^')?;
        if second == 0 {
            return None;
        }
        return (!rest[second + 1..].is_empty()).then_some("!!");
    }

    let rest = t.strip_prefix('!')?;
    if let Some(tail) = rest.strip_prefix('!') {
        return is_event_tail(tail).then_some("!!");
    }
    if let Some(tail) = rest.strip_prefix('#') {
        return is_event_tail(tail).then_some("!#");
    }
    if let Some(body) = rest.strip_prefix('{') {
        return (body.len() > 1 && body.ends_with('}')).then_some("!{...}");
    }
    if let Some(body) = rest.strip_prefix('?') {
        // The string runs to a closing `?`, or to the end.
        return match body.split_once('?') {
            None => !body.is_empty(),
            Some((s, tail)) => !s.is_empty() && is_event_tail(tail),
        }
        .then_some("!?str[?]");
    }
    if let Some(n) = rest.strip_prefix('-') {
        return after_digits(n).filter(|t| is_event_tail(t)).map(|_| "!-n");
    }
    if let Some(tail) = after_digits(rest) {
        return is_event_tail(tail).then_some("!n");
    }
    if rest.starts_with(['=', '(']) {
        return None; // not a history expansion
    }
    let end = rest
        .find(|c: char| c.is_whitespace() || "!:^$*%".contains(c))
        .unwrap_or(rest.len());
    let (word, tail) = rest.split_at(end);
    match word {
        "" => (!tail.is_empty() && is_event_tail(tail)).then_some("!"),
        _ => is_event_tail(tail).then_some("!str"),
    }
}

/// What follows a non-empty leading digit run; `None` without one.
fn after_digits(s: &str) -> Option<&str> {
    let tail = s.trim_start_matches(|c: char| c.is_ascii_digit());
    (tail.len() < s.len()).then_some(tail)
}

/// Mirrors `EVENT_TAIL`, optional: empty, `:` and more, or a colon-less word
/// designator (`^`, `$`, `*`, `%` and more).
fn is_event_tail(tail: &str) -> bool {
    tail.is_empty()
        || tail.strip_prefix(':').is_some_and(|r| !r.is_empty())
        || tail.starts_with(['^', '$', '*', '%'])
}

/// One word designator or modifier, its `:` stripped. Mirrors
/// `resolveHistoryComponent`: a modifier key must name a modifier record.
fn resolve_history_component<'lex>(
    lexicon: &'lex Lexicon,
    cat: DocCategory,
    c: &str,
) -> Option<ResolvedHit<'lex>> {
    if let Some(key) = word_designator_key(c) {
        return find_by_id(lexicon, cat, key, None);
    }
    find_by_id(lexicon, cat, modifier_key(c)?, None)
        .filter(|h| h.rec.sub_kind() == Some("modifier"))
}

/// Mirrors `wordDesignatorKey`.
fn word_designator_key(c: &str) -> Option<&str> {
    if matches!(c, "0" | "^" | "$" | "%" | "*") {
        return Some(c);
    }
    if is_word_number(c) {
        return Some("n");
    }
    if let Some((x, y)) = c.split_once('-') {
        if y.is_empty() {
            return is_range_word(x).then_some("x-");
        }
        return ((x.is_empty() || is_range_word(x)) && is_range_word(y)).then_some("x-y");
    }
    c.strip_suffix('*')
        .filter(|x| is_range_word(x))
        .map(|_| "x*")
}

fn is_word_number(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_digit())
}

/// Mirrors `WORD`: a range endpoint.
fn is_range_word(s: &str) -> bool {
    matches!(s, "^" | "$") || is_word_number(s)
}

/// Mirrors `modifierKey`.
fn modifier_key(c: &str) -> Option<&str> {
    let unglobal = c.strip_prefix('g').unwrap_or(c);
    if unglobal.strip_prefix('s').is_some_and(|r| !r.is_empty()) {
        return Some("s");
    }
    if unglobal == "&" {
        return Some("&");
    }
    if c.strip_prefix(['h', 't']).is_some_and(is_word_number) {
        return Some(&c[..1]);
    }
    (c.chars().count() == 1 && c != "s").then_some(c)
}

fn resolve_parens_agnostic_flag<'lex>(
    lexicon: &'lex Lexicon,
    cat: DocCategory,
    raw: &str,
) -> Option<ResolvedHit<'lex>> {
    let t = raw.trim();
    try_flag_key(lexicon, cat, t, false)
        .or_else(|| try_flag_key(lexicon, cat, flag_inner_key(cat, t)?, true))
        .or_else(|| {
            let key = match cat.as_str() {
                "glob_flag" => glob_flag_arg_key(t)?,
                "param_expn_flag" => repeated_param_flag_key(t)?,
                _ => return None,
            };
            find_by_id(lexicon, cat, key, None)
        })
}

/// `t` unwrapped from its parens and the category's marker prefix. Mirrors
/// `flagInnerKey`.
fn flag_inner_key(cat: DocCategory, t: &str) -> Option<&str> {
    let inner = t.strip_prefix('(')?.strip_suffix(')')?;
    let stripped = match cat.as_str() {
        "glob_flag" => inner.strip_prefix('#').unwrap_or(inner),
        "glob_qualifier" => inner.strip_prefix("#q").unwrap_or(inner),
        _ => inner,
    };
    (!stripped.is_empty()).then_some(stripped)
}

/// `param_expn_flag` letters repeated as the manual documents, inside
/// parens: `q` two to four times or once with `-` / `+`; `%`, `A`, `m`
/// twice; `~` toggling, any number of times. Mirrors `repeatedParamFlagKey`.
fn repeated_param_flag_key(t: &str) -> Option<&'static str> {
    let inner = t.strip_prefix('(')?.strip_suffix(')')?;
    match inner {
        "qq" | "qqq" | "qqqq" | "q-" | "q+" => Some("q"),
        "%%" => Some("%"),
        "AA" => Some("A"),
        "mm" => Some("m"),
        _ if inner.len() >= 2 && inner.bytes().all(|b| b == b'~') => Some("~"),
        _ => None,
    }
}

/// `glob_flag` arguments, in the `(#…)` form zsh writes (`pattern.c`): `a`
/// takes an error count up to 254, `c` optional bounds `N,M`. Mirrors
/// `globFlagArgKey`.
fn glob_flag_arg_key(t: &str) -> Option<&'static str> {
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    let inner = t.strip_prefix("(#")?.strip_suffix(')')?;
    if let Some(n) = inner.strip_prefix('a') {
        let ok = !n.is_empty() && digits(n) && n.parse::<u32>().is_ok_and(|n| n <= 254);
        return ok.then_some("a");
    }
    let bounds = inner.strip_prefix('c')?;
    let (lo, hi) = bounds.split_once(',').unwrap_or((bounds, ""));
    (digits(lo) && digits(hi)).then_some("c")
}

/// Try a key against the flag map. For categories whose flags take
/// delimited arguments (`param_expn_flag`, `subscript_flag`), also accepts
/// an argument-taking flag in its display form (`g:opts:`) or with
/// arguments as zsh delimits them (`flag_args`); an argument zsh rejects
/// misses, as does one the enclosing construct cannot hold. Mirrors
/// `tryFlagKey`.
fn try_flag_key<'lex>(
    lexicon: &'lex Lexicon,
    cat: DocCategory,
    key: &str,
    in_parens: bool,
) -> Option<ResolvedHit<'lex>> {
    if let Some(h) = find_by_id(lexicon, cat, key, None) {
        return Some(h);
    }
    if !matches!(cat.as_str(), "param_expn_flag" | "subscript_flag") {
        return None;
    }
    let letter = key.chars().next()?.len_utf8();
    let h = find_by_id(lexicon, cat, &key[..letter], None)?;
    let arity = h.rec.args().count();
    if arity == 0 {
        return None;
    }
    if key == h.display {
        return Some(h);
    }
    let args = flag_args(&key[letter..], in_parens)?;
    let ok = args.len() <= arity
        && args.iter().all(|a| flag_arg_ok(cat, h.id, a))
        && balanced_in_enclosing(cat, key);
    ok.then_some(h)
}

/// The construct a flag sits in — `${…}`, `[…]` — closes at its first
/// unbalanced closer: `(j{,})` lexes, `(j},})` and `(j:}:)` do not.
/// Mirrors `balancedInEnclosing`.
fn balanced_in_enclosing(cat: DocCategory, key: &str) -> bool {
    let (open, close) = match cat.as_str() {
        "param_expn_flag" => ('{', '}'),
        "subscript_flag" => ('[', ']'),
        _ => return true,
    };
    let mut depth = 0usize;
    for c in key.chars() {
        if c == open {
            depth += 1;
        } else if c == close {
            let Some(d) = depth.checked_sub(1) else {
                return false;
            };
            depth = d;
        }
    }
    depth == 0
}

/// Arguments zsh checks (`subst.c`): the letters `g` and `Z` take; `_`
/// takes none yet. Mirrors `FLAG_ARG_CHECK`.
fn flag_arg_ok(cat: DocCategory, id: &str, arg: &str) -> bool {
    let allowed = match (cat.as_str(), id) {
        ("param_expn_flag", "g") => "eoc",
        ("param_expn_flag", "Z") => "cCn",
        ("param_expn_flag", "_") => "",
        _ => return true,
    };
    arg.chars().all(|c| allowed.contains(c))
}

/// A flag's arguments, each delimited as zsh's `get_strarg` reads one (an
/// opening bracket closes with its partner, any other delimiter with
/// itself; no nesting, no escapes), all opened by the first one's
/// delimiter: inside parens any visible ASCII (zsh takes any character);
/// bare `:` only, else `lala` would read as `l` with an argument. `None`
/// unless they span `rest` exactly. Mirrors `flagArgs`.
fn flag_args(rest: &str, in_parens: bool) -> Option<Vec<&str>> {
    let open = rest.chars().next()?;
    let delim_ok = if in_parens {
        open.is_ascii_graphic()
    } else {
        open == ':'
    };
    if !delim_ok {
        return None;
    }
    let close = match open {
        '(' => ')',
        '[' => ']',
        '{' => '}',
        '<' => '>',
        c => c,
    };
    let mut args = Vec::new();
    let mut tail = rest;
    while !tail.is_empty() {
        let body = tail.strip_prefix(open)?;
        let end = body.find(close)?;
        args.push(&body[..end]);
        tail = &body[end + close.len_utf8()..];
    }
    Some(args)
}

fn resolve_redir<'lex>(
    lexicon: &'lex Lexicon,
    cat: DocCategory,
    raw: &str,
) -> Option<ResolvedHit<'lex>> {
    // Sig-form close-variant: `> word` → its shell-safe id `>_word`.
    let sig_slug: String = raw.split_whitespace().collect::<Vec<_>>().join("_");
    if !sig_slug.is_empty()
        && let Some(h) = find_by_id(lexicon, cat, &sig_slug, None)
    {
        return Some(h);
    }
    let text = raw.trim().trim_start_matches(|c: char| c.is_ascii_digit());
    if text.is_empty() {
        return None;
    }
    if text == "<<" || text == "<<-" {
        return None;
    }
    if let Some(delim) = text.strip_prefix("<<-") {
        if !delim.is_empty() {
            return find_by_id(lexicon, cat, "<<[-]_word", None);
        }
    } else if text.starts_with("<<") && !text.starts_with("<<<") {
        let delim = &text[2..];
        if !delim.is_empty() {
            return find_by_id(lexicon, cat, "<<[-]_word", None);
        }
    }

    let redirs = lexicon.category(cat);
    let docs: Vec<(&str, &str, &Record)> = redirs
        .records
        .iter()
        .map(|r| (r.str("sig"), r.str("groupOp"), r))
        .collect();

    let group_op = docs
        .iter()
        .filter(|(_, g, _)| text.starts_with(*g))
        .map(|(_, g, _)| *g)
        .max_by_key(|g| g.len())?;

    let matched: Vec<_> = docs.iter().filter(|(_, g, _)| *g == group_op).collect();
    fn unique_hit<'lex>(
        cat: &'lex Category,
        entries: &[&(&str, &str, &'lex Record)],
    ) -> Option<ResolvedHit<'lex>> {
        if entries.len() == 1 {
            let (_, _, rec) = entries[0];
            Some(make_hit(cat, rec, None))
        } else {
            None
        }
    }
    if let Some(v) = unique_hit(redirs, &matched) {
        return Some(v);
    }

    let want_kind = tail_kind_of(text[group_op.len()..].trim_start());
    let narrowed: Vec<_> = matched
        .iter()
        .copied()
        .filter(|(sig, go, _)| sig[go.len()..].trim_start() == want_kind)
        .collect();
    unique_hit(redirs, &narrowed)
}

fn tail_kind_of(tail: &str) -> &str {
    match tail {
        "" => "",
        "-" | "p" => tail,
        t if t.chars().all(|c| c.is_ascii_digit()) => "number",
        _ => "word",
    }
}

#[cfg(test)]
mod tests {
    //! Behavioural conformance to zsh-lexicon's resolver fixture: the answers the
    //! TS resolvers give for pinned and generated inputs, released with the
    //! lexicon.
    use super::*;
    use crate::lexicon::{DOC_CATEGORIES, load_lexicon, resolver_fixture_path};
    use serde::Deserialize;
    use serde_json::json;

    /// The fixture shape this test reads: `ResolverFixtureJson.version` in zsh-lexicon.
    const FIXTURE_VERSION: u32 = 2;

    #[derive(Deserialize)]
    struct Fixture {
        version: u32,
        #[serde(rename = "packageVersion")]
        package_version: String,
        #[serde(rename = "dataHash")]
        data_hash: String,
        cases: serde_json::Map<String, Value>,
        walk: Vec<WalkCase>,
    }

    #[derive(Deserialize)]
    struct Case {
        input: String,
        id: Option<String>,
        feedback: Option<Value>,
    }

    #[derive(Deserialize)]
    struct WalkCase {
        input: String,
        hits: Vec<WalkHit>,
    }

    #[derive(Deserialize, PartialEq, Debug)]
    struct WalkHit {
        category: String,
        id: String,
        feedback: Option<Value>,
    }

    #[test]
    fn resolver_conforms_to_fixture() {
        let lexicon = load_lexicon().expect("load_lexicon");
        let path = resolver_fixture_path();
        let text = std::fs::read_to_string(&path).unwrap_or_else(|e| {
            panic!(
                "{}: {e}\nthe fixture is refreshed together with the lexicon: \
                 `make cli-test` (monorepo) or `make cli-vendored-test` (vendored)",
                path.display()
            )
        });
        let fixture: Fixture = serde_json::from_str(&text).expect("fixture parses");

        assert_eq!(
            fixture.version,
            FIXTURE_VERSION,
            "{} is version {}; this test reads version {FIXTURE_VERSION} — stale data, or a test behind the format (dev-docs/data-sync.md)",
            path.display(),
            fixture.version
        );
        let same_build = "fixture and embedded index.json come from different zsh-lexicon builds \
                          — rebuild through the make target, not plain `cargo test`";
        assert_eq!(
            fixture.package_version, lexicon.index.package_version,
            "{same_build}"
        );
        assert_eq!(fixture.data_hash, lexicon.index.data_hash, "{same_build}");
        let fixture_cats: Vec<&str> = fixture.cases.keys().map(String::as_str).collect();
        let doc_cats: Vec<&str> = DOC_CATEGORIES.iter().map(|c| c.as_str()).collect();
        assert_eq!(fixture_cats, doc_cats);

        let mut mismatches: Vec<String> = Vec::new();
        for (cat, cases) in &fixture.cases {
            let cases: Vec<Case> = serde_json::from_value(cases.clone()).expect("cases parse");
            assert!(!cases.is_empty(), "{cat}: no cases");
            let category: DocCategory = cat.parse().expect("fixture category is documented");
            for case in cases {
                let hit = resolve_in(&lexicon, category, &case.input);
                let got = (
                    hit.as_ref().map(|h| h.id.to_string()),
                    hit.as_ref()
                        .and_then(|h| h.feedback.as_ref().map(|fb| json!(fb))),
                );
                let want = (case.id, case.feedback);
                if got != want {
                    mismatches.push(format!(
                        "{cat} / {:?}: expected {want:?}, got {got:?}",
                        case.input
                    ));
                }
            }
        }
        assert!(
            mismatches.is_empty(),
            "resolver.rs disagrees with the fixture:\n  {}",
            mismatches.join("\n  ")
        );

        // The walk: order and admission, the tool layer's tie-break.
        assert!(!fixture.walk.is_empty(), "walk: no cases");
        let mut walk_mismatches: Vec<String> = Vec::new();
        for case in fixture.walk {
            let got: Vec<WalkHit> = resolve_all(&lexicon, &case.input)
                .iter()
                .map(|h| WalkHit {
                    category: h.category.to_string(),
                    id: h.id.to_string(),
                    feedback: h.feedback.as_ref().map(|fb| json!(fb)),
                })
                .collect();
            if got != case.hits {
                walk_mismatches.push(format!(
                    "walk / {:?}: expected {:?}, got {got:?}",
                    case.input, case.hits
                ));
            }
        }
        assert!(
            walk_mismatches.is_empty(),
            "resolver.rs walk disagrees with the fixture:\n  {}",
            walk_mismatches.join("\n  ")
        );
    }

    // Cross-language pin: the schema is zsh-lexicon's (`index.json`), one
    // `anyOf` branch per kind closed on its `kind` const, so a variant
    // validating against the branch of its own tag ties the enum's serde
    // tags and arity to TS; one sample per branch ties the kind set.
    #[test]
    fn every_feedback_kind_validates_against_its_schema_branch() {
        let samples = [
            ResolverFeedback::InputNegated,
            ResolverFeedback::Subscripted {
                subscript: "context".into(),
            },
        ];
        let schema = ResolverFeedback::schema();
        let branches = schema["anyOf"]
            .as_array()
            .expect("feedback schema is an anyOf");
        assert_eq!(samples.len(), branches.len());
        let union = jsonschema::draft202012::options()
            .build(&schema)
            .expect("feedback schema compiles");
        for fb in &samples {
            let v = json!(fb);
            let kind = v["kind"].as_str().expect("kind tag");
            let branch = branches
                .iter()
                .find(|b| b["properties"]["kind"]["const"] == kind)
                .unwrap_or_else(|| panic!("no schema branch for kind {kind}"));
            let validator = jsonschema::draft202012::options()
                .build(branch)
                .expect("kind branch compiles");
            assert!(validator.is_valid(&v), "{v} fails {branch}");
            assert!(union.is_valid(&v), "{v} fails the union schema");
        }
    }
}
