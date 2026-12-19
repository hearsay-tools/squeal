//! Group ownership and narrowed file selection come from the committed policy.
use super::{Args, inventory::Inventory, runner::Runner, set, strings};
use squeal_json::{Value, object};
use squeal_policy::facts::PolicyFacts;
use squeal_store::repos::TestFileRef;
use std::{
    collections::{HashMap, HashSet},
    path::Path,
    time::Instant,
};
pub(super) struct Scope {
    facts: PolicyFacts,
    groups: Vec<Value>,
    outside: HashMap<String, [i64; 3]>,
    listed: i64,
    inside: i64,
    pub(super) narrowed: i64,
    pub(super) failures: Vec<Value>,
}
impl Scope {
    pub(super) fn new(root: &Path, inv: &Inventory, a: &Args) -> Result<Self, String> {
        let facts = PolicyFacts::of(root, &inv.loaded).map_err(|e| e.to_string())?;
        let tests = facts
            .groups()
            .iter()
            .filter(|g| g.select_kind() != "lint")
            .map(|g| g.name.to_string())
            .collect::<Vec<_>>();
        for name in &a.groups {
            if !tests.contains(name) {
                return Err(if facts.groups().iter().any(|g| g.name == name.as_str()) {
                    format!(
                        "--group {name}: \"{name}\" is a lint group, and the gate runs test groups only"
                    )
                } else {
                    format!(
                        "--group {name}: no test group of that name at the merge base; its test groups are {}",
                        tests.join(", ")
                    )
                });
            }
        }
        let configured = &inv.policy["gateGroups"];
        let mut groups = vec![];
        for g in facts.groups().iter().filter(|g| g.select_kind() != "lint") {
            let added = a.groups.contains(&g.name.to_string());
            let from = if a.narrow && !a.groups.is_empty() {
                added.then_some("--group")
            } else if strings(configured).contains(&g.name.to_string()) {
                Some("gate.groups")
            } else if configured.is_null() && a.narrow {
                Some("--narrow")
            } else if configured.is_null() && g.at != "manual" {
                Some("default")
            } else {
                added.then_some("--group")
            };
            if let Some(from) = from {
                groups.push(object! {"name"=>&g.name,"at"=>&g.at,"from"=>from})
            }
        }
        Ok(Self {
            facts,
            groups,
            outside: HashMap::new(),
            listed: 0,
            inside: 0,
            narrowed: 0,
            failures: vec![],
        })
    }
    pub(super) fn group(&self, f: &TestFileRef) -> String {
        self.facts
            .group_of(&f.project, &f.path.encode_utf16().collect::<Vec<_>>())
            .name
            .to_string()
    }
    pub(super) fn admit(&mut self, group: &str, chosen: bool, explicit: bool) -> bool {
        self.listed += 1;
        if self.groups.iter().any(|g| g["name"] == group) {
            self.inside += 1;
            return true;
        }
        let row = self.outside.entry(group.into()).or_default();
        row[0] += 1;
        if chosen {
            row[if explicit { 2 } else { 1 }] += 1
        }
        explicit
    }
    pub(super) fn report(self) -> Value {
        let mut left = vec![];
        for g in self.facts.groups() {
            if let Some(&[files, selected, tests]) = self.outside.get(&g.name.to_string()) {
                let mut item = object! {"name"=>&g.name,"at"=>&g.at,"files"=>files,"selected"=>selected,"add"=>format!("--group {}",g.name)};
                if tests > 0 {
                    set(&mut item, "tests", tests)
                }
                left.push(item)
            }
        }
        let mut scope = object! {"groups"=>self.groups,"leftOut"=>left};
        if self.narrowed > 0 {
            set(&mut scope, "narrowed", self.narrowed)
        }
        if !self.failures.is_empty() {
            set(&mut scope, "leftOutFailures", self.failures)
        }
        if self.listed > 0 && self.inside == 0 {
            set(&mut scope, "noTestFilesInScope", true)
        }
        scope
    }
}
fn stem(p: &str) -> &str {
    let name = Path::new(p)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or_default();
    name.strip_suffix(".test")
        .or_else(|| name.strip_suffix(".spec"))
        .unwrap_or(name)
}
pub(super) fn affected(
    r: &mut Runner,
    inv: &Inventory,
    scope: &Scope,
    narrow: bool,
) -> Result<(HashSet<TestFileRef>, HashSet<TestFileRef>), String> {
    let mut all = HashSet::new();
    let mut keep = HashSet::new();
    let tier = r.policy["runner"]["tierSize"].as_i64().unwrap_or(1) as usize;
    if inv.changed.is_empty() {
        return Ok((all, keep));
    }
    let batches = if narrow {
        inv.changed.chunks(1)
    } else {
        inv.changed.chunks(inv.changed.len())
    };
    for batch in batches {
        let reached = r
            .host
            .affected(batch, r.end.saturating_duration_since(Instant::now()))
            .and_then(|p| p.wait())
            .map_err(|e| e.to_string())?;
        let mut direct = reached.direct;
        let transitive = reached.transitive;
        all.extend(direct.iter().chain(&transitive).cloned());
        if !narrow || r.files.iter().any(|f| f.path == batch[0]) {
            continue;
        }
        let mut per_group = HashMap::<String, usize>::new();
        let namesakes = direct
            .iter()
            .chain(&transitive)
            .filter(|f| stem(&f.path) == stem(&batch[0]))
            .cloned()
            .collect::<Vec<_>>();
        if namesakes.is_empty() {
            keep.extend(direct);
            continue;
        }
        keep.extend(namesakes);
        direct.sort_by(|x, y| x.path.cmp(&y.path));
        for f in direct {
            let n = per_group.entry(scope.group(&f)).or_default();
            if !keep.contains(&f) && *n < tier {
                keep.insert(f);
                *n += 1
            }
        }
    }
    Ok((all, keep))
}
