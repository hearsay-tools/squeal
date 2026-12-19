//! Explicit validation. Keep the request's file identities fixed across the
//! wait, even if discovery or policy reload changes the next inventory.
mod args;
mod lint;
pub(crate) mod live;
mod narrow;
mod report;
mod selection;
use crate::Io;
use args::{Args, Mode};
use live::Live;
use squeal_json::{Value, object};
use squeal_policy::{facts::PolicyFacts, load_policy};
use squeal_store::{layout::find_worktree_root, repos::TestFileRef};
use std::{
    io,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

pub(crate) fn root(io: &mut Io<'_>) -> Option<PathBuf> {
    find_worktree_root(&io.cwd).or_else(|| {
        let _ = writeln!(
            io.stderr,
            "squeal: {} is not inside a git worktree",
            io.cwd.display()
        );
        None
    })
}
struct Plan {
    root: PathBuf,
    args: Args,
    policy: PolicyFacts,
    after: Vec<String>,
    tier: usize,
    lint: Option<lint::Lint>,
    command: String,
}
fn and(words: &[String]) -> String {
    match words.split_last() {
        Some((last, before)) if !before.is_empty() => format!("{} and {last}", before.join(", ")),
        _ => words.join(""),
    }
}
fn plural(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}
impl Plan {
    fn new(root: PathBuf, mut args: Args, io: &Io<'_>) -> Result<Self, String> {
        let loaded = load_policy(&root);
        let policy = PolicyFacts::of(&root, &loaded).map_err(|e| e.to_string())?;
        let config = Value::Object(loaded.policy);
        let mut after = vec![];
        let mut lint = None;
        if args.mode == Mode::Group {
            let name = &args.name;
            let group = policy.groups().iter().find(|g| g.name == name.as_str());
            if let Some(g) = group {
                after = g.after.iter().map(ToString::to_string).collect();
            }
            if group.is_some_and(|g| g.select_kind() == "lint") || group.is_none() && name == "lint"
            {
                lint = Some(lint::Lint::new(&config, group.and_then(|g| g.index)));
            }
            if group.is_none()
                && lint
                    .as_ref()
                    .is_none_or(|l| !l.enabled || l.tools.is_empty())
            {
                let why = match &lint {
                    None => "",
                    Some(l) if !l.enabled => {
                        " (lint is off: lint.enabled is false in squeal.config.json)"
                    }
                    _ if config["lint"]["tools"].as_array().is_none_or(Vec::is_empty) => {
                        " (lint.tools in squeal.config.json names no tool)"
                    }
                    _ => " (every tool in lint.tools belongs to a declared lint group)",
                };
                let groups = policy
                    .groups()
                    .iter()
                    .map(|g| g.name.to_string())
                    .collect::<Vec<_>>();
                return Err(format!(
                    "no group \"{name}\"{why}; the groups are {}",
                    and(&groups)
                ));
            }
            if group.is_none() && args.base.is_some() {
                return Err(format!(
                    "the implicit lint check takes no --base: squeal run {name} lints every pending file of it"
                ));
            }
            if lint.is_some() && !args.paths.is_empty() {
                return Err(format!(
                    "group {name} is a lint group, which takes no paths: squeal run {name}"
                ));
            }
        }
        args.resolve(&root, &io.cwd)?;
        let command = squeal_status::harness::status_command(
            io.env,
            &std::env::current_exe().unwrap_or_default(),
        )
        .to_string();
        Ok(Self {
            args,
            root,
            policy,
            after,
            tier: config["runner"]["tierSize"].as_i64().unwrap_or(4) as usize,
            lint,
            command,
        })
    }
    fn execute(&self, io: &mut Io<'_>) -> io::Result<u8> {
        if self.args.base.is_some() && self.args.paths.is_empty() {
            let code = if self.args.wait.is_some() { 3 } else { 0 };
            if self.args.json {
                self.json(io, object! {"verdict"=>Value::Null,"code"=>i64::from(code)});
            } else {
                writeln!(io.stdout, "{}: nothing to run.", self.head())?;
            }
            return Ok(code);
        }
        let end = io
            .origin
            .checked_add(self.args.wait.unwrap_or(Duration::from_secs(10)))
            .unwrap_or_else(|| io.origin + Duration::from_secs(315_360_000));
        if Instant::now() >= end {
            return Err(io::ErrorKind::TimedOut.into());
        }
        let live = Live::connect(&self.root, end, true)?;
        live.wake()?;
        if let Some(lint) = &self.lint {
            let first = live.snapshot(true, false)?;
            return lint.run(self, io, &live, &first);
        }
        let first = live.inventory(true)?;
        let mut selection = selection::Selection::new(self, &live, &first)?;
        // The daemon owns the broad backlog. Never promote a full suite to
        // the named-request lane just because a client is waiting on it.
        if self.args.mode == Mode::All && !self.args.force {
            let taken = live.checkpoint(None, true)?;
            if taken["revision"] != selection.revision
                || taken["total"] != selection.files.len() as i64
            {
                return Err(io::Error::other(
                    "the inventory changed during the checkpoint",
                ));
            }
        } else {
            let queue = selection
                .files
                .iter()
                .filter(|f| !f.initial || self.args.force)
                .map(|f| f.file.clone())
                .collect();
            live.queue(queue, self.args.force)?;
        }
        let verdict = if self.args.wait.is_some() {
            Some(selection.wait(self, &live))
        } else {
            None
        };
        let sample = if !self.args.json && verdict.as_ref().is_some_and(|(_, code)| *code != 3) {
            Some(live.checkpoint(None, false)?)
        } else {
            None
        };
        self.report(io, &selection, verdict, sample.as_ref(), &live)
    }
}

pub(crate) fn command(args: &[String], io: &mut Io<'_>) -> u8 {
    let args = match Args::parse(args) {
        Ok(a) => a,
        Err((why, group)) => return args::usage(io, &why, group),
    };
    let Some(root) = root(io) else { return 1 };
    let plan = match Plan::new(root, args, io) {
        Ok(p) => p,
        Err(e) => return args::usage(io, &e, true),
    };
    match plan.execute(io) {
        Ok(code) => code,
        Err(e) => {
            let code = if plan.args.wait.is_some() { 3 } else { 1 };
            let why = if e.kind() == io::ErrorKind::TimedOut {
                "the deadline passed before the daemon answered the request; it may still take it once its current work allows".into()
            } else {
                format!("run failed for {}: {e}", plan.root.display())
            };
            if plan.args.json {
                let mut fields =
                    object! {"verdict"=>Value::Null,"code"=>i64::from(code),"problem"=>why};
                if plan.lint.is_some()
                    && let Value::Object(o) = &mut fields
                {
                    o.insert("note", plan.lint_note());
                }
                plan.json(io, fields);
            } else if code == 1 {
                let _ = writeln!(io.stderr, "squeal: {why}");
            } else {
                let _ = writeln!(io.stdout, "No verdict: {why}");
            }
            code
        }
    }
}
