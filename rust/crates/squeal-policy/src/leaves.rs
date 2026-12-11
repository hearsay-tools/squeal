//! The leaves of `src/core/daemon/policy.ts`, `policy-code.ts`, `policy-lint.ts`,
//! `policy-gate.ts`, `policy-node.ts`, `policy-shared.ts`, `policy-slow.ts` and `host-idle.ts`.

use squeal_json::{JsString, Value};

use crate::glob::{compiles, compiles_input};
use crate::merge::{Leaf, Verdict};
use crate::text::{
    finite, integer, is, js, positive_integer as is_positive_integer, safe_integer,
    strings as string_list,
};

pub(crate) fn expected(text: &str) -> Verdict {
    Verdict::Expected(text.to_owned())
}

pub(crate) fn when(ok: bool, text: &str) -> Verdict {
    if ok { Verdict::Fits } else { expected(text) }
}

pub(crate) fn boolean(v: &Value) -> Verdict {
    when(v.as_bool().is_some(), "true or false")
}

pub(crate) fn strings(v: &Value) -> Verdict {
    when(string_list(v).is_some(), "an array of strings")
}

/// `strings(v) ?? compiles(v)`: the globs of `vitest`, `complexity`, `coverage` and `lint`.
pub(crate) fn globs(v: &Value) -> Verdict {
    match string_list(v) {
        None => expected("an array of strings"),
        Some(globs) => compiles(globs).map_or(Verdict::Fits, Verdict::Problem),
    }
}

pub(crate) fn at_least_zero(v: &Value) -> Verdict {
    when(finite(v).is_some_and(|x| x >= 0.0), "a number >= 0")
}

pub(crate) fn above_zero(v: &Value) -> Verdict {
    when(finite(v).is_some_and(|x| x > 0.0), "a number > 0")
}

pub(crate) fn positive_integer(v: &Value) -> Verdict {
    when(is_positive_integer(v), "a positive integer")
}

pub(crate) fn runner_nice(v: &Value) -> Verdict {
    when(
        integer(v).is_some_and(|x| (0.0..=19.0).contains(&x)),
        "an integer from 0 to 19",
    )
}

pub(crate) fn host_idle(v: &Value) -> Verdict {
    when(
        safe_integer(v).is_some_and(|x| x >= 0.0),
        "a whole number of minutes >= 0",
    )
}

/// `orNull(leaf)`.
pub(crate) fn or_null(v: &Value, leaf: Leaf) -> Verdict {
    if v.is_null() {
        return Verdict::Fits;
    }
    match leaf(v) {
        Verdict::Expected(text) => Verdict::Expected(format!("{text}, or null")),
        other => other,
    }
}

pub(crate) fn timeout_ms(v: &Value) -> Verdict {
    or_null(v, positive_integer)
}

pub(crate) fn host_idle_minutes(v: &Value) -> Verdict {
    or_null(v, host_idle)
}

pub(crate) fn max_commit_daemons(v: &Value) -> Verdict {
    or_null(v, positive_integer)
}

pub(crate) fn max_size_mb(v: &Value) -> Verdict {
    or_null(v, above_zero)
}

/// `oneOf(...values)`.
pub(crate) fn one_of(v: &Value, values: &[&str]) -> Verdict {
    if values.iter().any(|value| v == value) {
        return Verdict::Fits;
    }
    let quoted: Vec<String> = values.iter().map(|s| format!("\"{s}\"")).collect();
    Verdict::Expected(format!("one of {}", quoted.join(", ")))
}

pub(crate) fn on_start(v: &Value) -> Verdict {
    one_of(v, &["lookup-then-run-missing", "lookup-only"])
}

pub(crate) fn rank(v: &Value) -> Verdict {
    one_of(v, &["tokens", "duration"])
}

pub(crate) fn trigger(v: &Value) -> Verdict {
    one_of(v, &["continuous", "idle"])
}

pub(crate) fn node(v: &Value) -> Verdict {
    when(
        v == &"project" || v == &"session",
        "\"project\" or \"session\"",
    )
}

pub(crate) fn lint_tools(v: &Value) -> Verdict {
    let tools = v.as_array().is_some_and(|items| {
        items
            .iter()
            .all(|tool| tool == &"eslint" || tool == &"oxlint")
    });
    when(tools, "an array of eslint and oxlint")
}

pub(crate) fn gate_groups(v: &Value) -> Verdict {
    when(
        v.is_null() || string_list(v).is_some(),
        "an array of check-group names, or null",
    )
}

/// `inputs` (spec 001 D11, 018 D35): a list of globs, or a map from test-file glob to globs.
pub(crate) fn inputs(v: &Value) -> Verdict {
    let list = string_list(v);
    let map = v
        .as_object()
        .filter(|map| map.iter().all(|(_, globs)| string_list(globs).is_some()));
    let rules: Vec<Vec<&JsString>> = match (&list, map) {
        (Some(list), _) => vec![list.clone()],
        (None, Some(map)) => map
            .iter()
            .filter_map(|(_, globs)| string_list(globs))
            .collect(),
        (None, None) => {
            return expected(
                "an array of strings, or an object from test-file glob to an array of strings",
            );
        }
    };
    let keys: Vec<&JsString> = match (&list, map) {
        (None, Some(map)) => map.iter().map(|(key, _)| key).collect(),
        _ => Vec::new(),
    };
    if let Some(problem) = compiles(keys) {
        return Verdict::Problem(problem);
    }
    rules
        .into_iter()
        .find_map(compiles_input)
        .map_or(Verdict::Fits, Verdict::Problem)
}

/// `ci.proof.ignore` (spec 018 D41): an ordered list of globs, `!` allowed.
pub(crate) fn proof_ignore(v: &Value) -> Verdict {
    match string_list(v) {
        None => expected("an array of strings"),
        Some(globs) => compiles_input(globs).map_or(Verdict::Fits, Verdict::Problem),
    }
}

/// `slowInclude` (spec 004 D1): a glob that does not compile is left out.
pub(crate) fn slow_include(v: &Value) -> Verdict {
    let Some(globs) = string_list(v) else {
        return expected("an array of strings");
    };
    let (mut kept, mut problems) = (Vec::new(), Vec::new());
    for (index, glob) in globs.into_iter().enumerate() {
        match compiles([glob]) {
            None => kept.push(Value::String(glob.clone())),
            Some(bad) => problems.push(js!(
                "\"slow.include[",
                index.to_string(),
                "]\" ",
                bad,
                "; it is left out"
            )),
        }
    }
    Verdict::Kept(Value::Array(kept), problems)
}

/// `MAX_LOOK_AGAIN_SECONDS` (`policy-shared.ts`).
pub(crate) const MAX_LOOK_AGAIN_SECONDS: f64 = 2_147_483.0;

pub(crate) fn seconds(v: &Value, min: f64) -> Verdict {
    when(
        integer(v).is_some_and(|x| x >= min && x <= MAX_LOOK_AGAIN_SECONDS),
        &format!("a whole number from {min} to {MAX_LOOK_AGAIN_SECONDS}"),
    )
}

pub(crate) fn every_seconds(v: &Value) -> Verdict {
    seconds(v, 1.0)
}

pub(crate) fn for_seconds(v: &Value) -> Verdict {
    seconds(v, 0.0)
}

pub(crate) fn shared_ref(v: &Value) -> Verdict {
    let ok = v.is_null() || v.as_js_str().is_some_and(is_shared_ref);
    when(
        ok,
        "a ref prefix outside refs/heads, refs/tags and refs/remotes, such as \"refs/squeal\", or null",
    )
}

/// `isSharedRef(prefix)`: refs `<prefix>/<sha>` outside what a clone fetches.
pub(crate) fn is_shared_ref(prefix: &JsString) -> bool {
    let Some(prefix) = prefix.as_str() else {
        // A lone surrogate fails `COMPONENT`, which is ASCII.
        return false;
    };
    let parts: Vec<&str> = prefix.split('/').collect();
    if parts[0] != "refs" || parts.len() < 2 {
        return false;
    }
    let reserved = ["refs/heads", "refs/tags", "refs/remotes"];
    if reserved
        .iter()
        .any(|r| prefix == *r || prefix.starts_with(&format!("{r}/")))
    {
        return false;
    }
    parts[1..].iter().all(|p| {
        let mut chars = p.chars();
        let first = chars.next();
        first.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
            && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
            && !p.contains("..")
            && !p.ends_with(".lock")
    })
}

/// Whether `text` is one of `words` (`values.includes(v)`).
pub(crate) fn among(text: &JsString, words: &[&str]) -> bool {
    words.iter().any(|word| is(text, word))
}
