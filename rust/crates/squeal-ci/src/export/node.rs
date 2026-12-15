//! Match processes first; only unique owners with a complete shard set may supply evidence.
use super::*;
use crate::endpoints::{here, object_format};
use squeal_keys::{
    environment::{KEY_FORMAT_VERSION, config_field_hash},
    js::sorted_unique,
};
use squeal_store::repos::TestFileRef;
use squeal_wire::runner::Environment;
use std::collections::HashSet;
struct Entry {
    name: String,
    cwd: String,
    flags: Vec<String>,
    files: HashSet<String>,
}
#[derive(Default)]
pub(super) struct Owners {
    entries: Vec<Entry>,
    pub names: HashSet<String>,
    assigned: HashMap<String, Vec<(usize, Value)>>,
    shards: HashMap<String, Vec<usize>>,
}
pub(super) struct Owned {
    pub startup: Vec<String>,
    pub patterns: Value,
    pub work: Vec<(usize, Value)>,
}
fn flags(args: Vec<String>) -> Vec<String> {
    let mut args = args.into_iter();
    let mut out = vec![];
    while let Some(arg) = args.next() {
        match arg.split('=').next().unwrap_or_default() {
            "--test" | "--enable-source-maps" => {}
            "--test-reporter"
            | "--test-reporter-destination"
            | "--test-shard"
            | "--test-concurrency" => {
                if !arg.contains('=') {
                    args.next();
                }
            }
            _ => out.push(arg),
        }
    }
    out
}
impl Owners {
    pub fn add(&mut self, entry: &Value, env: &Environment, files: &[TestFileRef]) {
        let name = env.runner.project.clone();
        let cwd = env.root.clone().unwrap_or_default();
        let raw = entry["env"]["NODE_OPTIONS"]
            .as_str()
            .map(String::from)
            .or_else(|| std::env::var("NODE_OPTIONS").ok())
            .unwrap_or_default();
        let mut flags = flags(raw.split_whitespace().map(String::from).collect());
        flags.extend(strings(&entry["argv"]));
        let files = files
            .iter()
            .filter(|f| f.project == name)
            .map(|f| f.path.clone())
            .collect();
        self.entries.push(Entry {
            name,
            cwd,
            flags,
            files,
        });
    }
}
fn reason(h: &Value, head: &Value) -> Option<String> {
    let n = &h["nodeTest"];
    if n.is_null() {
        return Some("a node:test part without its nodeTest header".into());
    }
    if n["nodeOptions"].as_array().is_none() {
        return Some("a node:test part that does not say what NODE_OPTIONS its process had".into());
    }
    if h["keyFormat"] != KEY_FORMAT_VERSION {
        return Some(format!(
            "made with key format {}; this Squeal keys with {KEY_FORMAT_VERSION}",
            to_string(&h["keyFormat"])
        ));
    }
    if h["end"] != "completed" {
        return Some(format!("a run that did not complete ({})", text(&h["end"])));
    }
    if h["commit"].is_null() || h["commit"] != *head {
        return Some(format!(
            "of commit {}, and this checkout is at {}",
            h["commit"].as_str().unwrap_or("none"),
            head.as_str().unwrap_or("no commit")
        ));
    }
    None
}
impl Job<'_> {
    pub(super) fn assign_node(&mut self) {
        let mut left = 0;
        let mut unlisted = vec![];
        let mut shared = vec![];
        let owners = &mut self.owners;
        for (i, p) in self.parts.iter().enumerate().filter(|(_, p)| is_node(p)) {
            let h = &p.part["header"];
            let n = &h["nodeTest"];
            let list = items(&p.part["testFiles"]);
            let args = flags([strings(&n["nodeOptions"]), strings(&n["execArgv"])].concat());
            let matched = owners
                .entries
                .iter()
                .filter(|e| e.cwd == text(&n["cwd"]) && e.flags == args)
                .collect::<Vec<_>>();
            if let Some(msg) = n["noFiles"].as_str() {
                self.out.node_lines.push(format!("{}: {msg}", p.file));
            }
            if let Some(why) = reason(h, &self.head).or_else(|| {
                matched.is_empty().then(|| {
                    let cwd = text(&n["cwd"]);
                    format!(
                        "no nodeTest entry here runs in {} with flags {}{}",
                        if cwd.is_empty() { "the root" } else { cwd },
                        to_string(&args.into()),
                        if items(&n["nodeOptions"]).is_empty() {
                            ""
                        } else {
                            ", NODE_OPTIONS first"
                        }
                    )
                })
            }) {
                left += list.len();
                if n.get("noFiles").is_none() {
                    self.out.node_lines.push(format!(
                        "{}: {why}: left out{}",
                        p.file,
                        if list.is_empty() {
                            String::new()
                        } else {
                            format!(" ({})", bundle::files(list.len()))
                        }
                    ));
                }
                continue;
            }
            for e in &matched {
                if (list.is_empty() && h["shard"]["count"].as_i64().unwrap_or_default() > 1)
                    || list.iter().any(|f| e.files.contains(id(f).1))
                {
                    owners.shards.entry(e.name.clone()).or_default().push(i);
                }
            }
            for f in list {
                let path = id(f).1;
                let names = matched
                    .iter()
                    .filter(|e| e.files.contains(path))
                    .map(|e| e.name.as_str())
                    .collect::<Vec<_>>();
                match names.as_slice() {
                    [] => unlisted.push(path.to_owned()),
                    [name] => {
                        let mut f = f.clone();
                        if let Value::Object(ref mut o) = f {
                            o.insert("project", *name);
                        }
                        owners.names.insert(name.to_string());
                        owners
                            .assigned
                            .entry(name.to_string())
                            .or_default()
                            .push((i, f));
                    }
                    _ => shared.push(format!("{path} ({})", names.join(", "))),
                }
            }
        }
        for (mut list, why) in [
            (unlisted, "no nodeTest entry here lists"),
            (shared, "two nodeTest entries here list"),
        ] {
            if list.is_empty() {
                continue;
            }
            left += list.len();
            list.sort();
            let more = if list.len() > 3 {
                format!(" and {} more", list.len() - 3)
            } else {
                String::new()
            };
            self.out.node_lines.push(format!(
                "{why} {}{more}: left out",
                list[..list.len().min(3)].join(", ")
            ));
        }
        self.out.counts.insert("nodeTestLeftOut", left as i64);
    }
    pub(super) fn node_files(
        &mut self,
        entry: &Value,
        env: &Environment,
        config: &Value,
        listed: &HashSet<&str>,
    ) -> Result<Owned, String> {
        let name = &env.runner.project;
        let project = format!("project {}", squeal_json::quote(name));
        let mut work = self.owners.assigned.remove(name).unwrap_or_default();
        let mut startup = vec![];
        let parts = self
            .owners
            .shards
            .get(name)
            .into_iter()
            .flatten()
            .map(|&i| &self.parts[i])
            .collect::<Vec<_>>();
        let format = object_format(self.root)?;
        let why = (|| -> Result<(), String> {
            check::sequence(&parts)?;
            let mut seen = HashSet::new();
            for (_, f) in &work {
                if !seen.insert(id(f).1) || !listed.contains(id(f).1) {
                    return Err(format!("{project}: ambiguous test file {}", id(f).1));
                }
            }
            for p in parts {
                let n = &p.part["header"]["nodeTest"];
                let version = &env.runner.runner_version;
                if n["version"] != version.as_str() {
                    return Err(format!(
                        "node:test ran on Node {}; {project} runs {version} here",
                        text(&n["version"])
                    ));
                }
                if n["nodeBuild"] != config["nodeBuild"] || config["nodeBuild"].is_null() {
                    return Err(format!(
                        "node:test ran on another build of Node {version} than {project} runs here"
                    ));
                }
                for (k, v) in entries(&entry["env"]) {
                    if n["env"][k] != config_field_hash(v).as_str() {
                        return Err(format!(
                            "node:test ran with another value of {k} than {project} sets"
                        ));
                    }
                }
                for k in strings(&self.policy["env"]["allowlist"]) {
                    if entry["env"].get(&k).is_none() {
                        let expected = std::env::var(&k).ok().map(|s| config_field_hash(&s.into()));
                        if n["env"].get(&k) != Some(&expected.into()) {
                            return Err(format!(
                                "node:test of {project} ran with another value of {k} than this job's environment"
                            ));
                        }
                    }
                }
                for path in strings(&n["preloads"]) {
                    if p.part["evidence"].get(&path)
                        != Some(&here(self.root, &path, format)?.0.into())
                    {
                        return Err(format!(
                            "{project}: its node:test processes loaded {path} before their test files, and {} holds no evidence of its content here",
                            p.file
                        ));
                    }
                    startup.push(path);
                }
            }
            Ok(())
        })();
        if let Err(why) = why {
            self.out
                .node_lines
                .push(format!("{why}: left out ({})", bundle::files(work.len())));
            *self.out.counts.entry("nodeTestLeftOut").or_default() += work.len() as i64;
            work.clear();
            startup.clear();
        }
        let mut patterns = Object::new();
        if let Some(cwd) = env.root.as_ref().filter(|s| !s.is_empty()) {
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
        Ok(Owned {
            startup: sorted_unique(startup),
            patterns: patterns.into(),
            work,
        })
    }
}
