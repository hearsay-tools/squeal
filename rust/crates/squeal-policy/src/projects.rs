//! The project lists of `nodeTest`, `pytest` and `jest` (`projectEntries` and the fields of
//! `policy-node-test.ts`, `policy-pytest.ts`, `policy-jest.ts`): a bad entry is one problem and
//! that project is skipped; the others are kept with their defaults.

use squeal_json::{JsString, Object, Value};

use crate::glob::compiles;
use crate::merge::Verdict;
use crate::path::{basename, extname, forward_slashes, inside_root, join};
use crate::text::{finite, is, js, positive_integer, quote, record, show, string, strings, units};

/// A key's check: `Fits`, `Expected` or `Problem` (never `Kept`); `None` is a missing key.
type Field = fn(Option<&Value>) -> Verdict;

/// A check across an entry's keys once each is valid: the key at fault and why.
type Check = fn(&Object) -> Option<(&'static str, JsString)>;

struct Kind {
    fields: &'static [(&'static str, Field)],
    required: &'static [&'static str],
    /// Keys that default to `[]`, then keys that default to `{}`.
    lists: &'static [&'static str],
    maps: &'static [&'static str],
    check: Option<Check>,
}

static NODE_TEST: Kind = Kind {
    fields: &[
        ("name", non_empty_string),
        ("cwd", inside_root_field),
        ("node", non_empty_string),
        ("argv", string_list),
        ("env", variables),
        ("include", globs),
        ("exclude", globs),
        ("slow", boolean),
        ("prepare", prepare),
        ("container", non_empty_string),
    ],
    required: &["name", "include"],
    lists: &["argv"],
    maps: &["env"],
    check: None,
};

static PYTEST: Kind = Kind {
    fields: &[
        ("name", non_empty_string),
        ("cwd", inside_root_field),
        ("python", non_empty_string),
        ("args", string_list),
        ("env", variables),
        ("include", globs),
        ("exclude", globs),
        ("slow", boolean),
        ("batchSize", positive),
        ("slots", slots),
        ("container", non_empty_string),
    ],
    required: &["name", "include"],
    lists: &["args"],
    maps: &["env"],
    check: Some(python_inside_root),
};

static JEST: Kind = Kind {
    fields: &[
        ("name", non_empty_string),
        ("config", config_path),
        ("project", non_empty_string),
        ("cwd", inside_root_field),
        ("include", globs),
        ("exclude", globs),
        ("args", string_list),
        ("env", variables),
        ("slow", boolean),
        ("batchSize", positive),
        ("warmMemoryLimitMb", positive),
        ("container", non_empty_string),
    ],
    required: &["name", "config"],
    lists: &["include", "exclude", "args"],
    maps: &["env"],
    check: Some(config_file),
};

pub(crate) fn node_test(value: &Value) -> Verdict {
    entries(value, "nodeTest", &NODE_TEST)
}

pub(crate) fn pytest(value: &Value) -> Verdict {
    entries(value, "pytest", &PYTEST)
}

pub(crate) fn jest(value: &Value) -> Verdict {
    entries(value, "jest", &JEST)
}

/// `projectEntries`: each entry checked, the valid ones kept with their defaults.
fn entries(value: &Value, path: &str, kind: &Kind) -> Verdict {
    let Some(list) = value.as_array() else {
        return Verdict::Expected("an array of projects".to_owned());
    };
    let (mut kept, mut problems): (Vec<Value>, Vec<JsString>) = (Vec::new(), Vec::new());
    for (index, entry) in list.iter().enumerate() {
        let at = format!("{path}[{index}]");
        match entry_problem(entry, &at, &kept, kind) {
            Some(problem) => problems.push(problem),
            None => {
                let mut project = entry.as_object().cloned().unwrap_or_default();
                for key in kind.lists {
                    let given = project.get(key).cloned();
                    project.insert(*key, given.unwrap_or_else(|| Value::Array(Vec::new())));
                }
                for key in kind.maps {
                    let given = project.get(key).cloned();
                    project.insert(*key, given.unwrap_or_else(|| Value::Object(Object::new())));
                }
                kept.push(Value::Object(project));
            }
        }
    }
    Verdict::Kept(Value::Array(kept), problems)
}

fn entry_problem(entry: &Value, at: &str, kept: &[Value], kind: &Kind) -> Option<JsString> {
    let Some(entry) = entry.as_object() else {
        return Some(js!(
            "\"",
            at,
            "\" must be an object, got ",
            show(Some(entry)),
            "; it is skipped"
        ));
    };
    let named = string(entry.get("name")).filter(|name| !name.is_empty());
    let skipped = named.map_or_else(
        || JsString::from("it is skipped"),
        |name| js!("project ", quote(name), " is skipped"),
    );
    if let Some((key, _)) = entry
        .iter()
        .find(|(key, _)| !kind.fields.iter().any(|(f, _)| key == f))
    {
        return Some(js!("unknown key \"", at, ".", key, "\"; ", skipped));
    }
    for (key, field) in kind.fields {
        let given = entry.get(key);
        if given.is_none() && !kind.required.contains(key) {
            continue;
        }
        let why = match field(given) {
            Verdict::Fits | Verdict::Kept(..) => continue,
            Verdict::Problem(problem) => problem,
            Verdict::Expected(expected) => js!("must be ", expected, ", got ", show(given)),
        };
        return Some(js!("\"", at, ".", *key, "\" ", why, "; ", skipped));
    }
    if let Some((key, problem)) = kind.check.and_then(|check| check(entry)) {
        return Some(js!("\"", at, ".", key, "\" ", problem, "; ", skipped));
    }
    let named = named?;
    if kept
        .iter()
        .any(|project| project.get("name").and_then(Value::as_js_str) == Some(named))
    {
        return Some(js!(
            "\"",
            at,
            ".name\" repeats ",
            quote(named),
            " of an earlier project; it is skipped"
        ));
    }
    None
}

fn verdict(ok: bool, expected: &str) -> Verdict {
    if ok {
        Verdict::Fits
    } else {
        Verdict::Expected(expected.to_owned())
    }
}

pub(crate) fn non_empty_string(v: Option<&Value>) -> Verdict {
    verdict(
        string(v).is_some_and(|s| !s.is_empty()),
        "a non-empty string",
    )
}

fn boolean(v: Option<&Value>) -> Verdict {
    verdict(v.and_then(Value::as_bool).is_some(), "true or false")
}

fn string_list(v: Option<&Value>) -> Verdict {
    verdict(v.and_then(strings).is_some(), "an array of strings")
}

fn positive(v: Option<&Value>) -> Verdict {
    verdict(v.is_some_and(positive_integer), "a positive integer")
}

/// `globs`: a non-empty list of globs that compile.
fn globs(v: Option<&Value>) -> Verdict {
    match v.and_then(strings).filter(|globs| !globs.is_empty()) {
        None => Verdict::Expected("a non-empty array of strings".to_owned()),
        Some(globs) => compiles(globs).map_or(Verdict::Fits, Verdict::Problem),
    }
}

pub(crate) fn variables(v: Option<&Value>) -> Verdict {
    let ok = record(v).is_some_and(|map| map.iter().all(|(_, value)| value.as_js_str().is_some()));
    verdict(ok, "an object from variable name to string")
}

/// `insideRoot` as a field: a path inside the worktree, relative to its root.
pub(crate) fn inside_root_field(v: Option<&Value>) -> Verdict {
    verdict(
        string(v).is_some_and(|path| inside_root(&units(path))),
        "a path inside the worktree, relative to its root",
    )
}

const PREPARE_SHAPE: &str = "{ command: [executable, ...arguments], timeoutSeconds?: seconds }";

/// Spec 020 D15.1: `{ command: string[], timeoutSeconds?: number }`.
fn prepare(v: Option<&Value>) -> Verdict {
    let Some(prepare) = record(v) else {
        return Verdict::Expected(PREPARE_SHAPE.to_owned());
    };
    if let Some((key, _)) = prepare
        .iter()
        .find(|(key, _)| !(key == &"command" || key == &"timeoutSeconds"))
    {
        return Verdict::Problem(js!(
            "has an unknown key \"",
            key,
            "\"; it takes ",
            PREPARE_SHAPE
        ));
    }
    let command = prepare.get("command");
    let list = command.and_then(strings);
    if !list.is_some_and(|list| list.first().is_some_and(|first| !first.is_empty())) {
        return Verdict::Problem(js!(
            "has a command that is not a list with an executable first: ",
            show(command),
            "; it takes ",
            PREPARE_SHAPE
        ));
    }
    let timeout = prepare.get("timeoutSeconds");
    if timeout.is_some_and(|t| !finite(t).is_some_and(|x| x > 0.0)) {
        return Verdict::Problem(js!(
            "has a timeoutSeconds that is not a positive number: ",
            show(timeout)
        ));
    }
    Verdict::Fits
}

/// Spec 027 D2.3: `slots`, `toxParallelEnv` a boolean and `max` a positive integer, no other key.
fn slots(v: Option<&Value>) -> Verdict {
    let ok = record(v).is_some_and(|slots| {
        slots.iter().all(|(key, value)| {
            (is(key, "toxParallelEnv") && value.as_bool().is_some())
                || (is(key, "max") && positive_integer(value))
        })
    });
    verdict(
        ok,
        "{ toxParallelEnv?: true or false, max?: a positive integer }",
    )
}

/// D1, D2: a relative `python` resolves from `cwd` and stays inside the worktree.
fn python_inside_root(entry: &Object) -> Option<(&'static str, JsString)> {
    let python = entry.get("python")?.as_js_str()?;
    let python_units = units(python);
    if python_units.first() == Some(&(b'/' as u16)) {
        return None;
    }
    let cwd = string(entry.get("cwd")).map_or_else(|| vec![b'.' as u16], units);
    if inside_root(&join(&cwd, &forward_slashes(&python_units))) {
        return None;
    }
    Some((
        "python",
        js!(
            "must stay inside the worktree when relative (absolute only for an environment outside it), got ",
            quote(python)
        ),
    ))
}

/// Spec 028 D1: `config` inside the worktree.
fn config_path(v: Option<&Value>) -> Verdict {
    match non_empty_string(v) {
        Verdict::Fits => inside_root_field(v),
        other => other,
    }
}

/// `CONFIG_EXTENSIONS` (`policy-jest.ts`).
const CONFIG_EXTENSIONS: [&str; 7] = [".js", ".ts", ".mjs", ".cjs", ".mts", ".cts", ".json"];

/// D1: `config` names a file Jest reads as a config, or a `package.json`.
fn config_file(entry: &Object) -> Option<(&'static str, JsString)> {
    let config = entry.get("config")?.as_js_str()?;
    let slashed = forward_slashes(&units(config));
    let name = basename(&slashed);
    let extension = extname(name);
    let named = |text: &str| text.encode_utf16().eq(name.iter().copied());
    let extended = |text: &&str| text.encode_utf16().eq(extension.iter().copied());
    if named("package.json") || CONFIG_EXTENSIONS.iter().any(extended) {
        return None;
    }
    Some((
        "config",
        js!(
            "must name a Jest config file (",
            CONFIG_EXTENSIONS.join(", "),
            ") or a package.json, got ",
            quote(config)
        ),
    ))
}
