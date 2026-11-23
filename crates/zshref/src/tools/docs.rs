//! `zsh_docs` — zsh key → per-category resolved matches.
//!
//! Without `category`, the resolver walk answers: one match per admitting
//! category, in its order. With `category`, a miss the walk answers lists
//! the walk's hits in `otherCategories` — entries, not matches: no body, no
//! feedback; the key scoped to an entry's category returns both. A match
//! forwards the per-category resolver's feedback (e.g. `NO_`-stripping →
//! `input-negated`).

use crate::lexicon::{DocCategory, Lexicon};
use crate::resolver::{ResolvedHit, ResolverFeedback, resolve_all, resolve_in};
use crate::tools::envelope::{Entry, Envelope};
use crate::tools::schema::{MatchShape, Shape, match_items, non_null, output_schema};
use crate::tools::{Field, Tool, ToolName, prose};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub fn tool(lexicon: &Lexicon) -> Tool {
    let mut output = output_schema(
        &MatchShape {
            title: true,
            md_body: true,
            feedback: true,
            ..MatchShape::default()
        },
        lexicon,
    );
    // The one envelope key beyond the shared three, present only on a
    // scoped miss the walk answers.
    output["properties"]["otherCategories"] = json!({
        "type": "array",
        "minItems": 1,
        "items": match_items(&MatchShape::default(), lexicon),
    });
    Tool::new(
        ToolName::Docs,
        prose::docs(lexicon.index),
        vec![
            Field::required("key", prose::key(), Shape::Text),
            Field::optional(
                "category",
                prose::docs_category(lexicon.index),
                Shape::Category,
            ),
        ],
        output,
        run,
    )
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    key: String,
    #[serde(default, deserialize_with = "non_null")]
    category: Option<DocCategory>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Match<'lex> {
    category: DocCategory,
    id: &'lex str,
    display: &'lex str,
    title: &'lex str,
    md_body: &'lex str,
    #[serde(skip_serializing_if = "Option::is_none")]
    sub_kind: Option<&'lex str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    feedback: Option<ResolverFeedback>,
}

impl<'lex> From<ResolvedHit<'lex>> for Match<'lex> {
    fn from(h: ResolvedHit<'lex>) -> Self {
        Self {
            category: h.category,
            id: h.id,
            display: h.display,
            title: h.rec.title(),
            md_body: h.rec.md_body(),
            sub_kind: h.rec.sub_kind(),
            feedback: h.feedback,
        }
    }
}

fn run(input: Input, lexicon: &Lexicon) -> Result<Value> {
    let key = input.key.as_str();
    if key.trim().is_empty() {
        return Envelope::new(Vec::<Match>::new(), 0).to_value();
    }
    let (hits, others) = match input.category {
        None => (resolve_all(lexicon, key), Vec::new()),
        Some(cat) => match resolve_in(lexicon, cat, key) {
            Some(h) => (vec![h], Vec::new()),
            // `cat` missed, so the walk holds other categories only.
            None => (Vec::new(), resolve_all(lexicon, key)),
        },
    };
    let matches: Vec<Match> = hits.into_iter().map(Match::from).collect();
    let n = matches.len();
    let mut out = Envelope::new(matches, n).to_value()?;
    if !others.is_empty() {
        let entries: Vec<Entry> = others
            .iter()
            .map(|h| Entry::of(h.category, h.rec))
            .collect();
        out["otherCategories"] = json!(entries);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexicon::load_lexicon;
    use serde_json::json;

    #[test]
    fn walk_skips_bare_history_modifiers_but_scoping_finds_them() {
        let lexicon = load_lexicon().expect("load_lexicon");
        let docs = tool(&lexicon);
        let categories = |input: Value| -> Vec<Value> {
            let out = docs.call(&input, &lexicon).expect("docs");
            let matches = out["matches"].as_array().expect("matches");
            matches.iter().map(|m| m["category"].clone()).collect()
        };
        assert!(!categories(json!({"key": "h"})).contains(&json!("history_expn")));
        assert_eq!(
            categories(json!({"key": "h", "category": "history_expn"})),
            [json!("history_expn")]
        );
        assert_eq!(categories(json!({"key": ":h"})), [json!("history_expn")]);
    }

    #[test]
    fn scoped_miss_points_to_the_walk() {
        let lexicon = load_lexicon().expect("load_lexicon");
        let docs = tool(&lexicon);
        let others = |key: &str, cat: Option<&str>| -> Value {
            let input = match cat {
                Some(c) => json!({"key": key, "category": c}),
                None => json!({"key": key}),
            };
            let out = docs.call(&input, &lexicon).expect("docs");
            let Some(list) = out.get("otherCategories") else {
                return Value::Null;
            };
            assert_eq!(out["matchesTotal"], 0, "{key}");
            list.as_array()
                .expect("array")
                .iter()
                .map(|e| json!([e["category"], e["id"]]))
                .collect()
        };
        let cases = [
            (":h", Some("param_expn"), json!([["history_expn", "h"]])),
            ("echo", Some("option"), json!([["builtin", "echo"]])),
            (
                "for",
                Some("builtin"),
                json!([["complex_command", "for"], ["reserved_word", "for"]]),
            ),
            ("echo", Some("builtin"), Value::Null),
            ("echo", None, Value::Null),
            ("h", Some("option"), Value::Null),
            (" ", Some("option"), Value::Null),
        ];
        for (key, cat, want) in cases {
            assert_eq!(others(key, cat), want, "{key} / {cat:?}");
        }
    }
}
