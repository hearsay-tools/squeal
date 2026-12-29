//! Spec 019 D1: the `checks` leaf (`src/core/daemon/policy-checks.ts`). Each entry is checked on
//! its own; a bad entry is one problem and is left out. What needs the other keys or groups is
//! [`crate::settle`]'s.

use squeal_json::{JsString, Object, Value};

use crate::glob::compiles;
use crate::leaves::among;
use crate::merge::Verdict;
use crate::text::{finite, is, is_space, js, positive_integer as is_positive, show, strings};

/// D1: the moments from soonest to latest (`CHECK_MOMENTS`).
pub(crate) const MOMENTS: [&str; 5] = ["edit", "pause", "stop", "commit", "manual"];
const RUNNERS: [&str; 3] = ["vitest", "nodeTest", "pytest"];
/// D2: the default groups' names (`DEFAULT_GROUP_NAMES`).
const DEFAULT_GROUP_NAMES: [&str; 2] = ["tests", "slow"];
/// Row 005-126: the most characters a check's description has.
const DESCRIPTION_MAX_CHARS: usize = 200;

/// What one key's value is wrong by: the whole problem after its quoted path.
type KeyRule = fn(&Value, &JsString) -> Option<JsString>;

fn must(value: &Value, path: &JsString, expected: &str, ok: bool) -> Option<JsString> {
    (!ok).then(|| {
        js!(
            "\"",
            path,
            "\" must be ",
            expected,
            ", got ",
            show(Some(value))
        )
    })
}

fn one_of(value: &Value, path: &JsString, values: &[&str], hint: &str) -> Option<JsString> {
    let quoted: Vec<String> = values.iter().map(|v| format!("\"{v}\"")).collect();
    let ok = value.as_js_str().is_some_and(|v| among(v, values));
    must(
        value,
        path,
        &format!("one of {}{hint}", quoted.join(", ")),
        ok,
    )
}

/// `NAME`: a word, so `squeal run <group>` never reads as a path or a flag.
pub(crate) fn is_name(text: &JsString) -> bool {
    text.as_str().is_some_and(|text| {
        let mut chars = text.chars();
        chars.next().is_some_and(|c| c.is_ascii_alphanumeric())
            && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    })
}

fn name(v: &Value, p: &JsString) -> Option<JsString> {
    let ok = v.as_js_str().is_some_and(is_name);
    must(v, p, "a name of letters, digits, - and _", ok)
}

fn moment(v: &Value, p: &JsString) -> Option<JsString> {
    one_of(v, p, &MOMENTS, "")
}

/// Row 005-174 (019 D6, `JEST_RUNNER_HINT`): exactly `"jest"` points to the top-level `jest`
/// list, before the `, got` that `squeal checks` cuts.
const JEST_RUNNER_HINT: &str =
    "; Jest is supported through the top-level \"jest\" project list, not \"checks[].runner\"";

fn runner(v: &Value, p: &JsString) -> Option<JsString> {
    let hint = if v == &"jest" { JEST_RUNNER_HINT } else { "" };
    one_of(v, p, &RUNNERS, hint)
}

fn description(v: &Value, p: &JsString) -> Option<JsString> {
    let ok = v.as_js_str().is_some_and(|text| {
        let units: Vec<u16> = text.units().collect();
        units.iter().any(|&u| !is_space(u))
            && units.len() <= DESCRIPTION_MAX_CHARS
            && !units.iter().any(|&u| u == 0x0D || u == 0x0A)
    });
    must(v, p, "one line of 1 to 200 characters", ok)
}

fn names(v: &Value, p: &JsString) -> Option<JsString> {
    must(v, p, "an array of group names", strings(v).is_some())
}

fn at_least_zero(v: &Value, p: &JsString) -> Option<JsString> {
    must(v, p, "a number >= 0", finite(v).is_some_and(|x| x >= 0.0))
}

fn above_zero(v: &Value, p: &JsString) -> Option<JsString> {
    must(v, p, "a number > 0", finite(v).is_some_and(|x| x > 0.0))
}

fn positive_integer(v: &Value, p: &JsString) -> Option<JsString> {
    must(v, p, "a positive integer", is_positive(v))
}

fn priority(v: &Value, p: &JsString) -> Option<JsString> {
    one_of(v, p, &["normal", "low"], "")
}

fn project(v: &Value, p: &JsString) -> Option<JsString> {
    let ok = v.as_js_str().is_some_and(|s| !s.is_empty());
    must(v, p, "a non-empty string", ok)
}

fn tests(v: &Value, p: &JsString) -> Option<JsString> {
    let list = strings(v).filter(|list| !list.is_empty());
    let wrong = must(v, p, "a non-empty array of strings", list.is_some());
    wrong.or_else(|| compiles(list?).map(|bad| js!("\"", p, "\" ", bad)))
}

fn lint(v: &Value, p: &JsString) -> Option<JsString> {
    let ok = v.as_bool() == Some(true)
        || v.as_array().is_some_and(|tools| {
            !tools.is_empty() && tools.iter().all(|t| t == &"eslint" || t == &"oxlint")
        });
    must(
        v,
        p,
        "true, or a non-empty array of \"eslint\" and \"oxlint\"",
        ok,
    )
}

/// `object(rules)`: an unknown key or a bad value is the first problem found.
fn object(value: &Value, path: &JsString, rules: &[(&str, KeyRule)]) -> Option<JsString> {
    let Some(entry) = value.as_object() else {
        return Some(js!(
            "\"",
            path,
            "\" must be an object, got ",
            show(Some(value))
        ));
    };
    if let Some((key, _)) = entry
        .iter()
        .find(|(key, _)| !rules.iter().any(|(r, _)| key == r))
    {
        return Some(js!("unknown key \"", path, ".", key, "\""));
    }
    rules.iter().find_map(|(key, rule)| {
        let given = entry.get(key)?;
        rule(given, &js!(path, ".", *key))
    })
}

fn defer_under_load(v: &Value, p: &JsString) -> Option<JsString> {
    object(
        v,
        p,
        &[("maxLoadPerCpu", above_zero), ("maxDeferMs", at_least_zero)],
    )
}

/// D3: every key optional.
fn limits(v: &Value, p: &JsString) -> Option<JsString> {
    object(
        v,
        p,
        &[
            ("maxParallel", positive_integer),
            ("maxWorkers", positive_integer),
            ("priority", priority),
            ("deferUnderLoad", defer_under_load),
        ],
    )
}

const TEST_RULES: [(&str, KeyRule); 9] = [
    ("name", name),
    ("at", moment),
    ("description", description),
    ("after", names),
    ("quietMs", at_least_zero),
    ("limits", limits),
    ("runner", runner),
    ("project", project),
    ("tests", tests),
];
const LINT_RULES: [(&str, KeyRule); 4] = [
    ("name", name),
    ("at", moment),
    ("description", description),
    ("lint", lint),
];

/// The `checks` rule: the entries kept and one problem per entry left out.
pub(crate) fn check_groups(value: &Value) -> Verdict {
    let Some(entries) = value.as_array() else {
        return Verdict::Expected("an array of check groups".to_owned());
    };
    let (mut kept, mut problems): (Vec<Value>, Vec<JsString>) = (Vec::new(), Vec::new());
    for (index, entry) in entries.iter().enumerate() {
        let at = JsString::from(format!("checks[{index}]"));
        let problem = entry_problem(entry, &at).or_else(|| name_problem(entry, &at, &kept));
        match problem {
            None => kept.push(entry.clone()),
            Some(problem) => problems.push(problem),
        }
    }
    Verdict::Kept(Value::Array(kept), problems)
}

/// A name another kept group or a default group has.
fn name_problem(entry: &Value, at: &JsString, kept: &[Value]) -> Option<JsString> {
    let name = entry.get("name").and_then(Value::as_js_str)?;
    if among(name, &DEFAULT_GROUP_NAMES) {
        return Some(js!(
            "\"",
            at,
            ".name\" is \"",
            name,
            "\", the name of a default group; it is left out"
        ));
    }
    kept.iter()
        .any(|group| group.get("name").and_then(Value::as_js_str) == Some(name))
        .then(|| {
            js!(
                "\"",
                at,
                ".name\" repeats \"",
                name,
                "\" of an earlier group; it is left out"
            )
        })
}

fn entry_problem(entry: &Value, at: &JsString) -> Option<JsString> {
    let Some(group) = entry.as_object() else {
        return Some(js!(
            "\"",
            at,
            "\" must be an object, got ",
            show(Some(entry)),
            "; it is left out"
        ));
    };
    let problem = shape_problem(entry, group, at)?;
    Some(js!(problem, "; ", left_out(group)))
}

fn shape_problem(entry: &Value, group: &Object, at: &JsString) -> Option<JsString> {
    let is_test = group.get("runner").is_some();
    let is_lint = group.get("lint").is_some();
    if is_test && is_lint {
        return Some(js!(
            "\"",
            at,
            "\" has both \"runner\" and \"lint\"; a group has one"
        ));
    }
    if !is_test && !is_lint {
        return Some(js!(
            "\"",
            at,
            "\" has neither \"runner\" nor \"lint\"; a group needs one"
        ));
    }
    if is_lint {
        if let Some(key) = ["project", "tests"]
            .into_iter()
            .find(|key| group.get(key).is_some())
        {
            return Some(js!(
                "\"",
                at,
                ".",
                key,
                "\" needs \"runner\"; a lint group has none"
            ));
        }
        let unbuilt = ["after", "quietMs", "limits"]
            .into_iter()
            .find(|key| group.get(key).is_some());
        if let Some(key) = unbuilt {
            return Some(js!(
                "\"",
                at,
                ".",
                key,
                "\" applies to test groups only; a lint group has \"name\", \"lint\", \"at\" and \"description\""
            ));
        }
    }
    if let Some(key) = ["name", "at"]
        .into_iter()
        .find(|key| group.get(key).is_none())
    {
        return Some(js!(
            "\"",
            at,
            ".",
            key,
            "\" is missing; every group needs one"
        ));
    }
    object(entry, at, if is_test { &TEST_RULES } else { &LINT_RULES })
}

/// `leftOut`: the group by its name when it has a valid one.
fn left_out(group: &Object) -> JsString {
    match group.get("name").and_then(Value::as_js_str) {
        Some(name) if is_name(name) => js!("group \"", name, "\" is left out"),
        _ => "it is left out".into(),
    }
}

/// Whether `group` is a lint group (`"lint" in group`).
pub(crate) fn is_lint(group: &Value) -> bool {
    group.get("lint").is_some()
}

/// A group's name, `at` and `after`, as the settled checks read them.
pub(crate) fn group_name(group: &Value) -> &JsString {
    static EMPTY: std::sync::OnceLock<JsString> = std::sync::OnceLock::new();
    group
        .get("name")
        .and_then(Value::as_js_str)
        .unwrap_or_else(|| EMPTY.get_or_init(JsString::new))
}

pub(crate) fn group_after(group: &Value) -> Vec<&JsString> {
    group.get("after").and_then(strings).unwrap_or_default()
}

pub(crate) fn moment_index(at: &JsString) -> Option<usize> {
    MOMENTS.iter().position(|m| is(at, m))
}

/// The background runner must not return a rejected group's files to the
/// default edit group. Keep valid fields, in the original ownership order.
pub(crate) fn repair(entries: &[Value], without_after: bool) -> Vec<Value> {
    let mut groups = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        let path = JsString::from(format!("checks[{index}]"));
        let Some(raw) = entry.as_object() else {
            continue;
        };
        let mut group = Object::new();
        let rules: &[(&str, KeyRule)] = if is_lint(entry) {
            &LINT_RULES
        } else {
            &TEST_RULES
        };
        for (key, rule) in rules {
            if without_after && *key == "after" {
                continue;
            }
            if let Some(value) = raw.get(key)
                && rule(value, &path).is_none()
            {
                group.insert(*key, value.clone());
            }
        }
        let mut held = group.get("at").is_none();
        if !is_lint(entry)
            && let Some(files) = raw.get("tests")
            && group.get("tests").is_none()
        {
            held = true;
            let readable: Vec<_> = files
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_js_str)
                .filter(|s| compiles([*s]).is_none())
                .cloned()
                .collect();
            if !readable.is_empty() {
                group.insert("tests", readable);
            }
        }
        if held {
            group.insert("at", "manual");
        }
        let group = Value::Object(group);
        if entry_problem(&group, &path).is_none() && name_problem(&group, &path, &groups).is_none()
        {
            groups.push(group);
        }
    }
    groups
}
