//! The `runtimeFiles` leaf (`src/core/daemon/policy-runtime.ts`): a bad rule is one problem and
//! contributes nothing; the valid rules apply.

use squeal_json::{JsString, Object, Value};

use crate::glob::compiles;
use crate::merge::Verdict;
use crate::path::{forward_slashes, normalize_runtime_path};
use crate::text::{is, js, strings, units};

const FIELDS: [&str; 4] = ["project", "tests", "paths", "createdByRun"];

pub(crate) fn runtime_files(value: &Value) -> Verdict {
    let Some(rules) = value.as_array() else {
        return Verdict::Expected("an array of runtime-file rules".to_owned());
    };
    let (mut kept, mut problems) = (Vec::new(), Vec::new());
    for (index, rule) in rules.iter().enumerate() {
        match runtime_rule(rule) {
            Ok(rule) => kept.push(Value::Object(rule)),
            Err(message) => problems.push(js!("runtimeFiles[", index.to_string(), "]: ", message)),
        }
    }
    Verdict::Kept(Value::Array(kept), problems)
}

fn runtime_rule(rule: &Value) -> Result<Object, JsString> {
    let rule = rule
        .as_object()
        .ok_or_else(|| JsString::from("must be an object"))?;
    let unknown: Vec<&JsString> = rule
        .iter()
        .map(|(key, _)| key)
        .filter(|key| !FIELDS.iter().any(|f| is(key, f)))
        .collect();
    if let Some((first, rest)) = unknown.split_first() {
        let mut message = js!("unknown fields: ", *first);
        for key in rest {
            message.push_str(", ");
            message.push_js(key);
        }
        return Err(message);
    }
    let project = rule
        .get("project")
        .and_then(Value::as_js_str)
        .ok_or_else(|| JsString::from("project must be a string"))?;
    let created = rule.get("createdByRun");
    if created.is_some_and(|c| c.as_bool().is_none()) {
        return Err("createdByRun must be a boolean".into());
    }
    let mut lists = Vec::new();
    for key in ["tests", "paths"] {
        let list = rule
            .get(key)
            .and_then(strings)
            .filter(|list| !list.is_empty() && list.iter().all(|s| !s.is_empty()))
            .ok_or_else(|| js!(key, " must be a nonempty array of nonempty strings"))?;
        lists.push(list);
    }
    let tests: Vec<JsString> = lists[0]
        .iter()
        .map(|glob| {
            let mut glob = forward_slashes(&units(glob));
            while glob.starts_with(&[b'.' as u16, b'/' as u16]) {
                glob.drain(..2);
            }
            JsString::from_utf16(glob)
        })
        .collect();
    if tests
        .iter()
        .any(|glob| units(glob).first() == Some(&(b'!' as u16)) || units(glob).contains(&0))
    {
        return Err("invalid test glob".into());
    }
    if let Some(problem) = compiles(&tests) {
        return Err(problem);
    }
    let mut paths = lists[1]
        .iter()
        .map(|path| normalize_runtime_path(path))
        .collect::<Result<Vec<_>, _>>()?;
    paths.sort();
    paths.dedup();
    let mut kept = Object::new();
    kept.insert("project", project);
    kept.insert("tests", Value::from(tests));
    kept.insert("paths", Value::from(paths));
    if created.and_then(Value::as_bool) == Some(true) {
        kept.insert("createdByRun", true);
    }
    Ok(kept)
}
