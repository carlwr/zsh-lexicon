//! `zshref mentions` end to end: responses conform to the `outputSchema`
//! (via `run_json`) across widened, unwidened, repeated-`--text`,
//! snippet-heavy and filtered queries; `alsoSearched` appears exactly when
//! widening happened; repeated `--text` is order-independent AND.

mod common;

use common::run_json;
use serde_json::{Value, json};

#[test]
fn responses_conform_and_echo_widening() {
    let cases: &[(&[&str], Value)] = &[
        (
            &["mentions", "--text=ksharrays", "--limit=100"],
            json!(["KSH_ARRAYS"]),
        ),
        (&["mentions", "--text=NO_KSH_ARRAYS"], json!(["KSH_ARRAYS"])),
        (
            &["mentions", "--text=ksharrays", "--text=extendedglob"],
            json!(["KSH_ARRAYS", "EXTENDED_GLOB"]),
        ),
        (
            &["mentions", "--text=ksharrays", "--text=$match"],
            json!(["KSH_ARRAYS"]),
        ),
        (&["mentions", "--text=KSH_ARRAYS"], Value::Null),
        (&["mentions", "--text=REPLY", "--limit=100"], Value::Null),
        (&["mentions", "--text=$", "--limit=100"], Value::Null),
        (
            &["mentions", "--text", "-N", "--category=builtin"],
            Value::Null,
        ),
        (
            &["mentions", "--text=zle -N", "--text", "WIDGET"],
            Value::Null,
        ),
        (&["mentions", "--text=zle", "--limit=0"], Value::Null),
        (&["mentions", "--text= "], Value::Null),
        (&["mentions", "--text=REPLY", "--text="], Value::Null),
    ];
    for (args, also) in cases {
        let v = run_json(args);
        assert_eq!(
            v.get("alsoSearched").cloned().unwrap_or(Value::Null),
            *also,
            "{args:?}"
        );
    }
}

#[test]
fn repeated_text_is_order_independent() {
    let pairs = [("REPLY", "read"), ("zle -N", "WIDGET"), ("$", "KSH_ARRAYS")];
    for (a, b) in pairs {
        let fwd = run_json(&["mentions", &format!("--text={a}"), &format!("--text={b}")]);
        let rev = run_json(&["mentions", &format!("--text={b}"), &format!("--text={a}")]);
        assert_eq!(fwd, rev, "{a} / {b}");
        assert!(fwd["matchesTotal"].as_u64().unwrap() > 0, "{a} / {b}");
    }
}
