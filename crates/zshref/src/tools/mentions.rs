//! `zsh_mentions` — records whose title or rendered markdown contains
//! literal text: exact, case-sensitive; no regex, no fuzzy. Several `text`
//! values AND together, as `text` and `category` do.
//!
//! Widening: a `text` that is another spelling of a shell option name
//! (`ksharrays`, `NO_KSH_ARRAYS`) also searches the option's display name
//! (`KSH_ARRAYS`), echoed in `alsoSearched`. Name form only — not `-J` /
//! `+J`, not other categories' resolvers (`(.)` would widen to `.`) — and
//! not when `text` names a non-option record (`zle`, `exec`): those widen
//! into unrelated hits.
//!
//! Ranking: a title hit first, then occurrence count, then lexicon order.
//! Snippets: `BEFORE` chars before and `AFTER` after each hit, trimmed to
//! whole words; overlapping windows join; at most `MAX_SNIPPETS` per record,
//! picked to show each `text` before showing one twice.

use crate::lexicon::{DocCategory, Lexicon, Record};
use crate::resolver::{normalize_option, strip_no_prefix};
use crate::tools::envelope::Envelope;
use crate::tools::schema::{MatchShape, Shape, limit, non_null, output_schema, texts};
use crate::tools::{Field, Tool, ToolName, prose};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::cmp::Reverse;

/// Cap on `snippets[]` per match; `hits` still counts every occurrence.
pub const MAX_SNIPPETS: usize = 2;
/// Below `search` / `list`'s default: each match carries snippets.
pub const DEFAULT_LIMIT: u32 = 10;
const BEFORE: usize = 40;
const AFTER: usize = 80;

fn default_limit() -> u32 {
    DEFAULT_LIMIT
}

pub fn tool(lexicon: &Lexicon) -> Tool {
    let mut output = output_schema(
        &MatchShape {
            hits: true,
            snippets: true,
            ..MatchShape::default()
        },
        lexicon,
    );
    // The one envelope key beyond the shared three, present only when
    // widening happened.
    output["properties"]["alsoSearched"] = json!({
        "type": "array",
        "minItems": 1,
        "items": { "type": "string", "minLength": 1 },
    });
    Tool::new(
        ToolName::Mentions,
        prose::mentions(lexicon.index),
        vec![
            Field::required("text", prose::text(), Shape::Texts),
            Field::optional(
                "category",
                prose::filter_category(lexicon.index),
                Shape::Category,
            ),
            Field::limit(DEFAULT_LIMIT),
        ],
        output,
        run,
    )
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    #[serde(deserialize_with = "texts")]
    text: Vec<String>,
    #[serde(default, deserialize_with = "non_null")]
    category: Option<DocCategory>,
    #[serde(default = "default_limit", deserialize_with = "limit")]
    limit: u32,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Match<'lex> {
    category: DocCategory,
    id: &'lex str,
    display: &'lex str,
    #[serde(skip_serializing_if = "Option::is_none")]
    sub_kind: Option<&'lex str>,
    hits: usize,
    snippets: Vec<String>,
}

fn run(input: Input, lexicon: &Lexicon) -> Result<Value> {
    let mut terms: Vec<&str> = Vec::new();
    for t in &input.text {
        if !terms.contains(&t.as_str()) {
            terms.push(t);
        }
    }
    if terms.iter().any(|t| t.trim().is_empty()) {
        return Envelope::new(Vec::<Match>::new(), 0).to_value();
    }
    // Per term, its needles: the term, then its widened option name.
    let groups: Vec<Vec<&str>> = terms
        .iter()
        .map(|t| std::iter::once(*t).chain(widen(lexicon, t)).collect())
        .collect();
    let mut also: Vec<&str> = Vec::new();
    for &w in groups.iter().flat_map(|g| &g[1..]) {
        if !also.contains(&w) {
            also.push(w);
        }
    }

    let mut found: Vec<(bool, Match)> = lexicon
        .categories
        .iter()
        .filter(|cat| input.category.is_none_or(|f| cat.name == f))
        .flat_map(|cat| cat.records.iter().map(move |rec| (cat.name, rec)))
        .filter_map(|(cat, rec)| scan(cat, rec, &groups))
        .collect();
    // Stable: ties keep lexicon order.
    found.sort_by_key(|(in_title, m)| (Reverse(*in_title), Reverse(m.hits)));

    let total = found.len();
    let matches: Vec<Match> = found
        .into_iter()
        .take(input.limit as usize)
        .map(|(_, m)| m)
        .collect();
    let mut out = Envelope::new(matches, total).to_value()?;
    if !also.is_empty() {
        out["alsoSearched"] = json!(also);
    }
    Ok(out)
}

/// The canonical option display name `text` spells differently, if any.
fn widen<'lex>(lexicon: &'lex Lexicon, text: &str) -> Option<&'lex str> {
    let is_option = |cat: DocCategory| cat.as_str() == "option";
    let trimmed = text.trim();
    let names_other_record = lexicon
        .categories
        .iter()
        .filter(|cat| !is_option(cat.name))
        .flat_map(|cat| &cat.records)
        .any(|r| r.id().eq_ignore_ascii_case(trimmed) || r.display().eq_ignore_ascii_case(trimmed));
    if names_other_record {
        return None;
    }
    let options = lexicon.categories.iter().find(|cat| is_option(cat.name))?;
    let find = |norm: String| options.records.iter().find(|r| r.id() == norm);
    let rec =
        find(normalize_option(text)).or_else(|| find(normalize_option(&strip_no_prefix(text)?)))?;
    (rec.display() != text).then_some(rec.display())
}

/// A byte range into the haystack.
type Span = (usize, usize);

/// One stretch of overlapping occurrences, and which terms (indices into
/// the needle groups) occur in it.
#[derive(Debug)]
struct Hit {
    span: Span,
    terms: Vec<usize>,
}

/// `(title hit?, match)` when every term's needle group occurs in `rec`'s
/// title or body.
fn scan<'lex>(
    category: DocCategory,
    rec: &'lex Record,
    groups: &[Vec<&str>],
) -> Option<(bool, Match<'lex>)> {
    let title = rec.title();
    let hay = format!("{title}\n\n{}", rec.md_body());

    let mut spans: Vec<(usize, usize, usize)> = Vec::new();
    for (term, needles) in groups.iter().enumerate() {
        let before = spans.len();
        for n in needles {
            spans.extend(hay.match_indices(n).map(|(i, m)| (i, i + m.len(), term)));
        }
        if spans.len() == before {
            return None;
        }
    }
    spans.sort_unstable();
    // One hit per stretch of overlapping occurrences: `KSH_ARRAYS` inside
    // `NO_KSH_ARRAYS` is not a second hit.
    let mut hits: Vec<Hit> = Vec::new();
    for (s, e, term) in spans {
        match hits.last_mut() {
            Some(last) if s < last.span.1 => {
                last.span.1 = last.span.1.max(e);
                if !last.terms.contains(&term) {
                    last.terms.push(term);
                }
            }
            _ => hits.push(Hit {
                span: (s, e),
                terms: vec![term],
            }),
        }
    }
    let in_title = hits.iter().any(|h| h.span.0 < title.len());

    Some((
        in_title,
        Match {
            category,
            id: rec.id(),
            display: rec.display(),
            sub_kind: rec.sub_kind(),
            hits: hits.len(),
            snippets: snippets(&hay, &hits),
        },
    ))
}

/// An excerpt range around one or more joined hits.
struct Window {
    span: Span,
    first_hit: usize,
    last_hit_end: usize,
    terms: Vec<usize>,
}

/// Markdown excerpts around `hits` (sorted, disjoint), whitespace collapsed,
/// `…` where cut. In document order; a window showing a not-yet-shown term
/// is picked before one repeating a term.
fn snippets(hay: &str, hits: &[Hit]) -> Vec<String> {
    let mut windows: Vec<Window> = Vec::new();
    for h in hits {
        let (s, e) = h.span;
        let w = (chars_back(hay, s, BEFORE), chars_fwd(hay, e, AFTER));
        match windows.last_mut() {
            Some(last) if w.0 <= last.span.1 => {
                last.span.1 = w.1;
                last.last_hit_end = e;
                for t in &h.terms {
                    if !last.terms.contains(t) {
                        last.terms.push(*t);
                    }
                }
            }
            _ => windows.push(Window {
                span: w,
                first_hit: s,
                last_hit_end: e,
                terms: h.terms.clone(),
            }),
        }
    }

    let mut picked = vec![false; windows.len()];
    let mut shown: Vec<usize> = Vec::new();
    let mut n = 0;
    for (i, w) in windows.iter().enumerate() {
        if n < MAX_SNIPPETS && w.terms.iter().any(|t| !shown.contains(t)) {
            picked[i] = true;
            n += 1;
            shown.extend(&w.terms);
        }
    }
    for p in &mut picked {
        if n < MAX_SNIPPETS && !*p {
            *p = true;
            n += 1;
        }
    }

    windows
        .iter()
        .zip(picked)
        .filter(|(_, p)| *p)
        .map(|(w, _)| excerpt(hay, w))
        .collect()
}

fn excerpt(hay: &str, w: &Window) -> String {
    let (a, b) = w.span;
    // Trim to whole words without cutting into a hit.
    let a = if a == 0 {
        0
    } else {
        hay[a..w.first_hit]
            .char_indices()
            .find(|(_, c)| c.is_whitespace())
            .map_or(a, |(k, c)| a + k + c.len_utf8())
    };
    let b = if b == hay.len() {
        b
    } else {
        hay[w.last_hit_end..b]
            .rfind(char::is_whitespace)
            .map_or(b, |k| w.last_hit_end + k)
    };
    let body = hay[a..b].split_whitespace().collect::<Vec<_>>().join(" ");
    let head = if a > 0 { "…" } else { "" };
    let tail = if b < hay.len() { "…" } else { "" };
    format!("{head}{body}{tail}")
}

/// Byte index `n` chars before `i` (clamped to 0).
fn chars_back(s: &str, i: usize, n: usize) -> usize {
    s[..i].char_indices().rev().nth(n - 1).map_or(0, |(j, _)| j)
}

/// Byte index `n` chars after `i` (clamped to the end).
fn chars_fwd(s: &str, i: usize, n: usize) -> usize {
    s[i..].char_indices().nth(n).map_or(s.len(), |(j, _)| i + j)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexicon::load_lexicon;
    use std::collections::BTreeSet;
    use std::sync::LazyLock;

    static LEXICON: LazyLock<Lexicon> = LazyLock::new(|| load_lexicon().expect("load_lexicon"));

    fn call(input: Value) -> Value {
        tool(&LEXICON).call(&input, &LEXICON).expect("mentions")
    }

    fn ids(out: &Value) -> Vec<(String, String)> {
        out["matches"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| {
                (
                    m["category"].as_str().unwrap().to_owned(),
                    m["id"].as_str().unwrap().to_owned(),
                )
            })
            .collect()
    }

    fn hit(s: usize, e: usize, term: usize) -> Hit {
        Hit {
            span: (s, e),
            terms: vec![term],
        }
    }

    #[test]
    fn widens_option_spellings_to_the_display_name() {
        for text in ["ksharrays", "kshArrays", "NO_KSH_ARRAYS", "noksharrays"] {
            let out = call(json!({ "text": text, "limit": 0 }));
            assert_eq!(out["alsoSearched"], json!(["KSH_ARRAYS"]), "{text}");
        }
        let canonical = call(json!({ "text": "KSH_ARRAYS", "limit": 100 }));
        assert!(canonical.get("alsoSearched").is_none());
        let widened = call(json!({ "text": "ksharrays", "limit": 100 }));
        // The widened set covers the canonical one.
        let w = ids(&widened);
        assert!(ids(&canonical).iter().all(|k| w.contains(k)));
        let two = call(json!({ "text": ["ksharrays", "extendedglob"], "limit": 0 }));
        assert_eq!(two["alsoSearched"], json!(["KSH_ARRAYS", "EXTENDED_GLOB"]));
    }

    #[test]
    fn does_not_widen_flags_other_records_or_other_categories() {
        for text in ["-J", "+J", "zle", "exec", "Emacs", "(.)", "%1", "h"] {
            let out = call(json!({ "text": text, "limit": 0 }));
            assert!(out.get("alsoSearched").is_none(), "{text}: {out}");
        }
    }

    #[test]
    fn exact_case_sensitive_and_title_hits_rank_first() {
        let out = call(json!({ "text": "REPLY", "limit": 100 }));
        assert_eq!(
            ids(&out)[0],
            ("special_param".to_owned(), "REPLY".to_owned())
        );
        for m in out["matches"].as_array().unwrap() {
            let snippets = m["snippets"].as_array().unwrap();
            assert!(!snippets.is_empty() && snippets.len() <= MAX_SNIPPETS);
            assert!(
                snippets
                    .iter()
                    .all(|s| s.as_str().unwrap().contains("REPLY"))
            );
            assert!(m["hits"].as_u64().unwrap() as usize >= snippets.len());
        }
        let lower = call(json!({ "text": "reply", "limit": 100 }));
        assert!(!ids(&lower).contains(&("special_param".to_owned(), "REPLY".to_owned())));
    }

    #[test]
    fn empty_text_and_category_filter() {
        for text in [json!("  "), json!(["KSH_ARRAYS", ""])] {
            let out = call(json!({ "text": text }));
            assert_eq!(out["matchesTotal"], 0, "{text}");
        }
        let out = call(json!({ "text": "KSH_ARRAYS", "category": "subscript_flag" }));
        assert!(
            out["matches"]
                .as_array()
                .unwrap()
                .iter()
                .all(|m| m["category"] == "subscript_flag")
        );
        assert!(out["matchesTotal"].as_u64().unwrap() > 0);
    }

    #[test]
    fn several_texts_are_the_intersection() {
        let all = |text: Value| -> BTreeSet<(String, String)> {
            ids(&call(json!({ "text": text, "limit": 100_000 })))
                .into_iter()
                .collect()
        };
        for (a, b) in [("REPLY", "read"), ("ksharrays", "$"), ("zle -N", "WIDGET")] {
            let both = all(json!([a, b]));
            let expected: BTreeSet<_> = all(json!(a))
                .intersection(&all(json!(b)))
                .cloned()
                .collect();
            assert_eq!(both, expected, "{a} AND {b}");
            assert!(!both.is_empty(), "{a} AND {b}: pick a pair that co-occurs");
        }
        assert_eq!(
            call(json!({ "text": ["REPLY"] })),
            call(json!({ "text": "REPLY" }))
        );
        assert_eq!(
            call(json!({ "text": ["REPLY", "REPLY"] })),
            call(json!({ "text": "REPLY" }))
        );
    }

    #[test]
    fn overlapping_windows_join_and_cuts_are_marked() {
        let hay = "aaa KEY bbb KEY ccc";
        let hits = [hit(4, 7, 0), hit(12, 15, 0)];
        assert_eq!(snippets(hay, &hits), ["aaa KEY bbb KEY ccc"]);
        let long = format!("{} KEY {}", "x ".repeat(60), "y ".repeat(60));
        let s = &snippets(&long, &[hit(121, 124, 0)])[0];
        assert!(
            s.starts_with('…') && s.ends_with('…') && s.contains("KEY"),
            "{s}"
        );
        assert!(!s.contains("  "));
    }

    #[test]
    fn snippets_show_each_term_before_repeating_one() {
        let gap = " x".repeat(100);
        let hay = format!("A{gap} A{gap} A{gap} B");
        let at = |k: usize| k * (gap.len() + 2);
        let hits = [
            hit(at(0), at(0) + 1, 0),
            hit(at(1), at(1) + 1, 0),
            hit(at(2), at(2) + 1, 0),
            hit(at(3), at(3) + 1, 1),
        ];
        let s = snippets(&hay, &hits);
        assert_eq!(s.len(), MAX_SNIPPETS);
        assert!(s[0].starts_with('A') && s[1].ends_with('B'), "{s:?}");
        // One term: plain document order.
        let only_a = snippets(&hay, &hits[..3]);
        assert!(
            only_a[0].starts_with('A') && only_a[1].starts_with('…'),
            "{only_a:?}"
        );
    }

    #[test]
    fn overlapping_needles_count_once() {
        let out = call(json!({ "text": "NO_KSH_ARRAYS", "limit": 100 }));
        let canonical = call(json!({ "text": "KSH_ARRAYS", "limit": 100 }));
        assert_eq!(out["matchesTotal"], canonical["matchesTotal"]);
        let hits = |v: &Value| -> Vec<u64> {
            v["matches"]
                .as_array()
                .unwrap()
                .iter()
                .map(|m| m["hits"].as_u64().unwrap())
                .collect()
        };
        assert_eq!(hits(&out), hits(&canonical));
    }
}
