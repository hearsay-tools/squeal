use super::*;
use squeal_keys::js::compare_utf16;
use std::collections::HashSet;

pub(super) fn files(n: usize) -> String {
    format!("{n} test file{}", if n == 1 { "" } else { "s" })
}
pub(super) fn absolute(path: &str) -> bool {
    path.starts_with(['/', '\\'])
        || path.as_bytes().get(1) == Some(&b':')
        || path.split('/').any(|p| p == "..")
}
fn unsafe_file(f: &Value, results: &[Value]) -> bool {
    absolute(text(&f["path"]))
        || strings(&f["closure"]["paths"]).iter().any(|p| absolute(p))
        || entries(&f["observed"]).any(|(_, v)| strings(v).iter().any(|p| absolute(p)))
        || results
            .iter()
            .any(|r| absolute(text(&r["location"]["path"])))
}
impl Job<'_> {
    pub(super) fn carry(
        &mut self,
        tree: &select::CarryTree,
        a: &ExportArgs,
        cwd: &Path,
        plan: &Value,
    ) -> Vec<String> {
        let mut lines = vec![];
        if a.carry.is_empty() {
            return lines;
        }
        let ran: HashSet<_> = self
            .parts
            .iter()
            .flat_map(|n| items(&n.part["testFiles"]))
            .map(|f| id(f).1)
            .collect();
        let mut taken = HashSet::new();
        let (mut changed, mut environment) = (0, 0);
        let mut missing = 0;
        let mut discovery = None;
        for spec in &a.carry {
            let (b, verified) = match tree.candidates(self.root, cwd, spec) {
                Ok(v) => v,
                Err(e) => {
                    lines.push(format!("--carry {spec}: {e}; carried nothing from it"));
                    continue;
                }
            };
            if discovery.is_none() {
                discovery = b.get("projectDiscovery").cloned();
            }
            for f in items(&b["testFiles"]) {
                let (project, path) = id(f);
                let key = (project.to_owned(), path.to_owned());
                if ran.contains(path)
                    || taken.contains(&key)
                    || (!plan.is_null()
                        && !items(&plan["projects"]).iter().any(|p| {
                            p["project"] == project
                                && p["full"].as_bool() == Some(false)
                                && items(&p["kept"]).iter().any(|s| *s == path)
                        }))
                {
                    continue;
                }
                let here = self.envs.iter().find(|e| e["project"] == project);
                let Some(earlier) = items(&b["environments"]).iter().find(|e| {
                    e["project"] == project
                        && here.is_none_or(|h| h["hash"] == e["hash"])
                        && crate::versions::current(&e["descriptor"])
                }) else {
                    environment += 1;
                    continue;
                };
                if crate::versions::missing_listings(&b, &earlier["descriptor"]) {
                    missing += 1;
                    continue;
                }
                if !verified.contains(&key) {
                    changed += 1;
                    continue;
                }
                let results = items(&b["results"])
                    .iter()
                    .filter(|r| r["project"] == project && r["testPath"] == path)
                    .cloned()
                    .collect::<Vec<_>>();
                if unsafe_file(f, &results) {
                    continue;
                }
                if here.is_none() {
                    self.envs.push(earlier.clone());
                    if let Some(s) = items(&b["observedStartup"])
                        .iter()
                        .find(|s| s["project"] == project)
                    {
                        self.startup.push(s.clone());
                    }
                }
                taken.insert(key);
                self.out.rows.push((f.clone(), results));
            }
        }
        if missing > 0 {
            lines.push(format!(
                "not carried: {} from a beta that omitted the folders import.meta.glob reads",
                files(missing)
            ));
        }
        if changed > 0 {
            lines.push(format!(
                "not carried: {} whose inputs changed",
                files(changed)
            ));
        }
        if environment > 0 {
            lines.push(format!(
                "not carried: {} keyed in another environment",
                files(environment)
            ));
        }
        if !taken.is_empty() && self.out.discovery.is_none() {
            self.out.discovery = discovery;
        }
        lines.push(format!("carried {} from --carry", files(taken.len())));
        lines
    }
    pub(super) fn bundle_of(&mut self, h: Object) -> Value {
        let mut rows = std::mem::take(&mut self.out.rows);
        let project = |a: &Value, b: &Value| compare_utf16(id(a).0, id(b).0);
        rows.sort_by(|(a, _), (b, _)| project(a, b).then_with(|| compare_utf16(id(a).1, id(b).1)));
        let mut files = vec![];
        let mut results = vec![];
        for (f, rs) in rows {
            files.push(f);
            results.extend(rs);
        }
        let projects = files.iter().map(|f| id(f).0).collect::<HashSet<_>>();
        for list in [&mut self.envs, &mut self.startup] {
            list.retain(|e| projects.contains(id(e).0));
            list.sort_by(project);
        }
        let mut o = Object::new();
        o.insert("format", "squeal-results/1");
        o.insert("header", h);
        o.insert("environments", std::mem::take(&mut self.envs));
        o.insert("testFiles", files);
        o.insert("observedStartup", std::mem::take(&mut self.startup));
        o.insert("results", results);
        if let Some(d) = self.out.discovery.take() {
            o.insert("projectDiscovery", d);
        }
        o.into()
    }
}
