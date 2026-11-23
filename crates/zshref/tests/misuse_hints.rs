//! CLI misuse hints: bad input naming a likely intent gets `hint:` lines on
//! stderr after clap's error, exit 2 and empty stdout.

use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_zshref");

fn stderr_of_bad_input(args: &[&str]) -> String {
    let out = Command::new(BIN)
        .args(args)
        .env("NO_COLOR", "1")
        .output()
        .expect("spawn zshref");
    assert_eq!(out.status.code(), Some(2), "{args:?}");
    assert!(out.stdout.is_empty(), "{args:?}");
    String::from_utf8(out.stderr).expect("stderr is utf-8")
}

fn hints(args: &[&str]) -> Vec<String> {
    stderr_of_bad_input(args)
        .lines()
        .filter_map(|l| l.strip_prefix("hint: ").map(str::to_owned))
        .collect()
}

#[test]
fn a_positional_value_is_pointed_at_the_required_field() {
    let cases: &[(&[&str], &str)] = &[
        (&["docs", "typeset"], "zshref docs --key 'typeset'"),
        (&["search", "echo"], "zshref search --query 'echo'"),
        (
            &["mentions", "KSH_ARRAYS"],
            "zshref mentions --text 'KSH_ARRAYS'",
        ),
        (&["--pretty", "docs", "[["], "zshref docs --key '[['"),
    ];
    for (args, want) in cases {
        let got = hints(args);
        assert!(
            got.len() == 1 && got[0].ends_with(want),
            "{args:?}: {got:?}"
        );
    }
}

#[test]
fn no_positional_hint_when_it_would_mislead() {
    // the field is set; no required field; a flag; a value needing quoting
    for args in [
        &["docs", "--key=x", "extra"][..],
        &["docs", "--key", "x", "extra"],
        &["list", "foo"],
        &["docs", "-z"],
        &["docs", "it's"],
    ] {
        assert_eq!(hints(args), Vec::<String>::new(), "{args:?}");
    }
}

#[test]
fn an_unknown_subcommand_points_at_docs_and_search() {
    let got = hints(&["typeset"]);
    assert!(
        got.iter().any(|h| h.contains("zshref docs --key")),
        "{got:?}"
    );
    assert!(
        got.iter().any(|h| h.contains("zshref search --query")),
        "{got:?}"
    );
}
