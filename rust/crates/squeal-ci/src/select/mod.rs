//! Stateless CI selection, spec 018 D37-D39. All evidence is from commits
//! and decoded exports. Never inspect a live store or enumerate the checkout.
mod args;
mod carry;
pub(crate) use carry::CarryTree;
mod compare;
mod config;
mod format;
mod git;
mod keep;
mod load;
mod manifest;
pub(crate) mod patterns;
mod plan;
mod project;
mod shards;
pub(crate) mod transport;

use args::{Args, USAGE};
pub const SELECT_USAGE: &str = USAGE;
pub use manifest::read_manifest;
use squeal_json::{Object, Value, object};
use squeal_store::layout::{find_worktree_root, normalize};
use std::{fs, path::Path};

const FORMAT: &str = "squeal-select/1";
fn items(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}
fn text(value: &Value) -> &str {
    value.as_str().unwrap_or("")
}
fn strings(value: &Value) -> impl Iterator<Item = &str> {
    items(value).iter().filter_map(Value::as_str)
}
fn add_unique(reasons: &mut Vec<String>, why: &str) {
    if !reasons.iter().any(|r| r == why) {
        reasons.push(why.into());
    }
}

struct Selected {
    path: String,
    reason: String,
    ms: f64,
    known: bool,
}

#[derive(Default)]
struct Project {
    name: String,
    runner: String,
    reasons: Vec<String>,
    selected: Vec<Selected>,
    kept: Vec<String>,
    cwd: Option<String>,
}
impl Project {
    fn json(&self) -> Value {
        let selected = self
            .selected
            .iter()
            .map(|f| object! {"path"=>&f.path,"reason"=>&f.reason,"estimatedMs"=>f.ms})
            .collect::<Vec<_>>();
        let unknown = self.selected.iter().filter(|f| !f.known).count();
        let mut p = Object::new();
        p.insert("project", &self.name);
        p.insert("runner", &self.runner);
        p.insert("full", !self.reasons.is_empty());
        p.insert("reasons", &self.reasons);
        p.insert("selected", selected);
        p.insert("kept", &self.kept);
        p.insert("keptCount", self.kept.len() as i64);
        p.insert("unknownDurations", unknown as i64);
        if let Some(cwd) = &self.cwd {
            p.insert("cwd", cwd);
        }
        p.into()
    }
}

struct Plan {
    commit: Option<String>,
    exports: Vec<Value>,
    reasons: Vec<String>,
    projects: Vec<Project>,
    bins: Vec<shards::Bin>,
}
impl Plan {
    fn fallback(args: &Args, reason: String) -> Self {
        Self {
            commit: None,
            exports: vec![],
            reasons: vec![reason],
            projects: vec![],
            bins: shards::pack(&[], args.shards, true),
        }
    }
    fn selected(&self) -> usize {
        self.projects.iter().map(|p| p.selected.len()).sum()
    }
    fn full(&self) -> bool {
        !self.reasons.is_empty()
    }
}

fn say(err: &mut String, message: &str) {
    err.push_str(&format!("squeal ci select: {message}\n"));
}
fn usage(mut err: String, why: &str) -> (i32, String, String) {
    say(&mut err, why);
    err.push_str(USAGE);
    (2, String::new(), err)
}

/// Run `ci select` with the arguments following `select`, returning code, stdout and stderr.
pub fn run_cli(args: &[String], cwd: &Path) -> (i32, String, String) {
    let mut err = String::new();
    let args = match Args::parse(args) {
        Ok(a) => a,
        Err(e) => return usage(err, &e),
    };
    let cwd = crate::parts::physical_cwd(cwd);
    let cwd = cwd.as_path();
    let plan = if let Some(root) = find_worktree_root(cwd) {
        let input = git::read(&root, cwd, &args, &mut err);
        plan::make(input, &args, cwd, &mut err)
    } else {
        say(
            &mut err,
            &format!(
                "{} is not inside a git worktree; running everything",
                cwd.display()
            ),
        );
        Plan::fallback(&args, "no-commit: not a git worktree".into())
    };
    let mut out = match format::render(&plan, &args) {
        Ok(s) => s,
        Err(e) => return usage(err, &e),
    };
    if plan.full() && args.format() != "json" {
        say(
            &mut err,
            &format!(
                "the plan is full ({}): run the runner's full command",
                plan.reasons.join("; ")
            ),
        );
    }
    if args.github {
        format::write_outputs(&plan, cwd, &mut err);
    }
    if let Some(file) = args.one("--out") {
        let path = normalize(&cwd.join(file));
        if let Err(e) =
            fs::create_dir_all(path.parent().unwrap_or(cwd)).and_then(|_| fs::write(&path, &out))
        {
            say(&mut err, &squeal_policy::node_error(&e, "open", &path));
            return (1, String::new(), err);
        }
        out.clear();
    }
    let kept: usize = plan.projects.iter().map(|p| p.kept.len()).sum();
    say(
        &mut err,
        &format!(
            "{} selected, {kept} kept, {} shard(s)",
            plan.selected(),
            plan.bins.len()
        ),
    );
    (0, out, err)
}
