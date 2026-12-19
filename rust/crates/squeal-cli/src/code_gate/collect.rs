//! Selection uses the merge base's group ownership and inputs, but the live runner's
//! project listing and import closures. Explicit --test always opts a file in.
use super::scope::{Scope, affected};
use super::{
    Args, cache, deadline,
    inventory::Inventory,
    list,
    runner::{self, Evidence, Runner},
    set, strings, text,
};
use squeal_ci::parts::NamedPart;
use squeal_json::{Object, Value, object};
use squeal_store::repos::TestFileRef;
use std::{path::Path, time::Instant};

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
    containers: Vec<Value>,
    refused: Object,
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
            containers: vec![],
            refused: Object::default(),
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
            if let Some(target) = &r.target
                && let Some((file, _, _)) = selected.iter().find(|(_, left, _)| !*left)
            {
                let paths = selected
                    .iter()
                    .filter(|(_, left, _)| !*left)
                    .map(|(f, _, _)| &f.path)
                    .collect::<Vec<_>>();
                out.containers
                    .push(object! {"project"=>&file.project,"target"=>target,"notRun"=>paths});
            }
            for (file, left, group) in selected {
                let c = r.closure(&file);
                let loads = c.as_ref().map(|c| c.paths.clone());
                let mut rerun = None;
                let mut ms = 0;
                let part = if left {
                    None
                } else {
                    super::parts::part(&r, &file, c.as_ref(), parts, &inv.changed, &mut out.refused)
                };
                let mut prior = part.or_else(|| r.stored(root, c.as_ref()?, true));
                let retry = a.rerun
                    && prior
                        .as_ref()
                        .is_some_and(|ev| ev.from == Some("store") && ev.end == "fail");
                let ev = if left {
                    prior.unwrap_or_else(|| Evidence::unknown("left-out"))
                } else if !retry && let Some(ev) = prior.take() {
                    ev
                } else {
                    let answer =
                        if r.prepare(&file.project, Some(&inv.loaded.policy), &mut out.prepares) {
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
                        };
                    if let Some(previous) = prior {
                        rerun = Some(match answer.end {
                            "pass" => "passed",
                            "fail" => "failed",
                            _ => "not-finished",
                        });
                        if answer.done() { answer } else { previous }
                    } else {
                        answer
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
            if runner == "vitest" && !self.refused.is_empty() {
                set(&mut row, "refused", self.refused.clone());
            }
            if runner == "node-test" && !self.containers.is_empty() {
                set(&mut row, "inContainer", &self.containers);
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
