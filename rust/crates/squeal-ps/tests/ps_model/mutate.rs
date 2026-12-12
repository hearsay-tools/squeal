//! Malformed and missing input for the golden's replay (review wave-3b B1): each field of a
//! real case is removed (when the contract requires it) or given each JSON type the contract
//! does not allow, and the replay must fail naming that field's path.

use std::panic::{AssertUnwindSafe, catch_unwind};

use squeal_json::{Object, Value};

/// A JSON type.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum T {
    Null,
    Bool,
    Num,
    Text,
    List,
    Obj,
}

const ALL: [T; 6] = [T::Null, T::Bool, T::Num, T::Text, T::List, T::Obj];

fn sample(t: T) -> Value {
    match t {
        T::Null => Value::Null,
        T::Bool => Value::Bool(true),
        T::Num => Value::Int(42),
        T::Text => Value::from("x"),
        T::List => Value::Array(Vec::new()),
        T::Obj => Value::Object(Object::new()),
    }
}

/// A field of a case's line: its path, the types the contract allows (none: one exact value),
/// and whether it must be present.
pub struct Field {
    pub path: &'static [&'static str],
    pub allowed: &'static [T],
    pub required: bool,
}

/// `value` with the field at `path` replaced (`Some`) or removed (`None`).
pub fn set(value: &Value, path: &[&str], to: Option<&Value>) -> Value {
    let Value::Object(object) = value else {
        // A parent of another type stays: the mutation of its child is then its own type's.
        return value.clone();
    };
    let (key, rest) = path.split_first().expect("a path");
    let mut out = Object::new();
    let mut seen = false;
    for (k, v) in object.iter() {
        if k.as_str() == Some(*key) {
            seen = true;
            if rest.is_empty() {
                if let Some(to) = to {
                    out.insert(k.clone(), to.clone());
                }
            } else {
                out.insert(k.clone(), set(v, rest, to));
            }
        } else {
            out.insert(k.clone(), v.clone());
        }
    }
    if !seen
        && rest.is_empty()
        && let Some(to) = to
    {
        out.insert(*key, to.clone());
    }
    Value::Object(out)
}

pub fn message(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| payload.downcast_ref::<&str>().map(|s| (*s).to_owned()))
        .unwrap_or_default()
}

/// Every mutation of `fields` on `line` that `run` does not reject with a failure naming the
/// field's path.
pub fn accepted(line: &Value, fields: &[Field], run: &dyn Fn(&Value) -> Value) -> Vec<String> {
    let mut accepted = Vec::new();
    for f in fields {
        let path = f.path.join(".");
        let mut mutations: Vec<(String, Option<Value>)> = ALL
            .iter()
            .filter(|t| !f.allowed.contains(t))
            .map(|t| (format!("{t:?}"), Some(sample(*t))))
            .collect();
        if f.required {
            mutations.push(("missing".to_owned(), None));
        }
        for (what, to) in mutations {
            let mutated = set(line, f.path, to.as_ref());
            match catch_unwind(AssertUnwindSafe(|| run(&mutated))) {
                Ok(_) => accepted.push(format!("{path} {what}: accepted")),
                Err(payload) => {
                    let said = message(payload.as_ref());
                    if !said.contains(&path) {
                        accepted.push(format!("{path} {what}: failed without its path: {said}"));
                    }
                }
            }
        }
    }
    accepted
}
