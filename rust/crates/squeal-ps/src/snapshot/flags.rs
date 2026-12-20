//! `flags.ts` (spec 014 D7): the states that should not be up, each with its reason and the
//! command that would end it, and the information states that replace a daemon's phase. Every
//! rule reads the model, the files `lstat` and `readdir` give, and nothing else. A rule this
//! source cannot evaluate is named in `unknown` and claims nothing. The daemon rules are here;
//! `flags_life.rs` holds the exit rules, `flags_duplicates.rs` `duplicate`, `flags_files.rs` and
//! `flags_processes.rs` the files and processes.

use crate::snapshot::installed::NodeVersion;
use std::cell::RefCell;
use std::fs;

use squeal_json::{JsString, number};
use squeal_text::words::shell_word;

use crate::model::checkouts::PsFlag;
use crate::model::discover::FoundDaemon;
use crate::model::path::join;
use crate::model::pids::PidMap;
use crate::model::types::PsUnknown;
use crate::model::work::{DaemonWork, Phase, phase_on};
use crate::ticks_to_ms;
use crate::types::ProcessRow;

use super::flags_duplicates::duplicates;
use super::flags_files::file_flags;
use super::flags_life::{dead_consumers, hung_of, life_of, older_of};
use super::flags_processes::{orphans, overdue};
use super::model::{FlagFindings, LocksRead, PsModel, flag_of};
use super::units::{NO_BOOT, sentence_duration};

/// D7 `no-lock`: past its own lock wait by this much.
pub(super) const NO_LOCK_MARGIN_MS: f64 = 10_000.0;
const NOT_INSTALLED_MS: f64 = 60.0 * 60_000.0;
const NO_LOCKS: &str = "the source has no lock state (D10)";
const ONE_READING: &str = "one of the window's two /proc/locks readings cannot be read, so a lock the other misses is unknown, not absent";
const NO_MARKS: &str = "the source reads no marks (D10)";

/// D2's phase table (`PhaseOf`).
type PhaseOf<'m> = Box<dyn Fn(&FoundDaemon, Option<&DaemonWork>, f64) -> Phase + 'm>;

/// What every rule shares: the model, process ages, `unknown`, and D2's phase (`FlagContext`).
pub(super) struct FlagContext<'m, 'a> {
    pub model: &'m PsModel<'a>,
    boot: Option<f64>,
    ticks: f64,
    named: RefCell<Vec<PsUnknown>>,
    phase: PhaseOf<'m>,
    /// The Node version a Codex runtime's floor is compared with, read when one is.
    pub node: NodeVersion<'m>,
}

impl FlagContext<'_, '_> {
    /// `name(what, why)`: each pair once, in the order named.
    pub fn name(&self, what: impl Into<String>, why: impl Into<String>) {
        let u = PsUnknown::new(what, why);
        let mut named = self.named.borrow_mut();
        if !named.contains(&u) {
            named.push(u);
        }
    }

    pub fn start_of(&self, row: &ProcessRow) -> Option<f64> {
        self.boot
            .map(|b| b + ticks_to_ms(row.start_ticks, self.ticks))
    }

    pub fn age_of(&self, row: &ProcessRow) -> Option<f64> {
        self.start_of(row).map(|start| self.model.now - start)
    }

    pub fn phase(&self, d: &FoundDaemon, work: Option<&DaemonWork>, now: f64) -> Phase {
        (self.phase)(d, work, now)
    }
}

/// `String(pid)`.
pub(super) fn pid_text(pid: f64) -> String {
    number(pid)
}

/// `flag(model)`. `Err` holds the message of what TypeScript throws (a file time `toISOString`
/// cannot hold), which ends the snapshot.
pub fn flag(model: &PsModel<'_>, node: NodeVersion<'_>) -> Result<FlagFindings, String> {
    let c = FlagContext {
        model,
        boot: model.source.boot_time(),
        ticks: model.source.clock_ticks(),
        named: RefCell::new(Vec::new()),
        phase: Box::new(phase_on(model.source)),
        node,
    };
    if model.locks_read != LocksRead::Both {
        let why = if model.locks_read == LocksRead::None {
            NO_LOCKS
        } else {
            ONE_READING
        };
        for what in [
            "flag no-lock",
            "flag hung",
            "flag foreign-permit",
            "phase stopping",
        ] {
            c.name(what, why);
        }
    }
    if !model.source.reads_marks() {
        for what in ["flag orphan-test-process", "flag overdue-test-process"] {
            c.name(what, NO_MARKS);
        }
    }
    let mut daemons: PidMap<Vec<PsFlag>> = PidMap::new();
    let mut states = PidMap::new();
    let mut drain_left_ms = PidMap::new();
    let add = |daemons: &mut PidMap<Vec<PsFlag>>, pid: f64, flags: Vec<PsFlag>| {
        let mut all = daemons.get(pid).cloned().unwrap_or_default();
        all.extend(flags);
        daemons.insert(pid, all);
    };
    for d in &model.discovery.daemons {
        let (flags, state, drain_left) = daemon_flags(&c, d);
        add(&mut daemons, d.row.pid, flags);
        if let Some(state) = state {
            states.insert(d.row.pid, state);
        }
        if let Some(left) = drain_left {
            drain_left_ms.insert(d.row.pid, left);
        }
    }
    for (pid, flags) in duplicates(&c).iter() {
        add(&mut daemons, pid, flags.clone());
    }
    let files = file_flags(model)?;
    let processes = overdue(&c);
    let orphans = orphans(&c);
    let mut unknown = c.named.into_inner();
    unknown.extend(files.unknown);
    Ok(FlagFindings {
        daemons,
        states,
        drain_left_ms,
        processes,
        orphans,
        files: files.files,
        unflagged: files.unflagged,
        unknown,
    })
}

/// `existsSync(path)`: it exists, symlinks followed.
pub(super) fn exists(path: &str) -> bool {
    !path.is_empty() && fs::metadata(path).is_ok()
}

fn daemon_flags(
    c: &FlagContext<'_, '_>,
    d: &FoundDaemon,
) -> (Vec<PsFlag>, Option<String>, Option<f64>) {
    let model = c.model;
    let pid = d.row.pid;
    let work = model
        .second
        .work
        .get(pid)
        .or_else(|| model.first.work.get(pid));
    let phase = c.phase(d, work, model.now);
    let mut flags = Vec::new();
    let mut add = |flag: &'static str, reason: String, command: Option<String>| {
        flags.push(flag_of(flag, reason, command));
    };
    let kill = format!("kill {}", pid_text(pid));
    let stop = match &d.root {
        None => kill.clone(),
        Some(root) => format!(
            "squeal stop {}",
            shell_word(&JsString::from(root.as_str())).to_string_lossy()
        ),
    };
    match &d.root {
        None => c.name(
            format!("daemon {} flag root-gone", pid_text(pid)),
            "its root argument is relative",
        ),
        Some(root) => {
            if let Some(gone) = root_gone(root) {
                add("root-gone", gone, Some(kill.clone()));
            }
        }
    }
    let bundle = bundle_of(&d.script);
    if (!d.is_native() || std::path::Path::new(bundle).is_absolute()) && !exists(bundle) {
        add(
            "install-gone",
            format!("its bundle {bundle} is missing"),
            Some(stop.clone()),
        );
    }
    let older = older_of(c, d, work);
    let life = match (phase, work.and_then(|w| w.record.as_ref().map(|r| (w, r)))) {
        (Phase::Serving, Some((work, record))) => {
            Some(life_of(c, pid, work, record.heartbeat_interval_ms))
        }
        _ => None,
    };
    let mut state = life.as_ref().and_then(|l| l.state.clone());
    match older {
        Some(Older::State(text)) => {
            state.get_or_insert(text);
        }
        Some(Older::Flag(reason)) => match &mut state {
            None => add("older", reason, Some(stop.clone())),
            Some(s) => s.push_str(", older"),
        },
        None => {}
    }
    let age = c.age_of(&d.row);
    if phase == Phase::Waiting {
        let bound = d.lock_wait_ms + NO_LOCK_MARGIN_MS;
        match age {
            None => c.name(format!("daemon {} flag no-lock", pid_text(pid)), NO_BOOT),
            Some(age) if age > bound => add(
                "no-lock",
                format!(
                    "it has waited {} for its lock, past {} s",
                    sentence_duration(age),
                    number(bound / 1000.0)
                ),
                Some(kill.clone()),
            ),
            Some(_) => {}
        }
    }
    if let Some(hung) = hung_of(c, d) {
        let p = pid_text(pid);
        add(
            "hung",
            hung,
            Some(format!("kill {p}; sleep 5; kill -9 {p}")),
        );
    }
    if let Some((flag, reason)) = life.as_ref().and_then(|l| l.flag.clone()) {
        add(flag, reason, Some(stop.clone()));
    }
    for reason in dead_consumers(c, pid) {
        add("dead-consumer", reason, None);
    }
    let places = model.places;
    let home = &places.home;
    let installed = (d.harness.is_some() && within(&d.script, home))
        || within(&d.script, &join(&[home, ".local"]));
    if !installed
        && d.root
            .as_deref()
            .is_some_and(|r| within(r, &places.temp_dir))
    {
        match age {
            None => c.name(
                format!("daemon {} flag not-installed", pid_text(pid)),
                NO_BOOT,
            ),
            Some(age) if age > NOT_INSTALLED_MS => add(
                "not-installed",
                format!(
                    "its bundle is in no plugin cache, its root is under {}, and it has run {}",
                    places.temp_dir,
                    sentence_duration(age)
                ),
                Some(kill.clone()),
            ),
            Some(_) => {}
        }
    }
    let drain_left = life.and_then(|l| l.drain_left);
    (flags, state, drain_left)
}

/// What `olderOf` gives: the `older` flag's reason, or the information state instead.
pub(super) enum Older {
    Flag(String),
    State(String),
}

/// C9 `root-removed` and `worktree-removed`, as the daemon's own check reads them.
fn root_gone(root: &str) -> Option<String> {
    if !exists(root) {
        return Some(format!("its root {root} is missing"));
    }
    // `linkedWorktreeDir`: the `gitdir:` of a `.git` file; an unreadable one decides nothing.
    let dot_git = std::path::Path::new(root).join(".git");
    let is_file = fs::symlink_metadata(&dot_git).is_ok_and(|m| m.is_file());
    if !is_file {
        return None;
    }
    let linked = squeal_store::layout::git_dir_of(std::path::Path::new(root)).ok()??;
    let linked = linked.to_string_lossy().into_owned();
    (!exists(&linked)).then(|| format!("the gitdir {linked} its .git names is missing"))
}

/// `.../squeal/<version>/dist` of `.../dist/cli/squeal.mjs`: the bundle its arguments name.
fn bundle_of(script: &str) -> &str {
    match script.rfind("/dist/") {
        None => script,
        Some(at) => &script[..at + "/dist".len()],
    }
}

/// `within(path, dir)`: `path` starts with `dir` and a `/`.
pub(super) fn within(path: &str, dir: &str) -> bool {
    if dir.ends_with('/') {
        path.starts_with(dir)
    } else {
        path.strip_prefix(dir)
            .is_some_and(|rest| rest.starts_with('/'))
    }
}
