//! Group ownership and narrowed file selection come from the committed policy.
use super::{Args, history::History, inventory::Inventory, runner::Runner, set, strings};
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

// 011 C4: marked sibling, __tests__, mirrored src tree, else a unique name.
fn namesakes<'a>(source: &str, listed: &'a [TestFileRef]) -> HashSet<&'a str> {
    fn script(path: &str) -> Option<&str> {
        let (stem, ext) = path.rsplit('/').next()?.rsplit_once('.')?;
        matches!(
            ext,
            "ts" | "tsx" | "mts" | "cts" | "js" | "jsx" | "mjs" | "cjs"
        )
        .then_some(stem)
    }
    let Some(stem) = script(source).filter(|s| *s != "index") else {
        return HashSet::new();
    };
    let dir = Path::new(source).parent().unwrap();
    let mut dirs = vec![dir.to_owned(), dir.join("__tests__")];
    if let Some(src) = dir.ancestors().filter(|p| p.ends_with("src")).last() {
        for tree in ["test", "tests"] {
            dirs.push(
                src.with_file_name(tree)
                    .join(dir.strip_prefix(src).unwrap()),
            );
        }
    }
    let mut own = listed
        .iter()
        .filter_map(|f| {
            let name = script(&f.path)?;
            let tested = name
                .strip_suffix(".test")
                .or_else(|| name.strip_suffix(".spec"))
                .or_else(|| (f.path.rsplit('/').nth(1) == Some("__tests__")).then_some(name));
            (tested == Some(stem)).then_some(f.path.as_str())
        })
        .collect::<HashSet<_>>();
    if own.len() > 1 {
        own.retain(|p| dirs.iter().any(|d| Path::new(p).parent() == Some(d)));
    }
    own
}

type Files = HashSet<TestFileRef>;
pub(super) fn affected(
    r: &mut Runner,
    inv: &Inventory,
    scope: &Scope,
    narrow: bool,
    history: &History,
) -> Result<(Files, Files), String> {
    let mut all = Files::new();
    let mut keep = Files::new();
    if inv.changed.is_empty() {
        return Ok((all, keep));
    }
    let mut affected = |paths: &[String]| {
        r.host
            .affected(paths, r.end.saturating_duration_since(Instant::now()))
            .and_then(|p| super::cancel::wait(p, None))
            .map_err(|e| e.to_string())
    };
    let selected = affected(&inv.changed)?;
    all.extend(selected.direct);
    all.extend(selected.transitive);
    if !narrow {
        return Ok((all, keep));
    }
    let tier = r.policy["runner"]["tierSize"].as_i64().unwrap_or(1) as usize;
    for source in &inv.changed {
        if r.files.iter().any(|f| f.path == *source) {
            continue;
        }
        let reached = affected(std::slice::from_ref(source))?;
        let direct = reached.direct.into_iter().collect::<Files>();
        let mut importers = direct.clone();
        importers.extend(history.direct.get(source).into_iter().flatten().cloned());
        let mut readers = reached.transitive.into_iter().collect::<Files>();
        readers.extend(history.reads.get(source).into_iter().flatten().cloned());
        let own = namesakes(source, &r.files);
        let mut groups = HashMap::<_, Vec<_>>::new();
        for f in importers.union(&readers) {
            all.insert(f.clone());
            groups.entry(scope.group(f)).or_default().push(f);
        }
        // Each source and group receives its own tier, even if another source
        // already kept one of these files. The fallback spends no tier slots.
        for mut files in groups.into_values() {
            let namesake = files.iter().any(|f| own.contains(f.path.as_str()));
            files.retain(|&f| {
                let primary = if namesake {
                    own.contains(f.path.as_str())
                } else {
                    direct.contains(f)
                };
                if primary {
                    keep.insert(f.clone());
                }
                !primary
            });
            let seconds =
                |f: &TestFileRef| history.seconds.get(f).copied().unwrap_or(f64::INFINITY);
            files.sort_by(|a, b| {
                importers
                    .contains(*b)
                    .cmp(&importers.contains(*a))
                    .then_with(|| seconds(a).total_cmp(&seconds(b)))
                    .then_with(|| squeal_keys::js::compare_utf16(&a.project, &b.project))
                    .then_with(|| squeal_keys::js::compare_utf16(&a.path, &b.path))
            });
            keep.extend(files.into_iter().take(tier).cloned());
        }
    }
    Ok((all, keep))
}
