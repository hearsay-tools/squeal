//! Explicit validation. A request follows its files to the keys they have now
//! (032-735, 032-697): a verdict is of the worktree as it was read last.
mod args;
mod lint;
pub(crate) mod live;
mod narrow;
mod report;
mod selection;
use crate::{Io, failed_runner, serving};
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
    settings: Value,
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
            settings: config,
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
            return Err(io::Error::other(
                "the deadline passed before the request was sent; nothing was kept",
            ));
        }
        let listed = |live: &Live| {
            failed_runner::listed(
                end,
                |r| &r["observation"],
                || live.refreshed(),
                || live.inventory(false),
            )
        };
        let full = matches!(self.args.mode, Mode::All | Mode::Fast);
        let full = full.then_some(self.args.mode == Mode::Fast);
        let (live, mut first, ticket) = serving::opened(&self.root, end, || {
            let live = Live::connect(&self.root, end, true)?;
            let ticket = live.reserve(self, io)?;
            let first = live.wake(full.filter(|_| ticket.is_none())).and_then(|()| {
                if self.lint.is_some() {
                    live.snapshot(true, false)
                } else {
                    listed(&live)
                }
            });
            match first {
                Ok(first) => Ok((live, first, ticket)),
                Err(e) => Err(live.kept(self, ticket.as_deref(), e)),
            }
        })?;
        if let Some(lint) = &self.lint {
            return lint.run(self, io, &live, &first);
        }
        if failed_runner::alone(&first["observation"]) {
            if let Some(id) = &ticket {
                live.claim(self, id)?;
            }
            let why = failed_runner::why(&self.root, &first["observation"]);
            return Err(io::Error::other(why.unwrap_or_default()));
        }
        let select = || -> io::Result<_> {
            let mut selection = selection::Selection::new(self, &live, &first)?;
            // What another worktree passed since the last listing needs no run here.
            if !self.args.force && !selection.owed().is_empty() && live.take_stored()? {
                first = listed(&live)?;
                selection = selection::Selection::new(self, &live, &first)?;
            }
            Ok((first, selection))
        };
        let (mut first, mut selection) = select().map_err(|e| match &ticket {
            Some(id) => live.kept(self, Some(id), e),
            None => e,
        })?;
        if let Some(id) = &ticket {
            live.claim(self, id)?;
        }
        // A group has no selection until the install. Claim the startup ticket
        // first: on expiry the daemon must not run a manual group later.
        if full.is_none() && selection.waiting && self.args.wait.is_some() {
            while live.rest(io.origin).is_ok() && Instant::now() < end {
                let obs = live.snapshot(false, false)?;
                if obs["observation"]["awaitingInstall"].as_bool() != Some(true) {
                    first = listed(&live)?;
                    selection = selection::Selection::new(self, &live, &first)?;
                    break;
                }
            }
        }
        if matches!(self.args.mode, Mode::All | Mode::Fast) {
            let receipt = loop {
                match live.begin(self, &first, &selection) {
                    // 032-1039: a change came before the daemon took the request,
                    // which began nothing. It is made for the newer listing.
                    Err(e) if e.kind() == io::ErrorKind::InvalidInput => {
                        let next = listed(&live)?;
                        let cut = |v: &Value| {
                            let n = |v: &Value| v.as_i64();
                            (n(&v["observation"]["revision"]), n(&v["withdrawals"]))
                        };
                        if cut(&next) == cut(&first) || !self.chooses() {
                            return Err(e);
                        }
                        selection = selection::Selection::new(self, &live, &next)?;
                        first = next;
                    }
                    receipt => break receipt?,
                }
            };
            selection.admitted(receipt);
        } else {
            live.queue(&selection.owed())?;
        }
        let mut verdict = None;
        let mut status = None;
        while self.args.wait.is_some() {
            let (why, code) = selection.wait(self, &live);
            verdict = Some((why, code));
            if self.args.json || code == 3 {
                break;
            }
            status = report::status(io, &live, selection.read)?;
            if status.is_some() {
                break;
            }
            // A later revision or result landed before the status: judge that too.
            if live.pause().is_err() {
                let why = "the deadline passed before the newest revision was read";
                verdict = Some((why.into(), 3));
                break;
            }
        }
        self.report(io, &selection, verdict, status)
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
            let pending = live::pending(&e);
            let stopped = e.get_ref().is_some_and(|e| e.is::<live::Stopped>());
            let code = if stopped && plan.args.mode == Mode::Slow {
                1
            } else if plan.args.wait.is_some() {
                3
            } else if pending && matches!(plan.args.mode, Mode::Group | Mode::Slow) {
                0
            } else {
                1
            };
            let why = if pending || stopped {
                e.to_string()
            } else if e.kind() == io::ErrorKind::TimedOut && !serving::is_busy(&e) {
                "the deadline passed before the daemon answered the request; it may still take it once its current work allows".into()
            } else {
                let e = e.to_string();
                let failed = failed_runner::stored(&plan.root).filter(|why| !e.contains(why));
                let failed = failed.map_or_else(String::new, |why| format!("; {why}"));
                format!("run failed for {}: {e}{failed}", plan.root.display())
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
            } else if code == 0 {
                let _ = writeln!(io.stdout, "{why}");
            } else if code == 1 {
                let _ = writeln!(io.stderr, "squeal: {why}");
            } else {
                let _ = writeln!(io.stdout, "No verdict: {why}");
            }
            code
        }
    }
}
