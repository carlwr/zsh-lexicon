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
    // The command as typed, strays moved into the field.
    let cases: &[(&[&str], &str)] = &[
        (&["docs", "typeset"], "zshref docs --key 'typeset'"),
        (&["search", "echo"], "zshref search --query 'echo'"),
        (
            &["mentions", "KSH_ARRAYS"],
            "zshref mentions --text 'KSH_ARRAYS'",
        ),
        (
            &["--pretty", "docs", "[["],
            "zshref --pretty docs --key '[['",
        ),
        (
            &["docs", "--category", "option", "typeset"],
            "zshref docs --category option --key 'typeset'",
        ),
        (&["docs", "docs"], "zshref docs --key 'docs'"),
        // a stray equal to an earlier option's value
        (
            &["mentions", "--text", "foo", "--pretty", "foo"],
            "zshref mentions --text foo --pretty --text 'foo'",
        ),
        (
            &["docs", "--category", "option", "--pretty", "option"],
            "zshref docs --category option --pretty --key 'option'",
        ),
        // where the field repeats, alongside a value given
        (
            &["mentions", "--text", "a", "b"],
            "zshref mentions --text a --text 'b'",
        ),
        // one option letter, as zsh writes it; `--` does not help
        (&["docs", "-J"], "zshref docs --key '-J'"),
        (&["docs", "--", "-J"], "zshref docs --key '-J'"),
        (&["docs", "-z"], "zshref docs --key '-z'"),
    ];
    for (args, want) in cases {
        assert_eq!(
            hints(args),
            [format!("pass it as an option: {want}")],
            "{args:?}"
        );
    }
    // several, one option each where the field repeats
    assert_eq!(
        hints(&["mentions", "foo", "bar"]),
        ["pass them as options: zshref mentions --text 'foo' --text 'bar'"]
    );
}

#[test]
fn no_positional_hint_when_it_would_mislead() {
    // the field already set; no required field; a mistyped option; a value
    // needing more than `'…'`; another error left after the move; several
    // values for a field that takes one
    for args in [
        &["docs", "--key=x", "extra"][..],
        &["docs", "--key", "x", "extra"],
        &["list", "foo"],
        &["docs", "--bogus"],
        &["docs", "it's"],
        &["docs", "typeset", "--bogus"],
        &["docs", "typeset", "-p"],
        &["docs", "-k", "typeset"],
        &["search", "foo", "bar"],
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
