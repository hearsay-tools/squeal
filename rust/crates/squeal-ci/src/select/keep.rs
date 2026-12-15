//! The shared D37 keep rule: an actual file pass at the exported key, plus
//! unchanged inputs. A skipped case inside a passing file does not veto it.
use super::{compare::Comparison, config::Rule, items, strings, text};
use squeal_json::Value;
use std::collections::{HashMap, HashSet};

type Id<'a> = (&'a str, &'a str);
fn passing<'a>(bundle: &'a Value) -> HashMap<Id<'a>, &'a Value> {
    let mut entries: HashMap<_, _> = items(&bundle["testFiles"])
        .iter()
        .map(|f| ((text(&f["project"]), text(&f["path"])), f))
        .collect();
    let mut passed = HashSet::new();
    for r in items(&bundle["results"]) {
        let id = (text(&r["project"]), text(&r["testPath"]));
        let Some(file) = entries.get(&id) else {
            continue;
        };
        if r["key"] != file["key"] || !matches!(r["outcome"].as_str(), Some("pass" | "skip")) {
            entries.remove(&id);
        } else if r["kind"] == "file" && r["outcome"] == "pass" {
            passed.insert(id);
        }
    }
    entries.retain(|id, _| passed.contains(id));
    entries
}

fn observed(file: &Value) -> impl Iterator<Item = &str> {
    ["observed", "observedDirect", "observedModules"]
        .into_iter()
        .flat_map(|key| strings(&file["observed"][key]))
}
pub(super) fn reads(file: &Value) -> impl Iterator<Item = &str> {
    strings(&file["closure"]["paths"]).chain(observed(file))
}
pub(super) fn runner_files(env: &Value) -> impl Iterator<Item = &str> {
    items(&env["descriptor"]["files"])
        .iter()
        .filter_map(|pair| pair[0].as_str())
}

pub(super) struct Prover<'a> {
    comparison: &'a Comparison,
    files: HashMap<Id<'a>, &'a Value>,
    runner_changes: HashSet<&'a str>,
    rules: &'a [Rule],
    changes: Vec<bool>,
}
impl<'a> Prover<'a> {
    pub fn new(bundle: &'a Value, c: &'a Comparison, rules: &'a [Rule]) -> Self {
        let mut runner_changes = HashSet::new();
        for env in items(&bundle["environments"]) {
            let p = text(&env["project"]);
            let files = &env["descriptor"]["files"];
            if !files.is_null()
                && (files.as_array().is_none()
                    || items(files).iter().any(|pair| pair[0].as_str().is_none()))
                || runner_files(env).any(|s| c.differs(s))
            {
                runner_changes.insert(p);
            } else {
                runner_changes.remove(p);
            }
        }
        for startup in items(&bundle["observedStartup"]) {
            if strings(&startup["paths"]).any(|s| c.differs(s)) {
                runner_changes.insert(text(&startup["project"]));
            }
        }
        let changes = rules
            .iter()
            .map(|r| c.changed.iter().any(|s| r.inputs.matches(s)))
            .collect();
        Self {
            comparison: c,
            files: passing(bundle),
            runner_changes,
            rules,
            changes,
        }
    }
    pub fn not_kept(&self, project: &str, path: &str) -> Option<&'static str> {
        let c = self.comparison;
        let Some(entry) = self.files.get(&(project, path)) else {
            return Some(if c.added.contains(path) {
                "new-file"
            } else {
                "missing-from-export"
            });
        };
        let changed = |s: &str| !s.ends_with('/') && c.differs(s);
        if entry["closure"].is_null()
            || c.differs(path)
            || strings(&entry["closure"]["paths"]).any(changed)
        {
            return Some("closure");
        }
        if observed(entry).any(changed) {
            return Some("observed");
        }
        if reads(entry).any(|s| s.ends_with('/') && c.differs(s)) {
            return Some("listing");
        }
        let applicable = |r: &&Rule| r.applies(path);
        let from = c.rules.iter().filter(applicable).map(|r| &r.globs);
        let to = self.rules.iter().filter(applicable).map(|r| &r.globs);
        if from.ne(to)
            || self
                .rules
                .iter()
                .zip(&self.changes)
                .any(|(r, changed)| *changed && r.applies(path))
        {
            return Some("declared-input");
        }
        self.runner_changes
            .contains(project)
            .then_some("runner-file")
    }
}
