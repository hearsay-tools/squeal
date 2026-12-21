//! 032-373 (decision 18549, 011 C9): the notice names only a remedy that lifts the stop. A held
//! stop names only an explicit start; an ordinary one a hook at the next edit or an explicit
//! start; no stop, a voided one or a start under way keeps the next hook. The stop is read as
//! status reads it: the mark beside the lock, else the legacy `meta` row.

use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::Connection;
use squeal_presence::lock_file_for;
use squeal_store::layout::resolve_common_dir;

use super::wal::scratch;
use super::{no_daemon_notice_with, worktree_id_for};

const NOW: f64 = 100_000.0;
const HOOK: &str = "; the next hook or `squeal start` brings them up to date.";
const EDIT: &str = "; a hook at the next edit or `squeal start` brings them up to date.";
const START: &str = "; only `squeal start` brings them up to date.";

/// A scratch worktree whose cache holds `gone.ts`, so the notice always has a change to name.
struct Tree {
    root: PathBuf,
    writer: Connection,
}

impl Tree {
    fn new(name: &str) -> Self {
        let (root, writer) = scratch(&format!("stopped-{name}"));
        Self { root, writer }
    }

    fn id(&self) -> String {
        worktree_id_for(&self.root).unwrap()
    }

    /// `<lockFile><suffix>`, the lock found by the common dir as a worktree with no row finds it.
    fn mark(&self, suffix: &str) -> PathBuf {
        let common = resolve_common_dir(&self.root).unwrap().unwrap();
        let lock = lock_file_for(common.to_str().unwrap(), &self.id());
        fs::create_dir_all(lock.parent().unwrap()).unwrap();
        let mut path = lock.into_os_string();
        path.push(suffix);
        PathBuf::from(path)
    }

    fn stop(&self, body: &str) {
        fs::write(self.mark(".stopped"), body).unwrap();
    }

    fn legacy(&self, body: &str) {
        self.writer
            .execute(
                "INSERT INTO meta VALUES (?1, ?2)",
                (format!("daemon-stopped:{}", self.id()), body),
            )
            .unwrap();
    }

    /// The notice with `command`, git listing nothing.
    fn notice_as(&self, command: &str) -> String {
        let notice = no_daemon_notice_with(&self.root, NOW, &command.into(), |_| Some(vec![]));
        notice.expect("a change to name").to_string()
    }

    fn notice(&self) -> String {
        self.notice_as("squeal")
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn ends(notice: &str, tail: &str) {
    assert!(
        notice.ends_with(tail),
        "{notice:?} does not end with {tail:?}"
    );
}

#[test]
fn no_mark_names_the_next_hook() {
    let tree = Tree::new("none");
    let expected = concat!(
        "No daemon is running for this worktree, so these results are as of revision 0, ",
        "before changes on disk to 1 file (gone.ts); the next hook or `squeal start` brings ",
        "them up to date."
    );
    assert_eq!(tree.notice(), expected);
}

#[test]
fn a_held_stop_names_only_start() {
    let tree = Tree::new("held");
    tree.stop(r#"{"at":50,"untilStart":true}"#);
    let expected = concat!(
        "No daemon is running for this worktree, so these results are as of revision 0, ",
        "before changes on disk to 1 file (gone.ts); only `squeal start` brings them up to ",
        "date."
    );
    let notice = tree.notice();
    assert_eq!(notice, expected);
    assert!(!notice.contains("hook"), "{notice}");
}

#[test]
fn an_ordinary_stop_needs_a_hook_at_an_edit_or_start() {
    let tree = Tree::new("ordinary");
    tree.stop(r#"{"at":50,"tree":"print"}"#);
    ends(&tree.notice(), EDIT);
}

#[test]
fn the_custom_command_is_named() {
    let tree = Tree::new("command");
    tree.stop(r#"{"at":50,"untilStart":true}"#);
    ends(
        &tree.notice_as("pnpm exec squeal"),
        "; only `pnpm exec squeal start` brings them up to date.",
    );
    tree.stop(r#"{"at":50}"#);
    ends(
        &tree.notice_as("pnpm exec squeal"),
        "; a hook at the next edit or `pnpm exec squeal start` brings them up to date.",
    );
}

#[test]
fn a_legacy_row_holds_when_no_file_mark_is_read() {
    let tree = Tree::new("legacy");
    tree.legacy(r#"{"at":50,"untilStart":true}"#);
    ends(&tree.notice(), START);
    // The file mark comes first, as status reads it.
    tree.stop(r#"{"at":60}"#);
    ends(&tree.notice(), EDIT);
}

#[test]
fn an_unreadable_mark_falls_back_to_the_legacy_row_then_to_no_stop() {
    let tree = Tree::new("unreadable");
    tree.stop("not json");
    ends(&tree.notice(), HOOK);
    tree.stop(r#"{"at":"50","untilStart":true}"#);
    ends(&tree.notice(), HOOK);
    tree.legacy(r#"{"at":50}"#);
    ends(&tree.notice(), EDIT);
    fs::remove_file(tree.mark(".stopped")).unwrap();
    fs::create_dir(tree.mark(".stopped")).unwrap();
    ends(&tree.notice(), EDIT);
}

#[test]
fn a_heartbeat_after_an_ordinary_stop_voids_it_not_a_held_one() {
    let tree = Tree::new("voided");
    // The last heartbeat at 99,000, down at `NOW` (interval 100 ms).
    let common = resolve_common_dir(&tree.root).unwrap().unwrap();
    tree.writer
        .execute(
            "INSERT INTO worktrees VALUES (?1, 'root', ?2, 1, 0, 'socket', 0, 99000, 100, 'v')",
            (tree.id(), common.to_str().unwrap()),
        )
        .unwrap();
    tree.stop(r#"{"at":98000}"#);
    ends(&tree.notice(), HOOK);
    tree.stop(r#"{"at":99500}"#);
    ends(&tree.notice(), EDIT);
    tree.stop(r#"{"at":98000,"untilStart":true}"#);
    ends(&tree.notice(), START);
}

#[test]
fn a_start_under_way_wins_over_either_stop() {
    let tree = Tree::new("spawned");
    // A hook's spawn within the grace, no heartbeat since: a start is under way.
    fs::write(
        tree.mark(".spawned"),
        format!(r#"{{"at":{}}}"#, NOW - 1_000.0),
    )
    .unwrap();
    tree.stop(r#"{"at":50,"untilStart":true}"#);
    ends(&tree.notice(), HOOK);
    tree.stop(r#"{"at":50}"#);
    ends(&tree.notice(), HOOK);
    // Past the grace the spawn no longer counts and the stop holds again.
    fs::write(tree.mark(".spawned"), r#"{"at":1000}"#).unwrap();
    ends(&tree.notice(), EDIT);
}

#[cfg(target_os = "linux")]
#[test]
fn a_live_start_mark_wins_over_a_held_stop() {
    let tree = Tree::new("starting");
    tree.stop(r#"{"at":50,"untilStart":true}"#);
    let mark = |start: &str| {
        let body = format!(r#"{{"pid":{},"startTime":{start}}}"#, std::process::id());
        fs::write(tree.mark(".starting"), body).unwrap();
    };
    mark(&own_start_time());
    ends(&tree.notice(), HOOK);
    // A mark whose start time names no live process is no start.
    mark("1");
    ends(&tree.notice(), START);
}

/// Field 22 of `/proc/self/stat`, after the command's closing parenthesis.
#[cfg(target_os = "linux")]
fn own_start_time() -> String {
    let stat = fs::read_to_string(Path::new("/proc/self/stat")).unwrap();
    let after = &stat[stat.rfind(')').unwrap() + 2..];
    after.split(' ').nth(19).unwrap().to_owned()
}
