//! One isolated AST walk per project. Inputs and outputs are worktree-relative
//! so that a bind mount at a different path cannot change graph membership.
use super::*;
use squeal_hosts::{
    process::command::HostOutcome,
    pytest::{
        Project, Slot,
        enumerate::list_test_files,
        environment::{self, find_config},
    },
};
use squeal_json::{array, parse, to_string};
use std::{ffi::OsStr, fs, io::Read};

pub(super) struct Graph {
    files: Vec<String>,
    paths: Vec<Vec<String>>,
    incomplete: HashMap<TestFileRef, Gap>,
    pub plugins: Vec<String>,
    pub computed_plugins: bool,
    pub image: Value,
}
impl Graph {
    pub fn discovery(self, producer: Producer, runner: RunnerEnvironment) -> Discovery {
        let mut d = Discovery::new(producer, runner, self.files);
        d.incomplete = self.incomplete;
        let shared = Shared::default();
        for (c, paths) in d.closures.iter_mut().zip(self.paths) {
            c.paths = shared.names(paths.iter().map(String::as_str));
        }
        d
    }
    /// As in stable, name at most three incomplete walks, in listing order.
    pub fn note(&self, project: &str, previous: Option<&Packed>) -> Option<String> {
        if !self.computed_plugins || previous.is_some_and(|p| p.incomplete == self.incomplete) {
            return None;
        }
        let count = self.incomplete.len();
        let named = self
            .files
            .iter()
            .filter_map(|path| {
                let Gap::Learned(reason) = self.incomplete.get(&TestFileRef::new(project, path))?
                else {
                    return None;
                };
                Some(format!("{path} ({reason})"))
            })
            .take(3)
            .collect::<Vec<_>>();
        let more = if count > 3 { ", ..." } else { "" };
        Some(format!(
            "pytest project {project:?}: {count} test file(s) with an incomplete static closure, keyed by what their runs import: {}{more}",
            named.join(", ")
        ))
    }
    pub fn pack(&self) -> Packed {
        let mut packed = Packed {
            files: self.files.clone(),
            incomplete: self.incomplete.clone(),
            plugins: self.plugins.clone(),
            computed_plugins: self.computed_plugins,
            ..Default::default()
        };
        let mut known = HashMap::new();
        for row in &self.paths {
            let ids = row.iter().map(|path| {
                *known.entry(path.as_str()).or_insert_with(|| {
                    packed.names.push(path.clone());
                    packed.names.len() as u32 - 1
                })
            });
            packed.rows.push(ids.collect());
        }
        packed
    }
}

/// A graph that is kept, with each path once: the files of a project reach
/// mostly the same modules.
#[derive(Default)]
pub(super) struct Packed {
    names: Vec<String>,
    rows: Vec<Box<[u32]>>,
    files: Vec<String>,
    incomplete: HashMap<TestFileRef, Gap>,
    plugins: Vec<String>,
    pub computed_plugins: bool,
}
impl Packed {
    pub fn unpack(&self) -> Graph {
        let path = |&id: &u32| self.names[id as usize].clone();
        Graph {
            files: self.files.clone(),
            paths: (self.rows.iter())
                .map(|row| row.iter().map(path).collect())
                .collect(),
            incomplete: self.incomplete.clone(),
            plugins: self.plugins.clone(),
            computed_plugins: self.computed_plugins,
            image: Value::Null,
        }
    }
}

fn paths(value: &Value) -> io::Result<Vec<String>> {
    value
        .as_array()
        .ok_or_else(|| io::Error::other("missing pytest paths"))?
        .iter()
        .map(|v| {
            let p = python::string(v)?;
            crate::paths::validate(p.as_bytes())?;
            Ok(p)
        })
        .collect()
}

pub(super) fn build(
    tree: &WorktreeEnv,
    p: &Project,
    local: Option<&environment::Environment<'_>>,
    dir: &Path,
    execute: impl FnOnce(Vec<String>, &Path, &Path) -> io::Result<()>,
) -> io::Result<Graph> {
    let files = list_test_files(tree, p)?.files;
    let cwd = p.directory(tree)?;
    let config = find_config(tree.root(), &cwd)?;
    let top = config.as_ref().map_or(cwd.as_path(), |c| c.rootdir());
    let relative = |path: &Path| -> io::Result<String> {
        Ok(text(path.strip_prefix(tree.root()).map_err(io::Error::other)?)?.into())
    };
    let args = |key: &str| config.as_ref().map(|c| c.args(key)).unwrap_or_default();
    let mut roots = args("pythonpath").to_vec();
    let mut argv = args("addopts").to_vec();
    argv.extend(p.args.clone());
    let mut plugins = vec![];
    let mut mapped = vec![];
    if let Some(env) = local {
        for root in &env.roots.pth_paths {
            roots.push(text(root)?.into());
        }
        for m in &env.roots.mapped {
            mapped.push(array![&m.module, text(&m.path)?]);
        }
        plugins.extend(env.plugins.iter().map(|plugin| &plugin.module));
    }
    let variants = if local.is_some() {
        local_variants(tree, p)?
    } else {
        vec![]
    };
    let config_file = config.as_ref().map(|c| relative(&c.path)).transpose()?;
    let overlay = overlay(p, &Slot::new(tree, 1));
    let request = object! {
        "image" => local.is_none(), "overlay" => overlay, "config" => config_file,
        "files" => &files, "cwd" => relative(&cwd)?, "rootdir" => relative(top)?,
        "args" => argv, "paths" => roots, "mapped" => mapped, "plugins" => plugins,
        "variants" => variants
    };
    let input = dir.join("graph.json");
    fs::write(&input, to_string(&request))?;
    let output = dir.join("graph.out");
    execute(
        vec![
            "-I".into(),
            "-S".into(),
            "-c".into(),
            if local.is_some() {
                include_str!("graph.py")
            } else {
                concat!(include_str!("container/probe.py"), include_str!("graph.py"))
            }
            .into(),
            text(&input)?.into(),
        ],
        &output,
        &dir.join("graph.err"),
    )?;
    let mut data = String::new();
    fs::File::open(output)?
        .take((64 << 20) + 1)
        .read_to_string(&mut data)?;
    if data.len() > 64 << 20 {
        return Err(io::Error::other("pytest graph limit exceeded"));
    }
    let reply = parse(data.trim()).map_err(io::Error::other)?;
    let invalid = || io::Error::other("incomplete pytest graph");
    let rows = reply["files"]
        .as_array()
        .filter(|r| r.len() == files.len())
        .ok_or_else(invalid)?;
    let mut groups = Vec::new();
    let mut incomplete = HashMap::new();
    for (row, file) in rows.iter().zip(&files) {
        let paths = paths(&row["paths"])?;
        let issues = row["incomplete"].as_array().ok_or_else(invalid)?;
        if !issues.is_empty() {
            let reasons = issues
                .iter()
                .map(python::string)
                .collect::<io::Result<Vec<_>>>()?;
            let gap = Gap::Learned(reasons.join("; "));
            incomplete.insert(TestFileRef::new(&p.name, file), gap);
        }
        if !paths.contains(file) {
            return Err(invalid());
        }
        groups.push(paths);
    }
    Ok(Graph {
        files,
        image: reply["image"].clone(),
        paths: groups,
        incomplete,
        plugins: paths(&reply["plugins"])?,
        computed_plugins: reply["computed"].as_bool().ok_or_else(invalid)?,
    })
}

pub(super) fn local(
    tree: &WorktreeEnv,
    p: &Project,
    env: &environment::Environment<'_>,
    stop: &AtomicBool,
) -> io::Result<Graph> {
    let logs = logs::RunLogs::create(tree.temp())?;
    let graph = build(tree, p, Some(env), &logs.path, |args, out, err| {
        let cmd = ProcessCommand::new(&env.discovery.python, args, out, err);
        let report = GenericProcessHost::new(tree).run(
            &cmd,
            &ProcessPoolOptions {
                cancel: Some(stop),
                timeout_ms: Some(30000),
                kill_grace_ms: 50,
                ..Default::default()
            },
        );
        if report.outcome != HostOutcome::Pass {
            return Err(io::Error::other(format!(
                "pytest graph: {:?}",
                report.outcome
            )));
        }
        Ok(())
    });
    logs.cleanup()?;
    graph
}

/// The environment of the project in this slot.
pub(super) fn overlay(p: &Project, slot: &Slot) -> Value {
    let mut overlay = squeal_json::Object::new();
    for (name, value) in &p.env {
        overlay.insert(name, slot.expand(value));
    }
    overlay.into()
}

/// A container is listed with slot 1. Where that number is in what Python or
/// pytest reads, no other slot has the environment that was listed.
pub(super) fn first_slot_only(tree: &WorktreeEnv, p: &Project) -> bool {
    let first = Slot::new(tree, 1);
    (p.env.iter()).any(|(name, value)| name.starts_with("PY") && first.expand(value) != *value)
}

// A local batch can take any permit. Refuse an unbounded or excessive graph
// rather than certifying only its first slot.
fn local_variants(tree: &WorktreeEnv, p: &Project) -> io::Result<Vec<Value>> {
    let keys = ["PYTHONPATH", "PYTEST_ADDOPTS", "PYTEST_PLUGINS"];
    let first = Slot::new(tree, 1);
    let templated = keys
        .iter()
        .any(|k| p.env.get(*k).is_some_and(|v| first.expand(v) != *v));
    let count = if templated {
        p.slot_max
            .filter(|max| (1..=1024).contains(max))
            .ok_or_else(|| {
                io::Error::other("pytest import templates need a bounded slots.max (1..1024)")
            })?
    } else {
        1
    };
    let mut variants = Vec::new();
    for number in 1..=count {
        let slot = Slot::new(tree, number);
        let mut vars = squeal_json::Object::new();
        for k in keys {
            if let Some(v) = p.env.get(k) {
                vars.insert(k, slot.expand(v));
            } else if let Some(v) = tree.vars().get(OsStr::new(k)) {
                vars.insert(
                    k,
                    v.to_str()
                        .ok_or_else(|| io::Error::other("non-UTF8 pytest variable"))?,
                );
            }
        }
        variants.push(Value::Object(vars));
    }
    Ok(variants)
}
