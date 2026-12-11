//! The `requires` and `remote` leaves (`src/core/daemon/policy-remote.ts`, spec 021 D9, D19,
//! 026 D8.5, D13).

use squeal_json::{JsString, Object, Value};

use crate::glob::compiles;
use crate::merge::Verdict;
use crate::path::inside_tree;
use crate::text::{has_control, is_space, js, quote, record, stringify, strings, units};

/// `commandName(entry)`: a name `PATH` finds: no directory, no leading `-`, no space or control.
pub(crate) fn command_name(entry: &JsString) -> bool {
    let units = units(entry);
    let bad = |u: u16| is_space(u) || u == b'/' as u16 || u == b'\\' as u16;
    match units.split_first() {
        None => false,
        Some((&first, rest)) => {
            first != b'-' as u16
                && !bad(first)
                && !rest.iter().any(|&u| bad(u))
                && !has_control(entry)
        }
    }
}

/// `kept(key, bad)`: a list of strings, each kept or named with its index.
fn kept(value: &Value, key: &str, bad: fn(&JsString) -> Option<JsString>) -> Verdict {
    let Some(entries) = strings(value) else {
        return Verdict::Expected("an array of strings".to_owned());
    };
    let (mut good, mut problems) = (Vec::new(), Vec::new());
    for (index, entry) in entries.into_iter().enumerate() {
        match bad(entry) {
            None => good.push(Value::String(entry.clone())),
            Some(why) => problems.push(js!(
                "\"",
                key,
                "[",
                index.to_string(),
                "]\" ",
                why,
                "; it is left out"
            )),
        }
    }
    Verdict::Kept(Value::Array(good), problems)
}

fn name_problem(entry: &JsString) -> Option<JsString> {
    (!command_name(entry))
        .then(|| js!("must be a command name such as \"git\", got ", quote(entry)))
}

fn glob_problem(glob: &JsString) -> Option<JsString> {
    compiles([glob])
}

/// D13.2: why `entry` of a glob's list cannot be used.
fn need_problem(entry: &Value) -> Option<JsString> {
    if let Some(name) = entry.as_js_str() {
        return name_problem(name);
    }
    let expected = || {
        Some(js!(
            "must be a command name or { \"command\": \"<name>\", \"version\": \"<argument>\" }, got ",
            stringify(entry)
        ))
    };
    let Some(need) = entry.as_object() else {
        return expected();
    };
    if need
        .iter()
        .any(|(key, _)| !(*key == "command" || *key == "version"))
    {
        return expected();
    }
    if !need
        .get("command")
        .and_then(Value::as_js_str)
        .is_some_and(command_name)
    {
        return expected();
    }
    let argument = need
        .get("version")
        .and_then(Value::as_js_str)
        .is_some_and(|v| !v.is_empty() && !has_control(v));
    if need.get("version").is_none() || argument {
        None
    } else {
        expected()
    }
}

/// `requires.commands`: names (D19.1), or test-file globs to lists of needs (026 D13.2).
pub(crate) fn commands(value: &Value) -> Verdict {
    if value.as_array().is_some() {
        return kept(value, "requires.commands", name_problem);
    }
    let Some(map) = record(Some(value)) else {
        return Verdict::Expected(
            "an array of command names, or an object of test-file globs to lists of them"
                .to_owned(),
        );
    };
    let (mut good, mut problems) = (Object::new(), Vec::new());
    for (glob, entries) in map.iter() {
        let at = js!("\"requires.commands.", glob, "\"");
        let bad = if *glob == "*" {
            None
        } else {
            glob_problem(glob)
        };
        if let Some(bad) = bad {
            problems.push(js!(at, " ", bad, "; it is left out"));
        } else if let Some(entries) = entries.as_array() {
            let mut list = Vec::new();
            for (index, entry) in entries.iter().enumerate() {
                match need_problem(entry) {
                    None => list.push(entry.clone()),
                    Some(why) => problems.push(js!(
                        "\"requires.commands.",
                        glob,
                        "[",
                        index.to_string(),
                        "]\" ",
                        why,
                        "; it is left out"
                    )),
                }
            }
            assign(&mut good, glob, Value::Array(list));
        } else {
            problems.push(js!(
                at,
                " must be an array of commands, got ",
                stringify(entries),
                "; it is left out"
            ));
        }
    }
    Verdict::Kept(Value::Object(good), problems)
}

/// `object[key] = value` on a plain object, `value` an object: `__proto__` sets the prototype
/// in place of a property, so the key is not the object's own.
pub(crate) fn assign(object: &mut Object, key: &JsString, value: Value) {
    if *key != "__proto__" {
        object.insert(key, value);
    }
}

pub(crate) fn needs_repository(value: &Value) -> Verdict {
    kept(value, "remote.needsRepository", glob_problem)
}

pub(crate) fn always_local(value: &Value) -> Verdict {
    kept(value, "remote.alwaysLocal", glob_problem)
}

pub(crate) fn ignored_inputs(value: &Value) -> Verdict {
    if value == &"here" || value == &"refuse" {
        Verdict::Fits
    } else {
        Verdict::Expected("one of \"here\", \"refuse\"".to_owned())
    }
}

pub(crate) fn setup(value: &Value) -> Verdict {
    if value.is_null() || value.as_js_str().is_some_and(inside_tree) {
        Verdict::Fits
    } else {
        Verdict::Expected(
            "null or a repository-relative path to a script, such as \".squeal/remote-setup.sh\""
                .to_owned(),
        )
    }
}
