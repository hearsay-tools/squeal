//! 032-916: the system refuses the daemon a file watch, so an edit that no hook
//! named is news to it only every 30 s. A command that prints stored results
//! asks it to look first, or it calls a result current that an edit has outdated.
use super::live::Live;
use squeal_json::Value;
use squeal_sections::daemon_notes::daemon_notes;
use squeal_store::{ReadOptions, StoreKind, layout::worktree_id_for, read_with};
use std::{
    io,
    path::Path,
    time::{Duration, Instant},
};

/// For the look at all files, and for the first listing after a change.
const LOOK: Duration = Duration::from_secs(2);

/// Before `command` reads the store. A look that does not end in time is said.
pub(crate) fn first(cwd: &Path, stderr: &mut dyn io::Write, command: &str) {
    if let Some(why) = unseen(cwd) {
        let _ = writeln!(stderr, "squeal {command}: {why}");
    }
}

/// Why the results can be older than the last edit, if they can.
fn unseen(cwd: &Path) -> Option<&'static str> {
    let root = squeal_store::layout::find_worktree_root(cwd)?;
    if !limited(&root)? {
        return None;
    }
    let end = Instant::now() + LOOK;
    let looked = |live: Live| live.status(true, end);
    let answer = Live::connect(&root, false, end).and_then(|(live, _)| looked(live));
    let late = answer.is_err_and(|e| {
        // A daemon that is not there has its own words in the status.
        use io::ErrorKind::{TimedOut, WouldBlock};
        matches!(e.kind(), TimedOut | WouldBlock)
    });
    late.then_some(
        "the daemon still looks for new edits, so these results can be older than your last edit",
    )
}

/// The daemon's own note says so, for as long as it lasts.
fn limited(root: &Path) -> Option<bool> {
    let wait = Duration::from_millis(500);
    let options = ReadOptions {
        retry: wait,
        busy_timeout: wait,
    };
    let id = worktree_id_for(root).ok()?;
    let common = squeal_store::layout::resolve_common_dir(root).ok()??;
    let store = squeal_store::layout::StorePaths::of(&common).store;
    let notes = read_with(&store, StoreKind::Main, options, |s| daemon_notes(s, &id)).ok()?;
    Some(notes.iter().any(is_limit))
}

pub(crate) fn is_limit(note: &Value) -> bool {
    note["topic"].as_str() == Some("watch-limit")
}
