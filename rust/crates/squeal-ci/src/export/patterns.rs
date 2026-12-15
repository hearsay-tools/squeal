//! D36. Never pass an absolute glob operand on to a downstream consumer.
use super::*;
use crate::select::patterns::Patterns;
pub(super) fn rooted(glob: &str) -> bool {
    glob.split(['{', ',', '(', '|', '!']).any(|s| {
        s.starts_with(['/', '\\'])
            || (s.as_bytes().get(1) == Some(&b':') && s.as_bytes()[0].is_ascii_alphabetic())
    })
}
fn safe(t: &Value) -> Option<Value> {
    if rooted(text(&t["cwd"])) {
        return None;
    }
    let mut out = t.as_object()?.clone();
    let mut dropped = false;
    for key in ["include", "exclude"] {
        if let Some(list) = t.get(key) {
            let globs = strings(list);
            let kept = globs.iter().filter(|g| !rooted(g)).collect::<Vec<_>>();
            dropped |= kept.len() != items(list).len();
            out.insert(key, kept);
        }
    }
    if dropped {
        out.insert("unsupported", true);
    }
    Some(out.into())
}
pub(super) fn record(patterns: &mut Option<Value>, t: &Value) {
    if let Some(new) = safe(t) {
        match patterns {
            Some(held) if *held != new => {
                if let Value::Object(o) = held {
                    o.insert("unsupported", true);
                }
            }
            None => *patterns = Some(new),
            _ => {}
        }
    }
}
pub(super) fn node(cwd: Option<&str>, entry: &Value) -> Option<Value> {
    let mut patterns = Object::new();
    if let Some(cwd) = cwd.filter(|s| !s.is_empty()) {
        patterns.insert("cwd", cwd);
    }
    patterns.insert("include", entry["include"].clone());
    let mut exclude = strings(&entry["exclude"]);
    exclude.extend(
        [
            "**/node_modules",
            "**/node_modules/**",
            "**/.git",
            "**/.git/**",
        ]
        .map(String::from),
    );
    patterns.insert("exclude", exclude);
    patterns.insert("dot", true);
    let mut p = safe(&patterns.into())?;
    if (Patterns::new(&p).is_none()
        || ["include", "exclude"]
            .iter()
            .flat_map(|k| strings(&entry[*k]))
            .any(|s| s.contains(['(', ')', '|', '\\']) || s.contains("[^")))
        && let Value::Object(ref mut o) = p
    {
        o.insert("unsupported", true);
    }
    Some(p)
}
pub(super) fn check(bundle: &Value) -> Result<(), String> {
    let reject = |p: &str| Err(format!("the export would hold the absolute path {p}"));
    for s in items(&bundle["observedStartup"]) {
        for p in strings(&s["paths"]) {
            if bundle::absolute(&p) {
                return reject(&p);
            }
        }
    }
    for e in items(&bundle["environments"]) {
        for pair in items(&e["descriptor"]["files"]) {
            if bundle::absolute(text(&pair[0])) {
                return reject(text(&pair[0]));
            }
        }
        let t = &e["testPatterns"];
        for p in ["include", "exclude"]
            .iter()
            .flat_map(|k| strings(&t[*k]))
            .chain([text(&t["cwd"]).to_owned()])
        {
            if rooted(&p) {
                return reject(&p);
            }
        }
    }
    for p in entries(&bundle["projectDiscovery"]).flat_map(|(_, v)| strings(v)) {
        if rooted(&p) {
            return reject(&p);
        }
    }
    Ok(())
}
