//! Export recorded passes, with a scratch host and no live store.
mod args;
mod bundle;
mod check;
mod container;
mod host;
mod install;
mod key;
mod node;
mod observed;
mod patterns;
use crate::{codec, parts::*, select, withheld::*};
pub use args::{ExportArgs, parse_export};
pub use check::parts_refusal;
use squeal_json::{Object, Value, object, to_string};
use squeal_store::{
    layout::{find_worktree_root, normalize},
    result_set::WHOLE_SETS,
};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};
pub const EXPORT_USAGE: &str = "usage: squeal ci export --parts <dir|file>... [--out <file>]\n       [--carry <export>...] [--select <manifest>] [--with-input-hashes]\n";
fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}
fn id(f: &Value) -> (&str, &str) {
    (text(&f["project"]), text(&f["path"]))
}
fn is_node(n: &NamedPart) -> bool {
    n.part["header"]["runner"] == "node-test"
}
fn say(err: &mut String, s: &str) {
    err.push_str(&format!("squeal ci export: {s}\n"))
}
#[derive(Default)]
struct Output {
    rows: Vec<(Value, Vec<Value>)>,
    counts: HashMap<&'static str, i64>,
    withheld: Vec<Value>,
    uncertified: Vec<String>,
    absolute: Vec<String>,
    node_lines: Vec<String>,
    discovery: Option<Value>,
}
struct Job<'a> {
    root: &'a Path,
    policy: Value,
    parts: &'a [NamedPart],
    envs: Vec<Value>,
    startup: Vec<Value>,
    out: Output,
    head: Value,
    tree: HashMap<String, String>,
    owners: node::Owners,
    format: squeal_keys::files::ObjectFormat,
}
impl Job<'_> {
    fn count(&mut self, k: &'static str) {
        *self.out.counts.entry(k).or_default() += 1;
    }
    fn open(&mut self, plan: &Value) -> Result<(), String> {
        let vitest: Vec<_> = self.parts.iter().filter(|n| !is_node(n)).collect();
        if !vitest.is_empty() {
            if !vitest_resolves(self.root) {
                return Err(format!(
                    "the parts record Vitest, and vitest does not resolve from {}",
                    self.root.display()
                ));
            }
            parts_refusal(&vitest, self.head.as_str(), !plan.is_null())
                .map_err(|why| format!("refused: {why}"))?;
        }
        let temp = Temp::new()?;
        if !vitest.is_empty() {
            self.run_host(&temp.0, None)?;
            let mut globs = vec![];
            for n in vitest {
                for r in items(&n.part["projects"]) {
                    let project = &r["descriptor"]["project"];
                    if !self.envs.iter().any(|e| e["project"] == *project) {
                        return Err(format!(
                            "refused: this checkout's Vitest has no project {}, which {} ran",
                            to_string(project),
                            n.file
                        ));
                    }
                    if let Some(g) = r.get("projectDiscovery") {
                        globs.push(g);
                    }
                }
            }
            if let Some(g) = globs.first()
                && globs.iter().all(|v| v == g)
                && !strings(g).iter().any(|s| patterns::rooted(s))
            {
                self.out.discovery = Some(object! {"vitest"=>(*g).clone()});
            }
        }
        if self.parts.iter().any(is_node) {
            let entries = self.policy["nodeTest"].clone();
            for e in items(&entries)
                .iter()
                .filter(|e| e.get("prepare").is_none())
            {
                self.list_node(&temp.0, e)?;
            }
            self.assign_node();
            for e in items(&entries)
                .iter()
                .filter(|e| self.owners.names.contains(text(&e["name"])))
                .cloned()
                .collect::<Vec<_>>()
            {
                self.run_host(&temp.0, Some(&e))?;
            }
        }
        Ok(())
    }
}
/// Arguments after `ci export`; status, stdout, stderr.
pub fn run_cli(args: &[String], cwd: &Path) -> (i32, String, String) {
    run_at(args, cwd, now())
}
pub fn run_at(args: &[String], cwd: &Path, now: i64) -> (i32, String, String) {
    let mut err = String::new();
    let mut code = 1;
    let result = parse_export(args)
        .inspect_err(|_| code = 2)
        .and_then(|a| export(a, cwd, now, &mut err, &mut code));
    match result {
        Ok(s) => (0, s, err),
        Err(s) => {
            if code == 2 {
                say(&mut err, &s);
                err.push_str(EXPORT_USAGE)
            } else {
                say(&mut err, &format!("{s}; wrote nothing"));
            }
            (code, String::new(), err)
        }
    }
}
fn export(
    a: ExportArgs,
    cwd: &Path,
    now: i64,
    err: &mut String,
    code: &mut i32,
) -> Result<String, String> {
    let cwd = crate::parts::physical_cwd(cwd);
    let cwd = cwd.as_path();
    let root = find_worktree_root(cwd)
        .ok_or_else(|| format!("{} is not inside a git worktree", cwd.display()))?;
    let plan = if let Some(spec) = &a.select {
        let path = normalize(&cwd.join(spec));
        let file = path.display();
        let s = fs::read_to_string(&path).map_err(|e| {
            format!(
                "cannot read --select {file}: {}",
                squeal_policy::node_error(&e, "open", &path)
            )
        })?;
        select::read_manifest(&s).map_err(|e| format!("--select {file}: {e}"))?
    } else {
        Value::Null
    };
    let count = items(&plan["shards"]).len();
    let none = !a.carry.is_empty() && plan["full"].as_bool() == Some(false) && count == 0;
    if a.parts.is_empty() && !none {
        return Err("no --parts, and the --select plan selected files to run".into());
    }
    let mut parts = vec![];
    let paths = a
        .parts
        .iter()
        .map(|s| normalize(&cwd.join(s)))
        .collect::<Vec<_>>();
    for chunk in paths.chunks(if none { 1 } else { paths.len().max(1) }) {
        match read_parts_in(chunk) {
            Ok(v) => parts.extend(v),
            Err(e) if e.starts_with("no part (") => {
                if !none {
                    return Err(e);
                }
            }
            Err(e) => {
                *code = 2;
                return Err(e);
            }
        }
    }
    for n in parts.iter().filter(|n| !is_node(n)) {
        let s = &n.part["header"]["shard"];
        if count > 0 && s["count"] != count as i64 {
            return Err(format!(
                "refused: {} is shard {}/{}, and the plan has {count} shard{}: export the parts of the run the plan planned",
                n.file,
                to_string(&s["index"]),
                to_string(&s["count"]),
                if count == 1 { "" } else { "s" }
            ));
        }
    }
    if let Some(cost) = cost_text(parts.iter().map(|n| &n.part)) {
        say(err, &cost);
    }
    let mut h = header(
        &root,
        parts
            .iter()
            .any(|n| n.part["header"]["dirty"].as_bool() == Some(true)),
        now,
    )?;
    let head = h.get("commit").cloned().unwrap_or(Value::Null);
    let short = head.as_str().and_then(|s| s.get(..8)).unwrap_or("unborn");
    let file = normalize(
        &cwd.join(
            a.out
                .clone()
                .unwrap_or_else(|| format!("squeal-results-{short}.json.gz")),
        ),
    );
    let carrying = !a.carry.is_empty() || a.select.is_some();
    if carrying {
        h.insert("carry", true);
    } else {
        // The parts are what the runs reported, not rows of a store.
        h.insert(WHOLE_SETS, true);
    }
    let tree = head
        .as_str()
        .and_then(|s| crate::endpoints::committed_inputs(&root, s).ok())
        .unwrap_or_default();
    let mut job = Job {
        root: &root,
        parts: &parts,
        policy: squeal_policy::load_policy(&root).policy.into(),
        head,
        tree,
        envs: vec![],
        startup: vec![],
        out: Output::default(),
        owners: Default::default(),
        format: crate::endpoints::object_format(&root)?,
    };
    if !parts.is_empty() {
        job.open(&plan)?;
    }
    let snapshot = (carrying || a.with_input_hashes)
        .then(|| select::CarryTree::head(&root, job.head.as_str()))
        .transpose()
        .map_err(|why| format!("cannot read HEAD's tree: {why}"))?;
    let lines = snapshot
        .as_ref()
        .map(|tree| job.carry(tree, &a, cwd, &plan))
        .unwrap_or_default();
    let mut bundle = job.bundle_of(h);
    patterns::check(&bundle)?;
    if let Some(tree) = snapshot.filter(|_| !a.carry.is_empty() || a.with_input_hashes) {
        let state = tree
            .state(&bundle)
            .map_err(|e| format!("cannot record carryState: {e}"))?;
        if let Value::Object(ref mut o) = bundle {
            o.insert("carryState", state);
        }
    }
    let out = job.out;
    for s in lines
        .iter()
        .chain(&out.uncertified)
        .chain(&withheld_lines(&out.withheld))
        .chain(&out.absolute)
        .chain(&out.node_lines)
    {
        say(err, s);
    }
    let mut counts: Object = out.counts.into_iter().collect();
    counts.insert("testFiles", items(&bundle["testFiles"]).len() as i64);
    counts.insert("results", items(&bundle["results"]).len() as i64);
    let counts = Value::Object(counts);
    if items(&bundle["testFiles"]).is_empty() && !carrying && !a.with_input_hashes {
        return Err(nothing_text(&counts));
    }
    let data = codec::gzip(to_string(&codec::parse_bundle(bundle)?).as_bytes());
    fs::create_dir_all(file.parent().ok_or("invalid export path")?)
        .and_then(|_| fs::write(&file, data))
        .map_err(|e| format!("{}: {e}", file.display()))?;
    Ok(format!(
        "{}\n",
        counts_text(&counts, &file.to_string_lossy())
    ))
}
