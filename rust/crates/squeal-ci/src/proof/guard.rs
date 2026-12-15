use crate::{
    git_names::{git, git_bytes},
    withheld::{entries, items},
};
use squeal_json::{JsString, Value, parse};
use squeal_policy::InputMatcher;
use std::{collections::HashSet, path::Path};
pub(super) const CONFIG: &str = "squeal.config.json";
pub(super) struct Config {
    pub inputs: Vec<InputMatcher>,
    pub ignore: Option<InputMatcher>,
    pub prefix: String,
}
pub(super) fn matcher<'a>(
    list: impl IntoIterator<Item = &'a JsString>,
) -> Result<InputMatcher, String> {
    InputMatcher::new(list).map_err(|e| format!("has a glob Squeal cannot use: {e}"))
}
fn globs(v: &Value) -> Result<InputMatcher, String> {
    let list = v
        .as_array()
        .filter(|l| l.iter().all(|s| s.as_js_str().is_some()))
        .ok_or("is not a list of globs")?;
    matcher(list.iter().filter_map(Value::as_js_str))
}
pub(super) fn config(root: &Path, sha: &str, warnings: &mut Vec<String>) -> Result<Config, String> {
    let mut c = Config {
        inputs: vec![],
        ignore: None,
        prefix: "refs/squeal".into(),
    };
    if git(root, &["ls-tree", "-z", "--name-only", sha, "--", CONFIG])?.is_empty() {
        return Ok(c);
    }
    let blob = git_bytes(root, &["cat-file", "blob", &format!("{sha}:{CONFIG}")])?;
    let s = std::str::from_utf8(&blob).map_err(|_| format!("{CONFIG} is not valid UTF-8"))?;
    let v = parse(s).map_err(|e| {
        let why = squeal_policy::json_parse_error(&s.encode_utf16().collect::<Vec<_>>())
            .map_or_else(|| e.to_string(), |s| s.to_string());
        format!("{CONFIG} is not valid JSON ({why})")
    })?;
    if v.as_object().is_none() {
        return Err(format!("{CONFIG} is not a JSON object"));
    }
    if let Some(inputs) = v.get("inputs") {
        let lists = if let Some(o) = inputs.as_object() {
            c.inputs.push(
                matcher(o.iter().map(|(k, _)| k)).map_err(|e| {
                    format!("\"inputs\" {}", e.replace("a glob", "a test-file glob"))
                })?,
            );
            o.iter().map(|(_, v)| v).collect()
        } else {
            vec![inputs]
        };
        for list in lists {
            c.inputs.push(globs(list).map_err(|e| {
                format!(
                    "\"inputs\" {}",
                    if e == "is not a list of globs" {
                        "is neither a list of globs nor a map of them"
                    } else {
                        &e
                    }
                )
            })?);
        }
    }
    if let Some(ignore) = v["ci"]["proof"].get("ignore") {
        match globs(ignore) {
            Ok(m) => c.ignore = Some(m),
            Err(e) => warnings.push(format!(
                "\"ci.proof.ignore\" at {} {e}; nothing ignored from it",
                &sha[..8]
            )),
        }
    }
    if let Some(prefix) = v["shared"]["ref"].as_str().filter(|s| !s.is_empty()) {
        c.prefix = prefix.into();
    }
    Ok(c)
}
#[derive(Default)]
pub(super) struct Guard {
    files: HashSet<String>,
    dirs: HashSet<String>,
}
impl Guard {
    fn add(&mut self, v: &Value) {
        if let Some(s) = v.as_str() {
            if s.ends_with('/') {
                self.dirs.insert(s.into());
            } else {
                self.files.insert(s.into());
            }
        }
    }
    pub fn include(&mut self, b: &Value) {
        for f in items(&b["testFiles"]) {
            self.add(&f["path"]);
            for p in items(&f["closure"]["paths"])
                .iter()
                .chain(entries(&f["observed"]).flat_map(|(_, l)| items(l)))
            {
                self.add(p);
            }
        }
        for s in items(&b["observedStartup"]) {
            for p in items(&s["paths"]) {
                self.add(p);
            }
        }
        for e in items(&b["environments"]) {
            for p in items(&e["descriptor"]["files"]) {
                self.add(&p[0]);
            }
        }
    }
    pub fn protects(&self, p: &str) -> bool {
        p == CONFIG
            || self.files.contains(p)
            || self.dirs.contains("./")
            || p.match_indices('/')
                .any(|(i, _)| self.dirs.contains(&p[..=i]))
    }
}
