//! Review wave-3c B4: a case's input is decoded in full before the command runs, so a malformed
//! value fails even where the command never reads it (an environment variable it does not ask
//! for, a second sample on a path that never waits). Each probe goes through the real `check`
//! entry and must fail naming its field's path.

use std::panic::{AssertUnwindSafe, catch_unwind};

use squeal_json::{Object, Value};

use super::golden;
use crate::ps_model::mutate::{message, set};
use crate::ps_model::read::{self, field};

/// `line` with `input.<outer>.<key>` set to `value`.
fn with(line: &Value, outer: &str, key: &str, value: Value) -> Value {
    set(line, &["input", outer, key], Some(&value))
}

fn parsed(json: &str) -> Value {
    squeal_json::parse(json).unwrap()
}

#[test]
fn malformed_values_the_command_never_reads_fail_with_their_path() {
    let lines = golden();
    let case = lines
        .iter()
        .find(|l| read::text(field(l, "name", "line"), "line.name") == "unknown-option")
        .expect("the unknown-option case");
    assert_eq!(crate::check(case), None, "the case itself passes");
    let mut probes: Vec<(Value, &str)> = ["null", "true", "42", "[]", "{}"]
        .into_iter()
        .map(|v| (with(case, "env", "HOME", parsed(v)), "input.env.HOME"))
        .collect();
    probes.push((
        with(case, "second", "tree", parsed("[true]")),
        "input.second.tree[0]",
    ));
    let mut stores = Object::new();
    stores.insert("x", parsed("[true]"));
    let stores = Value::Object(stores);
    probes.push((
        with(case, "second", "stores", stores),
        "input.second.stores.x[0]",
    ));
    // The rest of the second sample, each field of an entry and of a store row.
    for (key, json, path) in [
        (
            "tree",
            r#"[{"path":"a","type":"sock"}]"#,
            "input.second.tree[0].type",
        ),
        ("tree", r#"[{"type":"dir"}]"#, "input.second.tree[0].path"),
        (
            "tree",
            r#"[{"path":"a","type":"file"}]"#,
            "input.second.tree[0]",
        ),
        (
            "tree",
            r#"[{"path":"a","type":"file","hex":"zz"}]"#,
            "input.second.tree[0].hex",
        ),
        (
            "tree",
            r#"[{"path":"a","type":"dir","mode":"7"}]"#,
            "input.second.tree[0].mode",
        ),
        (
            "tree",
            r#"[{"path":"a","type":"dir","size":1}]"#,
            "input.second.tree[0].size",
        ),
        ("removed", "[true]", "input.second.removed[0]"),
        ("mtimes", r#"{"a":"1"}"#, "input.second.mtimes.a"),
        (
            "stores",
            r#"{"x":[{"row":{}}]}"#,
            "input.second.stores.x[0].table",
        ),
        (
            "stores",
            r#"{"x":[{"table":"t","row":{"c":true}}]}"#,
            "input.second.stores.x[0].row.c",
        ),
    ] {
        probes.push((with(case, "second", key, parsed(json)), path));
    }
    let quiet = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let outcomes: Vec<String> = probes
        .iter()
        .filter_map(|(line, path)| {
            let message = match catch_unwind(AssertUnwindSafe(|| crate::check(line))) {
                Ok(difference) => return Some(format!("{path}: accepted ({difference:?})")),
                Err(payload) => message(&*payload),
            };
            (!message.starts_with(&format!("{path}:")))
                .then(|| format!("{path}: failed without its path: {message}"))
        })
        .collect();
    std::panic::set_hook(quiet);
    assert!(outcomes.is_empty(), "{}", outcomes.join("\n"));
}
