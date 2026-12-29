//! Keep the fields that validated, especially a group's ownership and trigger.
use super::*;

fn valid(raw: &Object, rules: &[(&str, KeyRule)], path: &JsString) -> Object {
    let mut group = Object::new();
    for (key, rule) in rules {
        let Some(value) = raw.get(key) else { continue };
        if rule(value, path).is_none() {
            group.insert(*key, value.clone());
        } else if let Some(fields) = value.as_object() {
            match *key {
                "limits" => group.insert(*key, valid(fields, LIMITS, path)),
                "deferUnderLoad" => group.insert(*key, valid(fields, DEFER, path)),
                _ => {}
            }
        }
    }
    group
}

/// Index, offending field and group name of a manual fallback.
pub(crate) type Held = (usize, &'static str, String);

pub(crate) fn groups(entries: &[Value]) -> Option<(Vec<Value>, Vec<Held>)> {
    let mut groups = Vec::new();
    let mut held = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        let path = JsString::from(format!("checks[{index}]"));
        let raw = entry.as_object()?;
        let lint = is_lint(entry) && raw.get("runner").is_none();
        if lint && (raw.get("tests").is_some() || raw.get("project").is_some()) {
            return None;
        }
        let mut group = valid(raw, if lint { &LINT_RULES } else { &TEST_RULES }, &path);
        let mut problem = group.get("at").is_none().then_some("at");
        if !lint {
            if raw.get("project").is_some() && group.get("project").is_none() {
                problem = Some("project");
            }
            if let Some(files) = raw.get("tests")
                && group.get("tests").is_none()
            {
                problem = Some("tests");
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
        }
        if let Some(field) = problem {
            group.insert("at", "manual");
            held.push((index, field, group.get("name")?.as_str()?.to_owned()));
        }
        let group = Value::Object(group);
        if entry_problem(&group, &path, false).is_some()
            || name_problem(&group, &path, &groups).is_some()
        {
            return None;
        }
        groups.push(group);
    }
    Some((groups, held))
}
