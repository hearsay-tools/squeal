use crate::git_names::ignored_tops;
use squeal_json::{Object, Value, object, parse};
use squeal_keys::{
    files::names_hash,
    js::{sort_utf16, sorted_unique},
};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::Path,
};
pub(crate) fn items(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
pub(crate) fn strings(v: &Value) -> Vec<String> {
    items(v)
        .iter()
        .filter_map(Value::as_str)
        .map(String::from)
        .collect()
}
pub(crate) fn entries(v: &Value) -> impl Iterator<Item = (&str, &Value)> {
    v.as_object()
        .into_iter()
        .flat_map(Object::iter)
        .filter_map(|(k, v)| Some((k.as_str()?, v)))
}
pub(crate) fn number(v: &Value) -> Option<f64> {
    match v {
        Value::Int(i) => Some(*i as f64),
        Value::Real(n) => Some(*n),
        _ => None,
    }
}

pub struct Evidence {
    pub lines: Vec<Value>,
    pub hooks: Value,
}
pub fn read_evidence(dir: &Path) -> Result<Evidence, String> {
    let mut lines = vec![];
    let mut ms = 0.;
    let mut threads = 0i64;
    let mut names = vec![];
    if let Ok(files) = fs::read_dir(dir) {
        for file in files {
            let name = file
                .map_err(|e| e.to_string())?
                .file_name()
                .to_string_lossy()
                .into_owned();
            if name.ends_with(".ndjson") {
                names.push(name);
            }
        }
    }
    sort_utf16(&mut names);
    for name in names {
        let data = fs::read(dir.join(name)).map_err(|e| e.to_string())?;
        let mut latest = None;
        for line in String::from_utf8_lossy(&data).split('\n') {
            let Ok(v @ Value::Object(_)) = parse(line) else {
                continue;
            };
            if let Some(o) = number(&v["o"]).filter(|n| n.is_finite() && *n >= 0.) {
                latest = Some(o.max(latest.unwrap_or(0.)));
            }
            lines.push(v);
        }
        if let Some(time) = latest {
            ms += time;
            threads += 1;
        }
    }
    Ok(Evidence {
        lines,
        hooks: object! {"ms"=>ms,"threads"=>threads},
    })
}
pub fn read_recorded(dir: &Path) -> Result<Value, String> {
    Ok(read_evidence(dir)?.recorded(|_, _| None))
}
impl Evidence {
    /// 032-910. The hooks give the checkout's own listing as names, and what
    /// came or went in it as `./<name>`. Leave out what git ignores: tools and
    /// tests make and remove such entries there all the time.
    pub fn settle_tops(&mut self, root: &Path) -> Result<(), String> {
        let listed = |v: &Value| Some(strings(&parse(v.as_str()?.strip_prefix("n:")?).ok()?));
        let entered = |p: &str| Some(p.strip_prefix("./").filter(|n| !n.is_empty())?.to_owned());
        let names = sorted_unique(self.lines.iter().flat_map(|l| {
            let seen = listed(&l["e"]["./"]).unwrap_or_default();
            let moved = strings(&l["w"]).into_iter().filter_map(|p| entered(&p));
            seen.into_iter().chain(moved).collect::<Vec<_>>()
        }));
        let ignored = ignored_tops(root, &names)?;
        for line in &mut self.lines {
            let names = listed(&line["e"]["./"]);
            let Value::Object(line) = line else { continue };
            if let Some(mut names) = names
                && let Some(Value::Object(e)) = line.get("e")
            {
                names.retain(|n| n != ".git" && !ignored.contains(n));
                let mut e = e.clone();
                e.insert("./", names_hash(&names));
                line.insert("e", e);
            }
            let Some(written) = line.get("w").map(strings) else {
                continue;
            };
            let kept = written.into_iter().filter_map(|p| {
                let Some(name) = entered(&p) else {
                    return Some(p);
                };
                (!ignored.contains(&name)).then(|| "./".to_owned())
            });
            line.insert("w", kept.collect::<Vec<_>>());
        }
        Ok(())
    }
    pub fn signed_paths(&self) -> Vec<String> {
        sorted_unique(
            self.lines
                .iter()
                .flat_map(|l| entries(&l["e"]))
                .filter_map(|(p, v)| v.as_str()?.starts_with("s:").then_some(p)),
        )
    }
    pub fn recorded(&self, certify: impl Fn(&str, &str) -> Option<Value>) -> Value {
        let mut values = HashMap::new();
        let mut cancelled = HashSet::new();
        let mut trees = HashSet::new();
        for l in &self.lines {
            for (p, v) in entries(&l["e"]) {
                let value = match v.as_str() {
                    Some(s) if s.starts_with("s:") => certify(p, s),
                    Some(_) => Some(v.clone()),
                    None if v.is_null() => Some(Value::Null),
                    _ => continue,
                };
                if value.is_none() || values.get(p).is_some_and(|old| Some(old) != value.as_ref()) {
                    cancelled.insert(p.to_owned());
                } else if let Some(value) = value {
                    values.insert(p, value);
                }
            }
            cancelled.extend(strings(&l["w"]));
            trees.extend(strings(&l["t"]));
        }
        let mut kept = Object::new();
        let all = trees.contains("");
        if !all {
            for p in sorted_unique(values.keys()) {
                let bare = p.trim_end_matches('/');
                if !cancelled.contains(&p)
                    && !trees.contains(bare)
                    && !bare
                        .match_indices('/')
                        .any(|(i, _)| trees.contains(&bare[..i]))
                {
                    kept.insert(&p, values[p.as_str()].clone());
                }
            }
        }
        let touched = if all {
            Value::from("all")
        } else {
            sorted_unique(cancelled.into_iter().chain(trees)).into()
        };
        object! {"evidence"=>kept,"hooks"=>self.hooks.clone(),"touched"=>touched,"withheld"=>super::withheld_of(&self.lines)}
    }
}
