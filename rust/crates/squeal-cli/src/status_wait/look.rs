//! 032-916: the system refuses the daemon a file watch, so an edit that no hook
//! named is news to it only every 30 s. A command that prints stored results
//! asks it to look first, or it calls a result current that an edit has outdated.
//! A look that fails or does not end in time leaves no result current.
//!
//! 032-1051: the same holds for a daemon that began and has not compared the
//! disk yet. It does so at once, so a command only waits for it.
//!
//! 032-1085: a worktree at rest does not take what others store meanwhile. The
//! daemon says when there is such a result, and a refresh brings it before the
//! command reads the store. Without an answer it only stays unknown.
use super::{
    SETTLE,
    live::{Live, gone, listens, silent, starting},
};
use crate::serving::{AGAIN, cut_short, is_busy, is_ended};
use squeal_json::Value;
use squeal_sections::daemon_notes::daemon_notes;
use squeal_store::{
    ReadOptions, Snapshot, StoreError, StoreKind, layout::worktree_id_for, read_with, repos,
};
use std::{
    io,
    path::Path,
    time::{Duration, Instant},
};

/// For the look at all files, and for the first listing after a change.
const LOOK: Duration = Duration::from_secs(2);
/// For the daemon's answer whether it serves the worktree yet.
const ANSWER: Duration = Duration::from_millis(250);

/// Why a named status without a verdict says so in JSON.
pub(super) const REASON: &str = "unsynced";
/// The same in its text.
pub(super) const UNSYNCED: &str = "the daemon has not stored its pass over the latest edits; comparison with the files is pending";

/// Whether the store has all edits, as far as a command can know it.
#[derive(Clone, Copy)]
#[must_use]
pub(crate) struct Look {
    synced: bool,
    /// Not synced, and that is no fault: the comparison still goes on.
    busy: bool,
}

/// Before a command reads the store.
pub(crate) fn first(cwd: &Path) -> Look {
    check(cwd, false)
}
pub(crate) fn status(cwd: &Path) -> Look {
    check(cwd, true)
}
fn check(cwd: &Path, resume: bool) -> Look {
    let seen = unseen(cwd, resume).unwrap_or(Edits::Seen);
    let synced = seen == Edits::Seen;
    if !synced {
        squeal_store::unsynced();
    }
    let busy = seen == Edits::Comparing;
    Look { synced, busy }
}

/// For a status whose own `Refresh` got no answer.
pub(super) fn confirmed(root: &Path, no_daemon: bool) -> bool {
    let old = unlooked(root) || (!no_daemon && limited(root));
    if old {
        squeal_store::unsynced();
    }
    !old
}

impl Look {
    /// The first line of a text.
    pub(crate) fn lead(self, out: &mut dyn io::Write) {
        if !self.synced {
            let _ = writeln!(out, "No verdict: {UNSYNCED}.");
        }
    }
    /// The same in a JSON report, by the names that `selection` has for it.
    pub(crate) fn tell(self, report: &mut Value) {
        if !self.synced {
            super::insert(report, "result", "none");
            super::insert(report, "reason", REASON);
        }
    }
    /// The exit code of a command that has no other complaint.
    pub(crate) fn code(self, code: u8) -> u8 {
        match code {
            0 if !self.synced && !self.busy => 3,
            code => code,
        }
    }
}

/// Whether the results can be older than the last edit.
#[derive(PartialEq)]
enum Edits {
    Seen,
    /// The daemon is in one step for a second and longer (`Blind::Busy`, 032-1273),
    /// or it lives and has no time to say.
    Comparing,
    Unseen,
}
impl Edits {
    fn of(answer: &Value) -> Self {
        if failed(answer) {
            Self::Unseen
        } else if stuck(answer) {
            Self::Comparing
        } else {
            Self::Seen
        }
    }
}

fn unseen(cwd: &Path, resume: bool) -> Option<Edits> {
    let root = squeal_store::layout::find_worktree_root(cwd)?;
    let end = Instant::now() + LOOK;
    let mut live = None;
    if before_first_look(&root, end, &mut live, resume) {
        return Some(Edits::Unseen);
    }
    if !limited(&root) {
        // The wait for the first look took none of this: an answer needs time
        // of its own, inside that of the command.
        let by = end.min(Instant::now() + SETTLE);
        let seen = live?.and_then(|live| told(&live, by, end));
        return Some(match seen {
            Ok(seen) => Edits::of(&seen),
            // It listens, and has no time to say. The limit can have cut the
            // question short, which does not say that the daemon ended.
            Err(e) if silent(&e) && (!is_ended(&e) || cut_short(&e, by)) && listens(&root) => {
                Edits::Comparing
            }
            Err(_) => Edits::Seen,
        });
    }
    let answer = Live::connect(&root, false, end).and_then(|(live, _)| live.status(true, end));
    // Whatever the reason: without an answer nobody has looked.
    Some(match answer {
        Ok(seen) if !failed(&seen) => Edits::Seen,
        _ => Edits::Unseen,
    })
}

/// What the daemon knows of the edits, after another look if it owes one.
/// `by`: for what it knows now.
fn told(live: &Live, by: Instant, end: Instant) -> io::Result<Value> {
    let seen = ask(live, by)?;
    if !failed(&seen) && seen["missed"].as_bool() != Some(true) {
        return Ok(seen);
    }
    let next = live.status(true, end);
    // The look can be over before the listing that follows it.
    let next = next.or_else(|_| ask(live, Instant::now() + ANSWER));
    Ok(next.unwrap_or(seen))
}

/// The daemon answers four at a time and refuses the next one unread.
fn ask(live: &Live, end: Instant) -> io::Result<Value> {
    loop {
        match live.status(false, end) {
            Err(e) if e.kind() == io::ErrorKind::WouldBlock && Instant::now() + AGAIN < end => {
                std::thread::sleep(AGAIN);
            }
            answer => return answer,
        }
    }
}

/// Why the daemon has not compared the files with its results (032-1267).
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Blind {
    /// Its last comparison failed.
    Failed,
    /// It has been in one step for a while. Git can hang, or a large project
    /// on a loaded computer takes its time: nobody can tell before git's limit.
    Busy,
}

/// At the end of a status that proved nothing. `refreshed`: it had an answer
/// after a look.
pub(super) fn blind(live: &Live, refreshed: bool) -> Option<Blind> {
    let seen = ask(live, Instant::now() + ANSWER).ok()?;
    let blind = if failed(&seen) {
        Blind::Failed
    } else if !refreshed && stuck(&seen) {
        Blind::Busy
    } else {
        return None;
    };
    squeal_store::unsynced();
    Some(blind)
}

/// The daemon answers that git, say, gave it none, so it has not looked
/// either (032-1267). A runner that cannot list is an answer: its files wait,
/// with the reason, and the others are as current as they say.
fn failed(seen: &Value) -> bool {
    seen["lookFailed"].as_bool() == Some(true)
}

fn stuck(seen: &Value) -> bool {
    seen["stuck"].as_bool() == Some(true)
}

/// Waits for the first look of a daemon that began just now. One that ended
/// before it has left the mark, and nobody waits for that. `found` is a daemon
/// that lives, or why it gave no answer.
fn before_first_look(
    root: &Path,
    end: Instant,
    found: &mut Option<io::Result<Live>>,
    resume: bool,
) -> bool {
    let settled = end - LOOK + SETTLE;
    loop {
        let by = end.min(Instant::now() + ANSWER);
        let answer = if resume {
            Live::observe(root, by)
        } else {
            Live::connect(root, false, by)
        };
        let waits = match answer {
            Err(e) if gone(&e) => return unlooked(root),
            Err(e) if starting(&e) => true,
            // It refused, as others ask at the same time.
            Err(e) if is_busy(&e) && Instant::now() + AGAIN < settled => true,
            answer => {
                *found = Some(answer.map(|(live, _)| live));
                unlooked(root)
            }
        };
        if !waits || Instant::now() + AGAIN >= end {
            return waits;
        }
        std::thread::sleep(AGAIN);
    }
}

/// A read-only export also works without a daemon. Do not send passes the
/// first clone writer is about to revoke to another clone.
pub(crate) fn upgrading(root: &Path) -> bool {
    tells(root, |s, _, common| {
        squeal_daemon::results::pending_upgrade(s, common)
    })
    .unwrap_or(false)
}

/// Whether a pass over the disk or the one-time store upgrade is still owed.
pub(crate) fn unlooked(root: &Path) -> bool {
    tells(root, |s, id, common| {
        Ok(repos::unlooked(s, id)? || squeal_daemon::results::pending_upgrade(s, common)?)
    })
    .unwrap_or(false)
}

/// Whether the daemon works without a file watch. Its own note says so, for as
/// long as it lasts.
pub(crate) fn limited(root: &Path) -> bool {
    let noted = |s: &Snapshot<'_>, id: &str| Ok(daemon_notes(s, id)?.iter().any(is_limit));
    tells(root, |s, id, _| noted(s, id)).unwrap_or(false)
}

/// What the store says of this worktree's daemon.
fn tells(
    root: &Path,
    read: impl Fn(&Snapshot<'_>, &str, &Path) -> Result<bool, StoreError>,
) -> Option<bool> {
    let wait = Duration::from_millis(500);
    let options = ReadOptions {
        retry: wait,
        busy_timeout: wait,
    };
    let id = worktree_id_for(root).ok()?;
    let common = squeal_store::layout::resolve_common_dir(root).ok()??;
    let store = squeal_store::layout::StorePaths::of(&common).store;
    match read_with(&store, StoreKind::Main, options, |s| read(s, &id, &common)) {
        Ok(told) => Some(told),
        // Nobody knows: ask the daemon.
        Err(StoreError::Busy { .. }) => Some(true),
        Err(_) => None,
    }
}

pub(crate) fn is_limit(note: &Value) -> bool {
    note["topic"].as_str() == Some("watch-limit")
}
