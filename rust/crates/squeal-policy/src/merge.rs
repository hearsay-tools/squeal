//! Spec 001 D11's loader rules (`loadConfigFile`, `parse` and `merge` in
//! `src/core/daemon/config-file.ts`): the file's keys applied over the defaults by a shape of
//! rules. An unknown key or a value its rule refuses is a problem, and the default stays.

use squeal_json::{JsString, Object, Value};

use crate::file::ConfigFile;
use crate::text::{js, stringify};

/// What a rule says of one value (`Leaf` in `config-file.ts`).
pub(crate) enum Verdict {
    /// The value is kept as given.
    Fits,
    /// What was expected: the problem is `"<path>" must be <this>, got <value>`.
    Expected(String),
    /// The whole problem after the quoted path.
    Problem(JsString),
    /// The part of the value kept, and one problem per part dropped.
    Kept(Value, Vec<JsString>),
}

/// A rule for one key's value.
pub(crate) type Leaf = fn(&Value) -> Verdict;

/// A key's rule: a leaf, or a nested object of keys.
pub(crate) enum Rule {
    Leaf(Leaf),
    Shape(Shape),
}

/// The keys an object may hold, each with its rule.
pub(crate) type Shape = &'static [(&'static str, Rule)];

/// A config file applied over its defaults (`LoadedConfig`).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Loaded {
    pub value: Object,
    pub problems: Vec<JsString>,
    /// The file exists and cannot be read, is not JSON or is not an object.
    pub unparsed: bool,
    /// The path of each key the shape does not know.
    pub unknown_keys: Vec<JsString>,
    pub rejected: Vec<&'static str>,
    pub check_problems: Option<std::ops::Range<usize>>,
}

/// `loadConfigFile` past its read: `file` over `defaults` by `shape`.
pub(crate) fn load(file: &ConfigFile, shape: Shape, defaults: &Object) -> Loaded {
    let unparsed = |problem: JsString| Loaded {
        value: defaults.clone(),
        problems: vec![problem],
        unparsed: true,
        unknown_keys: Vec::new(),
        rejected: Vec::new(),
        check_problems: None,
    };
    match file {
        ConfigFile::Missing => Loaded {
            value: defaults.clone(),
            problems: Vec::new(),
            unparsed: false,
            unknown_keys: Vec::new(),
            rejected: Vec::new(),
            check_problems: None,
        },
        ConfigFile::Unreadable(error) => unparsed(js!("could not be read: ", error)),
        ConfigFile::NotJson(message) => unparsed(js!("not valid JSON (", message, ")")),
        ConfigFile::NotObject(value) => {
            let got = match value {
                Value::Array(_) => "an array".to_owned(),
                other => stringify(other),
            };
            unparsed(js!("must be a JSON object, got ", got))
        }
        ConfigFile::Object(given) => {
            let mut found = Found::default();
            let value = merge(shape, defaults, given, &JsString::new(), &mut found);
            Loaded {
                value,
                problems: found.problems,
                unparsed: false,
                unknown_keys: found.unknown_keys,
                rejected: found.rejected,
                check_problems: found.check_problems,
            }
        }
    }
}

#[derive(Default)]
struct Found {
    problems: Vec<JsString>,
    unknown_keys: Vec<JsString>,
    rejected: Vec<&'static str>,
    check_problems: Option<std::ops::Range<usize>>,
}

fn merge(
    shape: Shape,
    defaults: &Object,
    given: &Object,
    prefix: &JsString,
    found: &mut Found,
) -> Object {
    let mut result = defaults.clone();
    for (key, value) in given.iter() {
        let path = js!(prefix, key);
        let rule = shape.iter().find(|(name, _)| key == name);
        let before = found.problems.len() - found.unknown_keys.len();
        match rule {
            None => {
                found.problems.push(unknown_key(&path));
                found.unknown_keys.push(path);
            }
            Some((_, Rule::Leaf(leaf))) => match leaf(value) {
                Verdict::Fits => result.insert(key, value.clone()),
                Verdict::Kept(kept, problems) => {
                    if prefix.is_empty() && key == "checks" && !problems.is_empty() {
                        let start = found.problems.len();
                        found.check_problems = Some(start..start + problems.len());
                    }
                    result.insert(key, kept);
                    found.problems.extend(problems);
                }
                Verdict::Problem(problem) => found.problems.push(js!("\"", path, "\" ", problem)),
                Verdict::Expected(expected) => found.problems.push(js!(
                    "\"",
                    path,
                    "\" must be ",
                    expected,
                    ", got ",
                    stringify(value)
                )),
            },
            Some((name, Rule::Shape(nested))) => match value.as_object() {
                None => found.problems.push(js!(
                    "\"",
                    path,
                    "\" must be an object, got ",
                    stringify(value)
                )),
                Some(value) => {
                    let empty = Object::new();
                    let defaults = defaults
                        .get(name)
                        .and_then(Value::as_object)
                        .unwrap_or(&empty);
                    let merged = merge(nested, defaults, value, &js!(path, "."), found);
                    result.insert(key, merged);
                }
            },
        }
        // Record the rejected section where we know the rule. Never classify
        // a diagnostic by parsing its text or a user-supplied key.
        if prefix.is_empty()
            && let Some((name, _)) = rule
            && found.problems.len() - found.unknown_keys.len() > before
        {
            found.rejected.push(name);
        }
    }
    result
}

/// `unknownKey(path)`: the problem for a key at `path` the loader does not know.
pub(crate) fn unknown_key(path: &JsString) -> JsString {
    js!("unknown key \"", path, "\"")
}
