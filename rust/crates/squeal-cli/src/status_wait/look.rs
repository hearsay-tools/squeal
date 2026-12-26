//! 032-916: the system refuses the daemon a file watch, so an edit that no hook
//! named is news to it only every 30 s. A command that prints stored results
//! asks it to look first, or it calls a result current that an edit has outdated.
//! A look that fails or does not end in time leaves no result current.
use super::live::Live;
use squeal_json::Value;
use squeal_sections::daemon_notes::daemon_notes;
use squeal_store::{ReadOptions, StoreError, StoreKind, layout::worktree_id_for, read_with};
use std::{
    io,
    path::Path,
    time::{Duration, Instant},
};

/// For the look at all files, and for the first listing after a change.
const LOOK: Duration = Duration::from_secs(2);

/// Why a named status without a verdict says so in JSON.
pub(super) const REASON: &str = "unsynced";
/// The same in its text.
pub(super) const UNSYNCED: &str = "the daemon has not stored its pass over the latest edits";

/// Whether the store has all edits, as far as a command can know it.
#[derive(Clone, Copy)]
#[must_use]
pub(crate) struct Look {
    synced: bool,
}

/// Before a command reads the store.
pub(crate) fn first(cwd: &Path) -> Look {
    let synced = !unseen(cwd).unwrap_or(false);
    if !synced {
        squeal_store::unsynced();
    }
    Look { synced }
}

/// For a status whose own `Refresh` got no answer.
pub(super) fn confirmed(root: &Path) -> bool {
    let limited = limited(root);
    if limited {
        squeal_store::unsynced();
    }
    !limited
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
            0 if !self.synced => 3,
            code => code,
        }
    }
}

/// Whether the results can be older than the last edit.
fn unseen(cwd: &Path) -> Option<bool> {
    let root = squeal_store::layout::find_worktree_root(cwd)?;
    if !limited(&root) {
        return Some(false);
    }
    let end = Instant::now() + LOOK;
    let answer = Live::connect(&root, false, end).and_then(|(live, _)| live.status(true, end));
    // Whatever the reason: without an answer nobody has looked.
    Some(answer.is_err())
}

/// Whether the daemon works without a file watch.
pub(crate) fn limited(root: &Path) -> bool {
    noted(root).unwrap_or(false)
}

/// The daemon's own note says so, for as long as it lasts.
fn noted(root: &Path) -> Option<bool> {
    let wait = Duration::from_millis(500);
    let options = ReadOptions {
        retry: wait,
        busy_timeout: wait,
    };
    let id = worktree_id_for(root).ok()?;
    let common = squeal_store::layout::resolve_common_dir(root).ok()??;
    let store = squeal_store::layout::StorePaths::of(&common).store;
    match read_with(&store, StoreKind::Main, options, |s| daemon_notes(s, &id)) {
        Ok(notes) => Some(notes.iter().any(is_limit)),
        // Nobody knows: ask the daemon.
        Err(StoreError::Busy { .. }) => Some(true),
        Err(_) => None,
    }
}

pub(crate) fn is_limit(note: &Value) -> bool {
    note["topic"].as_str() == Some("watch-limit")
}
