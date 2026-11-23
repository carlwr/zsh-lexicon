//! CLI-facing category validation, `--help` placement, and the scoped
//! `docs` miss pointer (`otherCategories`).

mod common;

use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_zshref");

#[test]
fn invalid_category_is_bad_input() {
    let cases: &[&[&str]] = &[
        &["docs", "--key=AUTO_CD", "--category=not_a_category"],
        &["search", "--query=AUTO_CD", "--category=not_a_category"],
        &["list", "--category=not_a_category"],
        &["mentions", "--text=AUTO_CD", "--category=not_a_category"],
    ];

    for args in cases {
        let out = Command::new(BIN)
            .args(*args)
            .output()
            .expect("spawn zshref");
        assert_eq!(
            out.status.code(),
            Some(2),
            "expected bad-input exit for args {args:?}; stderr:\n{}",
            String::from_utf8_lossy(&out.stderr),
        );
        assert!(
            out.stdout.is_empty(),
            "bad category should not write stdout for args {args:?}; stdout:\n{}",
            String::from_utf8_lossy(&out.stdout),
        );
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            stderr.contains("invalid value") && stderr.contains("possible values"),
            "expected clap enum error for args {args:?}; stderr:\n{stderr}",
        );
    }
}

fn stdout(args: &[&str]) -> String {
    let out = Command::new(BIN)
        .args(args)
        .env("NO_COLOR", "1")
        .output()
        .unwrap_or_else(|e| panic!("spawn zshref {args:?}: {e}"));
    assert!(
        out.status.success(),
        "zshref {args:?} failed ({:?}); stderr:\n{}",
        out.status.code(),
        String::from_utf8_lossy(&out.stderr),
    );
    String::from_utf8(out.stdout).expect("stdout is utf-8")
}

#[test]
fn help_lists_categories_one_per_line_in_a_trailing_section() {
    // `--category` lives on the tool subcommands; root `--help` documents it
    // in `Options:` too (alongside `--pretty`). In every help that has it,
    // the option points at a trailing `Categories:` section listing every
    // value on a line of its own — kept out of `Options:` so the options
    // stay scannable, one item per line so nothing is cut mid-list.
    let mut expected = common::doc_categories().to_vec();
    expected.sort();
    let mut helps = vec![("root".to_owned(), stdout(&["--help"]))];
    for tool in &common::tool_set().tools {
        let name = tool.name.to_string();
        let help = stdout(&[&name, "--help"]);
        helps.push((name, help));
    }
    for (name, help) in helps {
        let (_, options) = help
            .split_once("\nOptions:\n")
            .unwrap_or_else(|| panic!("{name} --help has no Options section:\n{help}"));
        let (_, category) = options
            .split_once("--category <CATEGORY>\n")
            .unwrap_or_else(|| panic!("{name} --help Options must document --category:\n{help}"));
        // The option's block: the blank or 10-space-indented lines after it.
        let block: Vec<&str> = category
            .lines()
            .take_while(|l| l.is_empty() || l.starts_with("          "))
            .collect();
        assert!(
            block.iter().any(|l| l.contains("see Categories below")),
            "{name}: --category must point at the Categories section:\n{help}"
        );
        let (_, section) = help
            .rsplit_once("\nCategories:\n")
            .unwrap_or_else(|| panic!("{name} --help has no Categories section:\n{help}"));
        let mut listed: Vec<String> = section
            .lines()
            .map(|l| {
                assert!(l.starts_with("  "), "{name}: Categories line {l:?}");
                l.split_whitespace().next().unwrap_or_default().to_owned()
            })
            .collect();
        listed.sort();
        assert_eq!(listed, expected, "{name}: one line per category, each once");
    }
}

#[test]
fn root_position_category_forwards_to_subcommand() {
    // `zshref --category=C docs …` applies like `zshref docs … --category=C`
    // (mirrors root-position `--pretty`). `!` overlaps several categories, so
    // narrowing to `conditional_op` must yield exactly that one match.
    let out = stdout(&["--category=conditional_op", "docs", "--key=!"]);
    let v: serde_json::Value = serde_json::from_str(&out).expect("docs output is json");
    let matches = v["matches"].as_array().expect("matches array");
    assert_eq!(
        matches.len(),
        1,
        "root-position --category should narrow to one match:\n{out}"
    );
    assert_eq!(matches[0]["category"], "conditional_op");

    // Sub-position wins when both are given.
    let out = stdout(&[
        "--category=builtin",
        "docs",
        "--key=!",
        "--category=conditional_op",
    ]);
    let v: serde_json::Value = serde_json::from_str(&out).expect("docs output is json");
    assert_eq!(
        v["matches"][0]["category"], "conditional_op",
        "sub-position --category must override root-position:\n{out}"
    );
}

#[test]
fn scoped_docs_miss_conforms_with_other_categories() {
    // `run_json` validates against `outputSchema`; `history_expn` entries
    // carry `subKind`, `builtin` ones do not.
    let cases = [
        ("--key=:h", "--category=param_expn", "history_expn", "h"),
        ("--key=echo", "--category=option", "builtin", "echo"),
    ];
    for (key, cat, want_cat, want_id) in cases {
        let v = common::run_json(&["docs", key, cat]);
        let others = v["otherCategories"].as_array().expect("otherCategories");
        assert_eq!(others[0]["category"], want_cat, "{key} {cat}");
        assert_eq!(others[0]["id"], want_id, "{key} {cat}");
        assert!(others[0].get("mdBody").is_none(), "{key} {cat}");
    }
}

#[test]
fn root_position_category_is_bad_input_where_nothing_reads_it() {
    for sub in ["info", "schema", "batch"] {
        let out = Command::new(BIN)
            .args(["--category=option", sub])
            .output()
            .expect("spawn zshref");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(2), "{sub}; stderr:\n{stderr}");
        assert!(out.stdout.is_empty(), "{sub}");
        assert!(stderr.contains("'--category' does not apply"), "{stderr}");
    }
}
