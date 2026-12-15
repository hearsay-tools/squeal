//! Turn the two runners' hook output into part bodies (018 D8, D23-D25).
//! Warnings belong to the recording, not its parts. Return them once, on
//! the first body, or as the recording's diagnostic when no process ended.
mod coverage;
mod flags;
mod graph;
mod node;
mod observe;
mod project;
mod report;
#[cfg(test)]
mod tests;
mod vitest;

use crate::withheld::{items, number};
pub(super) use flags::own_node_options;
pub(crate) use flags::tokenize;
use squeal_json::{JsString, Object, Value, array, object, parse, to_string};
use squeal_keys::js::{sort_utf16, sorted_unique};
use squeal_store::layout::normalize;
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::Path,
};

pub(super) fn runs(root: &Path, dir: &Path, policy: &Value) -> Result<Vec<Value>, String> {
    let mut notes = Vec::new();
    let mut bodies = vitest::runs(root, dir, policy, &mut notes)?;
    bodies.extend(node::runs(root, dir, &mut notes)?);
    if !notes.is_empty() {
        let Some(first) = bodies.first_mut() else {
            return Err(notes.join("\nsqueal ci record: "));
        };
        set(first, "warnings", notes);
    }
    Ok(bodies)
}
fn names(dir: &Path) -> Result<Vec<String>, String> {
    if !dir.exists() {
        return Ok(vec![]);
    }
    let mut names: Vec<_> = fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .map(|e| {
            e.map(|f| f.file_name().to_string_lossy().into_owned())
                .map_err(|e| e.to_string())
        })
        .collect::<Result<_, _>>()?;
    sort_utf16(&mut names);
    Ok(names)
}
fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}
fn strings(value: &Value) -> impl Iterator<Item = &str> {
    items(value).iter().filter_map(Value::as_str)
}
fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}
fn set(v: &mut Value, k: &str, value: impl Into<Value>) {
    if let Value::Object(o) = v {
        o.insert(k, value)
    }
}
fn nonempty(v: &mut Value, k: &str, values: Vec<String>) {
    if !values.is_empty() {
        set(v, k, values)
    }
}
fn relative(root: &Path, path: &str) -> Option<String> {
    let p = normalize(Path::new(path));
    let rel = p.strip_prefix(root).ok()?.to_str()?;
    (!rel.is_empty()).then(|| rel.to_owned())
}
fn project_path(root: &Path, path: &str) -> Option<String> {
    if path.split('/').any(|p| p == "node_modules") {
        None
    } else {
        relative(root, path)
    }
}
fn sorted(value: &Value, root: Option<&Path>) -> Value {
    match value {
        Value::Array(values) => Value::Array(values.iter().map(|v| sorted(v, root)).collect()),
        Value::Object(o) => {
            if root.is_some()
                && let Some(s) = o.get("squeal:regexp")
            {
                return s.clone();
            }
            let mut entries = o.iter().collect::<Vec<_>>();
            entries.sort_by_key(|(k, _)| *k);
            Value::Object(
                entries
                    .into_iter()
                    .map(|(k, v)| (k, sorted(v, root)))
                    .collect(),
            )
        }
        _ => match (root, value.as_str()) {
            (Some(root), Some(s)) => relative_text(root, s).into(),
            _ => value.clone(),
        },
    }
}
fn relative_text(root: &Path, s: &str) -> String {
    let root = root.to_string_lossy();
    let mut out = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\x1b' if chars.peek() == Some(&']') => {
                chars.next();
                while let Some(c) = chars.next() {
                    if c == '\x07' || (c == '\x1b' && chars.next_if_eq(&'\\').is_some()) {
                        break;
                    }
                }
            }
            '\x1b' | '\u{9b}' => {
                chars.next_if_eq(&'[');
                for c in chars.by_ref() {
                    if ('@'..='~').contains(&c) {
                        break;
                    }
                }
            }
            _ => out.push(c),
        }
    }
    out.replace(&format!("file://{root}/"), "")
        .replace(&format!("{root}/"), "")
        .replace(root.as_ref(), ".")
}
fn unique(used: &mut HashSet<JsString>, name: &JsString, line: &Value) -> JsString {
    if used.insert(name.clone()) {
        return name.clone();
    }
    let line = if line.is_null() {
        "?".into()
    } else {
        to_string(line)
    };
    let mut n = 1;
    loop {
        let mut candidate = name.clone();
        let suffix = if n == 1 {
            String::new()
        } else {
            format!(", {n}")
        };
        candidate.push_str(&format!(" (line {line}{suffix})"));
        if used.insert(candidate.clone()) {
            return candidate;
        }
        n += 1;
    }
}
fn by_ref(a: &Value, b: &Value) -> std::cmp::Ordering {
    let compare = |field: &str| a[field].as_js_str().cmp(&b[field].as_js_str());
    compare("project").then_with(|| compare("path"))
}
