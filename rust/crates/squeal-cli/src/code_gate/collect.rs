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
    pub(super) containers: Vec<Value>,
    pub(super) refused: Object,
    pub(super) estimates: std::collections::HashMap<&'static str, Value>,
    pub(super) logs: super::logs::Logs,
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
        )
        .map_err(super::Stop::message)?;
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
            estimates: Default::default(),
            logs: Default::default(),
        };
        let mut groups = std::collections::BTreeMap::new();
        let retry = |ev: &Evidence| a.rerun && ev.from == Some("store") && ev.end == "fail";
        let mut plans = Vec::new();
        let mut estimates = super::estimate::Estimates::default();
        for (index, mut r) in runners.into_iter().enumerate() {
            let narrow = a.narrow && !r.container;
            let history = super::history::History::load(&r, narrow);
            let (all, keep) = affected(&mut r, inv, &scope, narrow, &history)?;
            let mut selected = vec![];
            let inputs = inv.loaded.policy.get("inputs").unwrap();
            for f in &r.files {
                let explicit = a.tests.contains(&f.path);
                let named = explicit || inv.changed.contains(&f.path);
                let group = scope.group(f);
                let declared = cache::declared(inputs, &f.path);
                let chosen = named
                    || all.contains(f)
                    || inv
                        .changed
                        .iter()
                        .any(|p| declared.iter().any(|m| m.matches(p)));
                let mut left = !scope.admit(&group, chosen, explicit);
                if !chosen {
                    continue;
                }
                if !left && narrow && !named && !keep.contains(f) {
                    left = true;
                    scope.narrowed += 1
                }
                if !left && r.name == "node-test" {
                    *groups.entry(group.clone()).or_insert(0usize) += 1;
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
            let mut work = vec![];
            for (file, left, group) in selected {
                let c = r.closure(&file).ok();
                let loads = c.as_ref().map(|c| c.own_paths());
                let part = if left {
                    None
                } else {
                    super::parts::part(&r, &file, c.as_ref(), parts, &inv.changed, &mut out.refused)
                };
                let prior = part.or_else(|| r.stored(root, c.as_ref()?, true));
                r.prepare_count += usize::from(!left && prior.as_ref().is_none_or(retry));
                if !left && prior.is_none() && !r.container {
                    estimates.add(
                        &r,
                        index,
                        &file.project,
                        history.seconds.get(&file).copied(),
                    );
                }
                work.push((file, left, group, loads, prior));
            }
            plans.push((r, work));
        }
        out.estimates = estimates.finish();
        // Selection is final. Tell the caller before any prepare command writes.
        if plans.iter().all(|(_, work)| work.is_empty()) && !out.closures.is_empty() {
            for (runner, name) in [("vitest", "Vitest"), ("node-test", "node:test")] {
                if plans.iter().any(|(r, _)| r.name == runner) {
                    eprintln!("squeal code: {name}: no test file to run");
                }
            }
            let excluded = super::inventory::matcher(&inv.policy["coverageExclude"])?;
            for f in &inv.counted {
                if !excluded.matches(&f.path) {
                    let functions = super::report::plural(f.changed.len(), "changed function");
                    eprintln!(
                        "squeal code: no test Squeal runs loads {}: no Vitest or node:test project lists it, and no listed test file imports it. Its {functions} will read incomplete (no-loader). To measure it, give it to a runner (a nodeTest entry, with prepare when it needs a build); to skip its coverage, name it in coverage.exclude at the base.",
                        f.path
                    );
                }
            }
        }
        let n = groups.values().sum::<usize>();
        if let Some(estimate) = out.estimates.get("node-test")
            && estimate["known"] == 0
            && estimate["files"] == n as i64
        {
            let names = groups
                .iter()
                .map(|(name, n)| format!("{name} {n}"))
                .collect::<Vec<_>>()
                .join(", ");
            let files = super::report::plural(n, "test file");
            eprintln!("squeal code: node:test: {files} to run ({names})");
            eprintln!(
                "squeal code: node:test: {files} to run here, up to {} at once; no stored duration, so the time is unknown",
                squeal_json::to_string(&estimate["width"])
            );
        }
        for gap in &out.closures {
            super::report::closure_line(gap);
        }
        for (mut r, work) in plans {
            for (file, left, group, loads, mut prior) in work {
                if super::cancel::interrupted() {
                    return Err("interrupted".into());
                }
                let mut rerun = None;
                let mut ms = 0;
                let retry = prior.as_ref().is_some_and(retry);
                let ev = if left {
                    prior.unwrap_or_else(|| Evidence::unknown("left-out"))
                } else if !retry && let Some(ev) = prior.take() {
                    ev
                } else {
                    let answer =
                        if r.prepare(&file.project, Some(&inv.loaded.policy), &mut out.prepares) {
                            let started = Instant::now();
                            let answer = r.run(&file, true);
                            if super::cancel::interrupted() {
                                return Err("interrupted".into());
                            }
                            ms = started.elapsed().as_millis() as i64;
                            out.logs.retain(root, r.name, &file.path, &answer);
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
                if !left && (ev.end == "timeout" || ev.waiting) {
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
            out.timed_out |= r.prepare_budget;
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
}
