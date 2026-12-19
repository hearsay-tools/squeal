//! Selection uses the merge base's group ownership and inputs, but the live runner's
//! project listing and import closures. Explicit --test always opts a file in.
use super::{
    Args, cache, deadline,
    inventory::Inventory,
    list,
    runner::{self, Evidence, Runner},
    set, strings, text,
};
use squeal_ci::parts::NamedPart;
use squeal_json::{Object, Value, object};
use squeal_policy::facts::PolicyFacts;
use squeal_store::repos::TestFileRef;
use std::{
    collections::{HashMap, HashSet},
    path::Path,
    time::Instant,
};

pub struct File {
    pub runner: &'static str,
    pub path: String,
    pub loads: Option<Vec<String>>,
    pub ev: Evidence,
    pub left: bool,
    pub rerun: Option<&'static str>,
    pub ms: i64,
}
impl File {
    pub fn failed(&self) -> Vec<String> {
        let mut out = self
            .ev
            .failures
            .iter()
            .map(|f| text(&f["test"]).to_owned())
            .collect::<Vec<_>>();
        out.sort();
        out
    }
}
pub struct Collection {
    pub files: Vec<File>,
    pub scope: Value,
    pub timed_out: bool,
    pub closures: Vec<Value>,
    pub prepares: Vec<Value>,
}
struct Scope {
    facts: PolicyFacts,
    groups: Vec<Value>,
    outside: HashMap<String, [i64; 3]>,
    listed: i64,
    inside: i64,
    narrowed: i64,
    failures: Vec<Value>,
}
impl Scope {
    fn new(root: &Path, inv: &Inventory, a: &Args) -> Result<Self, String> {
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
    fn group(&self, f: &TestFileRef) -> String {
        self.facts
            .group_of(&f.project, &f.path.encode_utf16().collect::<Vec<_>>())
            .name
            .to_string()
    }
    fn admit(&mut self, group: &str, chosen: bool, explicit: bool) -> bool {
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
    fn report(self) -> Value {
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
fn affected(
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
impl Collection {
    pub fn gather(
        root: &Path,
        inv: &Inventory,
        a: &Args,
        parts: &[NamedPart],
    ) -> Result<Self, String> {
        let mut scope = Scope::new(root, inv, a)?;
        let end = deadline(a.seconds);
        let runners = runner::open(
            root,
            &std::env::vars_os().collect(),
            end,
            Some(inv.policy["coverageChildren"].as_bool().unwrap_or(false)),
        )?;
        let unknown = a
            .tests
            .iter()
            .filter(|p| {
                !runners
                    .iter()
                    .any(|r| r.files.iter().any(|f| &f.path == *p))
            })
            .cloned()
            .collect::<Vec<_>>();
        if !unknown.is_empty() {
            return Err(format!(
                "--test {}: no Vitest or node:test project lists {} as a test file",
                unknown.join(", "),
                if unknown.len() == 1 { "it" } else { "them" }
            ));
        }
        let mut out = Self {
            files: vec![],
            scope: Value::Null,
            timed_out: false,
            closures: vec![],
            prepares: vec![],
        };
        for mut r in runners {
            let (all, keep) = affected(&mut r, inv, &scope, a.narrow)?;
            let mut selected = vec![];
            let inputs = inv.loaded.policy.get("inputs").unwrap();
            for f in &r.files {
                let explicit = a.tests.contains(&f.path);
                let named = explicit || inv.changed.contains(&f.path);
                let group = scope.group(f);
                let observed = cache::observed(root, f).unwrap_or_default();
                let declared = cache::declared(inputs, &f.path);
                let chosen = named
                    || all.contains(f)
                    || inv
                        .changed
                        .iter()
                        .any(|p| observed.contains(p) || declared.iter().any(|m| m.matches(p)));
                let mut left = !scope.admit(&group, chosen, explicit);
                if !chosen {
                    continue;
                }
                if !left && a.narrow && !named && !keep.contains(f) {
                    left = true;
                    scope.narrowed += 1
                }
                selected.push((f.clone(), left, group));
            }
            selected.sort_by(|a, b| a.0.path.cmp(&b.0.path));
            if r.name == "node-test" {
                out.closure_gaps(&r, &selected)
            }
            let mut prepared = None;
            for (file, left, group) in selected {
                let c = r.closure(&file);
                let loads = c.as_ref().map(|c| c.paths.clone());
                let mut rerun = None;
                let mut ms = 0;
                let prior = c.as_ref().and_then(|c| {
                    let part = (!left && inv.policy["coverageChildren"].is_null())
                        .then(|| cache::part(&r, c, parts, &inv.changed))
                        .flatten();
                    part.or_else(|| r.stored(root, c, true))
                });
                let ev = if left {
                    prior.unwrap_or_else(|| Evidence::unknown("left-out"))
                } else if let Some(ev) = prior {
                    if a.rerun && ev.from == Some("store") && ev.end == "fail" {
                        let started = Instant::now();
                        let second = r.run(&file, true);
                        ms = started.elapsed().as_millis() as i64;
                        rerun = Some(match second.end {
                            "pass" => "passed",
                            "fail" => "failed",
                            _ => "not-finished",
                        });
                        if second.done() { second } else { ev }
                    } else {
                        ev
                    }
                } else {
                    let ready = *prepared.get_or_insert_with(|| {
                        r.prepare(&file.project, Some(&inv.loaded.policy), &mut out.prepares)
                    });
                    if ready {
                        let started = Instant::now();
                        let answer = r.run(&file, true);
                        ms = started.elapsed().as_millis() as i64;
                        answer
                    } else {
                        if let Some(last) = out.prepares.last_mut() {
                            let mut paths = strings(&last["notRun"]);
                            paths.push(file.path.clone());
                            set(last, "notRun", paths)
                        }
                        Evidence::unknown("not-prepared")
                    }
                };
                if !left && (ev.end == "timeout" || ev.why.as_deref() == Some("not run (budget)")) {
                    out.timed_out = true
                }
                let row = File {
                    runner: r.name,
                    path: file.path,
                    loads,
                    ev,
                    left,
                    rerun,
                    ms,
                };
                if left && !row.ev.failures.is_empty() {
                    scope.failures.push(object!{"runner"=>r.name,"path"=>&row.path,"group"=>group,"tests"=>row.failed()})
                }
                out.files.push(row);
            }
            r.close();
        }
        out.scope = scope.report();
        Ok(out)
    }
    fn closure_gaps(&mut self, r: &Runner, selected: &[(TestFileRef, bool, String)]) {
        let Some(f) = r.files.first() else { return };
        let Some(p) = list(&r.policy["nodeTest"])
            .iter()
            .find(|p| p["name"] == f.project.as_str())
        else {
            return;
        };
        let argv = strings(&p["args"]);
        let tests = r.files.iter().map(|f| f.path.as_str()).collect::<Vec<_>>();
        let Ok(graph) = squeal_graph::js::Graph::new(
            &r.root,
            r.root.join(text(&p["cwd"])),
            &argv.iter().map(String::as_str).collect::<Vec<_>>(),
            &tests,
        ) else {
            return;
        };
        let files=graph.incomplete_closures().into_iter().map(|(path,reasons)|object!{"path"=>&path,"reasons"=>reasons,"selected"=>selected.iter().any(|(f,l,_)|!l&&f.path==path)}).collect::<Vec<_>>();
        if !files.is_empty() {
            self.closures
                .push(object! {"runner"=>r.name,"project"=>&f.project,"files"=>files})
        }
    }
    pub fn runs(&self) -> Vec<Value> {
        let mut out = vec![];
        for runner in ["vitest", "node-test"] {
            let files = self
                .files
                .iter()
                .filter(|f| !f.left && f.runner == runner)
                .collect::<Vec<_>>();
            if files.is_empty() {
                continue;
            }
            let paths = |include: fn(&File) -> bool| {
                squeal_keys::js::sorted_unique(files.iter().filter(|f| include(f)).map(|f| &f.path))
            };
            let mut row = object! {"runner"=>runner,"selected"=>paths(|_|true),"completed"=>paths(|f|f.ev.done()),"notFinished"=>paths(|f|!f.ev.done()&&!matches!(f.ev.why.as_deref(),Some("not-prepared"|"in-container")))};
            let not_started = paths(|f| f.ev.why.as_deref() == Some("not run (budget)"));
            if !not_started.is_empty() {
                set(&mut row, "notStarted", not_started)
            }
            set(
                &mut row,
                "failed",
                files
                    .iter()
                    .filter(|f| !f.ev.failures.is_empty())
                    .map(|f| object! {"path"=>&f.path,"tests"=>f.failed()})
                    .collect::<Vec<_>>(),
            );
            if files
                .iter()
                .any(|f| matches!(f.ev.from, Some("parts" | "store")))
            {
                set(
                    &mut row,
                    "from",
                    files
                        .iter()
                        .map(|f| (&f.path, f.ev.from.unwrap_or("run")))
                        .collect::<Object>(),
                )
            }
            if runner == "node-test" && !self.prepares.is_empty() {
                set(&mut row, "prepare", &self.prepares)
            }
            let reruns = files
                .iter()
                .filter_map(|f| {
                    f.rerun
                        .map(|outcome| (&f.path, object! {"outcome"=>outcome}))
                })
                .collect::<Object>();
            if !reruns.is_empty() {
                set(&mut row, "storedRerun", reruns)
            }
            let duration = files
                .iter()
                .any(|f| f.ms > 0)
                .then(|| files.iter().map(|f| f.ms).sum::<i64>());
            set(&mut row, "durationMs", duration);
            out.push(row);
        }
        out
    }
}
