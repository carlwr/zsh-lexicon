//! Tool prose: a `Prose` per tool and per field, plus the suite preamble.
//!
//! Every paragraph renders into both targets unless it says otherwise
//! (`only`); tool references are holes (`t.tool(…)`). Neither target is
//! primary — agents read `--help` too — so: name parameters (`category`),
//! never CLI flags (`--category`) or JSON syntax; keep the tone neutral.

use super::ToolName;
use super::mentions::MAX_SNIPPETS;
use super::text::{Body, Prose, Target, body};
use crate::lexicon::{CLASSIFY_ORDER, Index};
use indoc::{formatdoc, indoc};

/// The suite cheat-sheet: MCP `instructions` and the tail of `zshref
/// --help`. Kept short — terminal users scan, context windows are finite.
pub fn preamble(t: Target) -> Body {
    let [docs, search, list, mentions] = [
        ToolName::Docs,
        ToolName::Search,
        ToolName::List,
        ToolName::Mentions,
    ]
    .map(|s| t.tool(s));
    let w = [&docs, &search, &list, &mentions]
        .iter()
        .map(|s| s.len())
        .max()
        .unwrap_or(0);
    body![formatdoc! {"
        Tool → intent:
          {docs:<w$} → look up docs for a zsh key (raw token or canonical id)
          {search:<w$} → fuzzy-match on tokens/ids → returns ids
          {list:<w$} → enumerate records         → returns ids
          {mentions:<w$} → literal text in records   → returns ids + snippets

          (feed search/list/mentions `id` back to {docs} as `key`, with its `category`)
    "}]
}

/// MCP `title`: the display name clients show in place of `zsh_docs`.
pub fn title(name: ToolName) -> &'static str {
    match name {
        ToolName::Docs => "Look up zsh docs",
        ToolName::Search => "Search zsh reference",
        ToolName::List => "List zsh records",
        ToolName::Mentions => "Find zsh mentions",
    }
}

/// Closes every description on the JSON side; terminal help omits it
/// (README-like in a terminal).
const SAFETY: &str = "No shell execution, no environment access.";

const RESOLUTION: &str = indoc! {"
    Resolvers normalize input forms to canonical records (per-category, rule-based):

      INPUT:            RESOLVED:
                        category       id
      ----------        -------------  --------
      ALIASES           option         aliases
      NO_ALIASES        option         aliases  (input-negated)
      -J                option         autocd
      %number           job_spec       %number
      %1                job_spec       %number
      %2~               prompt_escape  %~
"};

/// One line per category in resolver order, labelled from `index.json`.
fn category_rows(index: &Index) -> String {
    let width = CLASSIFY_ORDER
        .iter()
        .map(|c| c.as_str().len())
        .max()
        .unwrap_or(0);
    let rows: Vec<String> = CLASSIFY_ORDER
        .iter()
        .map(|c| {
            let label = &index.category_descriptor(*c).label;
            format!("  {c:<width$}      {label}")
        })
        .collect();
    rows.join("\n")
}

/// The JSON side's valid-values table: the rows under a `value` header.
fn category_table(index: &Index) -> String {
    format!("  value\n  -----\n{}", category_rows(index))
}

/// Terminal `category` help points here: the trailing `Categories:` section
/// of root and tool-subcommand `--help`, one value per line.
pub fn categories_section(index: &Index) -> String {
    format!("Categories:\n{}", category_rows(index))
}

const SEE_CATEGORIES: &str = "Valid values: see Categories below.";

/// `docs` and `search` name the lexicon's zsh tag so agents know which zsh
/// the reference is; `list` does not repeat it (enumeration only).
pub fn docs(index: &Index) -> Prose {
    let tag = &index.zsh_upstream.tag;
    Prose::new("full docs for a zsh token or id you know", |t| {
        body![
            format!(
                "Render markdown for a zsh token or canonical id from the bundled static {tag} reference."
            ),
            "Omitting `category` can return multiple matches for overlapping syntax.",
            RESOLUTION,
            "Input `key` and the returned `id` may therefore differ; `id` fed back as `key`, with its `category`, returns exactly that record. `id` is shell-safe (printable ASCII, no whitespace).",
            indoc! {"
                Output object properties:
                  matches[]          matched records
                  matchesReturned    returned match count
                  matchesTotal       total match count
                  otherCategories[]  on a `category` miss: what `key` matches without `category` (no body)

                  Each matches[] element — always:
                    category           doc category
                    id                 canonical id
                    display            zsh-facing name
                    title              record heading (markdown; not repeated in mdBody)
                    mdBody             rendered markdown (empty for a record without prose)

                  — when applicable:
                    subKind            category facet (categories that have one)
                    feedback           lossy-resolution signal (`kind`, e.g. `input-negated`)
            "},
            "No matches is not an error: matches[] is empty, matchesTotal is 0.",
            t.only(Target::Json, SAFETY),
        ]
    })
}

pub fn search(index: &Index) -> Prose {
    let tag = &index.zsh_upstream.tag;
    Prose::new("fuzzy match on names only, not descriptions", |t| {
        body![
            format!(
                "Find candidate records in the bundled static {tag} reference by id/display heading."
            ),
            RESOLUTION,
            indoc! {"
                Ranking:
                  1. exact id/display
                  2. resolver match
                  3. prefix
                  4. fuzzy score
            "},
            indoc! {"
                Each matches[] element — always:
                  category           doc category
                  id                 canonical id
                  display            zsh-facing name
                  score              1 for exact/resolver/prefix; in (0,1) for fuzzy

                — when applicable:
                  subKind            category facet (categories that have one)
            "},
            format!(
                "No markdown body. Use {} for full docs.",
                t.tool(ToolName::Docs)
            ),
            format!(
                "To enumerate without a query, use {}.",
                t.tool(ToolName::List)
            ),
            t.only(Target::Json, SAFETY),
        ]
    })
}

pub fn list() -> Prose {
    Prose::new("enumerate names (ids only; no markdown)", |t| {
        body![
            "Return id/display records from the bundled static zsh reference.",
            format!(
                "Identifiers only. Use {} for rendered markdown.",
                t.tool(ToolName::Docs)
            ),
            indoc! {"
                Order:
                  category omitted: default category order
                  category set: that category's record order
            "},
            indoc! {"
                Each matches[] element — always:
                  category           doc category
                  id                 canonical id
                  display            zsh-facing name

                — when applicable:
                  subKind            category facet (categories that have one)
            "},
            t.only(Target::Json, SAFETY),
        ]
    })
}

/// Literal-text lookup across record names and bodies: where else a token
/// is documented. Kept narrow in tone — `docs` stays the entry point.
pub fn mentions(index: &Index) -> Prose {
    let tag = &index.zsh_upstream.tag;
    Prose::new("find docs containing exact text (case-sensitive)", |t| {
        body![
            format!(
                "Find records in the bundled static {tag} reference whose name or rendered markdown contains every `text`: where else a token is documented, beyond its own record."
            ),
            format!(
                "For what a token is, use {}; {} finds where else it matters.",
                t.tool(ToolName::Docs),
                t.tool(ToolName::Mentions)
            ),
            "Matched literally against markdown: a description or phrase rarely matches, and markup between words breaks phrases. Prefer short tokens.",
            indoc! {"
                Ranking:
                  1. name match
                  2. most hits
                  3. lexicon order
            "},
            formatdoc! {"
                Output object properties:
                  matches[]          matched records
                  matchesReturned    returned match count
                  matchesTotal       total match count
                  alsoSearched[]     canonical option names also searched (when applicable)

                  Each matches[] element — always:
                    category           doc category
                    id                 canonical id
                    display            zsh-facing name
                    hits               occurrences of any `text` in this record
                    snippets[]         markdown excerpts around the hits (up to {MAX_SNIPPETS})

                  — when applicable:
                    subKind            category facet (categories that have one)
            "},
            format!(
                "No full body. Use {} for full docs.",
                t.tool(ToolName::Docs)
            ),
            t.only(Target::Json, SAFETY),
        ]
    })
}

pub fn key() -> Prose {
    Prose::new("zsh token or canonical id (required)", |t| {
        body![
            "zsh token or canonical id (lookup key)",
            format!(
                "Accepts: raw zsh tokens (`AUTO_CD`, `[[`, `%1`, `<<<`, `> word`) and canonical ids, with their `category`, from prior {} / {} (`autocd`).",
                t.tool(ToolName::Search),
                t.tool(ToolName::List)
            ),
        ]
    })
}

pub fn query() -> Prose {
    Prose::new("fuzzy-search string (required)", |t| {
        body![
            "search string matched against ids and display headings",
            format!(
                "Empty or whitespace returns no matches; use {} to enumerate.",
                t.tool(ToolName::List)
            ),
        ]
    })
}

pub fn text() -> Prose {
    Prose::new("exact text to find, one or more (required)", |t| {
        body![
            "exact text to find in record names and bodies",
            "Exact, case-sensitive substring; no regex, no fuzzy. Short literal text — a name or code fragment, not a description: `KSH_ARRAYS`, `$match`, `zle -N`, `(#b)`.",
            t.only(
                Target::Terminal,
                "Repeatable: a record must contain every given value."
            ),
            t.only(
                Target::Json,
                "A string, or an array of strings: a record must contain every one."
            ),
            "A value that is another spelling of a shell option name (`ksharrays`, `NO_KSH_ARRAYS`) also matches the canonical name (`KSH_ARRAYS`); `alsoSearched` then lists it.",
            "An empty or whitespace value returns no matches.",
        ]
    })
}

/// `docs` walks the resolver order the table is rendered in, one match per
/// category at most — the only tool whose help may claim that order.
pub fn docs_category(index: &Index) -> Prose {
    Prose::new("restrict to one category", |t| {
        body![
            "restrict to one doc category",
            "With a category set, at most one match is returned.",
            "On a miss, `otherCategories` lists what `key` finds without `category` (no body).",
            "If omitted, all categories are tried in the order given below, yielding at most one match per category.",
            t.only(Target::Terminal, SEE_CATEGORIES),
            t.only(Target::Json, "Valid values:"),
            t.only(Target::Json, category_table(index)),
        ]
    })
}

/// For `search` and `list`, and as their common denominator the CLI's root
/// `--category`: no order claim — `search` ranks by relevance, `list`
/// enumerates in lexicon order.
pub fn filter_category(index: &Index) -> Prose {
    Prose::new("restrict to one category", |t| {
        body![
            "restrict to one doc category",
            "If omitted, all categories are included.",
            t.only(Target::Terminal, SEE_CATEGORIES),
            t.only(Target::Json, "Valid values:"),
            t.only(Target::Json, category_table(index)),
        ]
    })
}

pub fn limit(default: u32) -> Prose {
    Prose::new(
        format!("max. matches to return (default: {default})"),
        |_| {
            body![
                "limit the number of matches to return",
                "Use 0 for the total count only (no matches).",
                format!("Default: {default}"),
            ]
        },
    )
}
