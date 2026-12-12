//! What the golden replays share: reading a `.jsonl` contract, reviving the generator's numbers,
//! and the mutation checks that a malformed line fails with its path instead of replaying as the
//! original.

use squeal_json::{Object, Value};

/// The cases of the contract `name` at `path`, after its header.
pub fn golden(path: &str, name: &str) -> Vec<Value> {
    let golden = std::fs::read_to_string(path).expect("the golden file");
    let mut lines = golden.lines().map(|l| squeal_json::parse(l).unwrap());
    let header = lines.next().expect("a header");
    assert_eq!(header["contract"].as_str(), Some(name));
    lines.collect()
}

/// `kind` and `name` of a line, to label its failure.
pub fn label(line: &Value) -> String {
    format!("{} {}", line["kind"], line["name"])
}

/// The case named `name` of `kind` among `cases`.
pub fn line_named(cases: &[Value], kind: &str, name: &str) -> Value {
    cases
        .iter()
        .find(|l| l["kind"].as_str() == Some(kind) && l["name"].as_str() == Some(name))
        .cloned()
        .unwrap_or_else(|| panic!("no {kind} case {name:?}"))
}

/// Every case through `check`: none may differ or panic.
pub fn replays_all(
    cases: &[Value],
    at_least: usize,
    check: impl Fn(&Value) -> Result<(), String> + std::panic::RefUnwindSafe,
) {
    let mut failures = Vec::new();
    for (at, line) in cases.iter().enumerate() {
        let why = match std::panic::catch_unwind(|| check(line)) {
            Ok(Ok(())) => continue,
            Ok(Err(why)) => why,
            Err(_) => "panicked".to_owned(),
        };
        failures.push(format!("line {} {}: {why}", at + 2, label(line)));
    }
    assert!(cases.len() >= at_least, "only {} cases", cases.len());
    assert!(
        failures.is_empty(),
        "{} of {} cases differ:\n{}",
        failures.len(),
        cases.len(),
        failures.join("\n")
    );
}

/// The generator's `{"$num": "NaN"}` back to the double JSON has no form for.
pub fn revive(value: Value) -> Value {
    match value {
        Value::Object(o) => {
            if o.len() == 1
                && let Some(Value::String(n)) = o.get("$num")
            {
                return Value::Real(match n.as_str() {
                    Some("NaN") => f64::NAN,
                    Some("Infinity") => f64::INFINITY,
                    Some("-Infinity") => f64::NEG_INFINITY,
                    Some("-0") => -0.0,
                    other => panic!("unknown $num {other:?}"),
                });
            }
            let mut out = Object::new();
            for (k, v) in o.iter() {
                out.insert(k.clone(), revive(v.clone()));
            }
            Value::Object(out)
        }
        Value::Array(items) => Value::Array(items.into_iter().map(revive).collect()),
        other => other,
    }
}

pub fn parse(json: &str) -> Value {
    squeal_json::parse(json).unwrap()
}

/// Values of every JSON type but an object's, and `{}` where an object is expected is fine.
pub const NOT_OBJECTS: [&str; 5] = ["true", "42", "[]", "null", "\"x\""];

/// `line` with `key` of the object at `path` set to `to`, or removed for `None`.
pub fn mutated(line: &Value, path: &[&str], key: &str, to: Option<Value>) -> Value {
    let Value::Object(o) = line else {
        panic!("not an object on the way to {key}")
    };
    let mut out = Object::new();
    for (k, v) in o.iter() {
        match path.split_first() {
            Some((first, rest)) if *k == *first => {
                out.insert(k.clone(), mutated(v, rest, key, to.clone()))
            }
            None if *k == key => {}
            _ => out.insert(k.clone(), v.clone()),
        }
    }
    if let (None, Some(to)) = (path.first(), to) {
        out.insert(key, to);
    }
    Value::Object(out)
}

/// `line` passes `check`; each mutant fails it with a message that starts with its path.
pub fn each_fails(
    check: impl Fn(&Value) -> Result<(), String>,
    line: &Value,
    mutants: &[(Value, &str)],
) {
    assert_eq!(check(line), Ok(()), "the original line");
    for (mutant, path) in mutants {
        let why = check(mutant).expect_err(&squeal_json::to_string(mutant));
        assert!(
            why.starts_with(path),
            "{}: {why} does not name {path}",
            squeal_json::to_string(mutant)
        );
    }
}
