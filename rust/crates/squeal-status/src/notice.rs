//! The no-daemon notice (`noDaemonNotice`, `statusLead` and `staleness` in
//! `src/cli/status-stale.ts`, spec 026 D2.4): with no daemon validating the worktree, one line
//! naming what changed since the last pass saw it: the commit at `HEAD`, and files whose stat
//! differs from the daemon's cache (`file_hashes`) or that `git status` lists and the cache does
//! not hold. `squeal status` leads its text with it and `squeal code` its report. Its remedy
//! follows the stop (032-373, decision 18549): see [`advice`].

use std::ffi::OsStr;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::time::Duration;

use squeal_exec::{Call, Collected, Env, Policy, collect};
use squeal_json::{JsString, Value};
use squeal_keys::js::{compare_utf16, stat_ms};
use squeal_presence::{System, daemon_view, read_git_head};
use squeal_store::layout::{StorePaths, find_worktree_root, resolve_common_dir, worktree_id_for};
use squeal_store::repos::{latest_revision, worktree, worktree_liveness};
use squeal_store::{Row, Snapshot, StoreError, StoreKind, Stored};
use squeal_text::words::{PATHS_NAMED, list_paths, plural};
use squeal_text::zone::utc_time_text;

use crate::timing;

mod advice;
mod edited;
use advice::Advice;
pub use edited::edited_on_disk;

/// `STALE_GIT_TIMEOUT_MS`: past it, no notice; unknown is not stale.
pub const STALE_GIT_TIMEOUT: Duration = Duration::from_millis(1_000);

/// `git status`'s fixed argv.
const GIT_STATUS_ARGS: [&str; 5] = [
    "status",
    "--porcelain=v1",
    "-z",
    "--untracked-files=all",
    "--ignore-submodules=all",
];

/// `REPOSITORY_VARIABLES`: what would point git at another repository than the worktree.
const REPOSITORY_VARIABLES: [&str; 5] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_COMMON_DIR",
    "GIT_OBJECT_DIRECTORY",
];

/// `noDaemonNotice(cwd, now, command)`: the notice, or `None` when a daemon validates, nothing
/// changed, or the store gives no answer (one read, retried while busy, as `withStatusStore`
/// with `CLI_READ_RETRY_MS`).
pub fn no_daemon_notice(cwd: &Path, now: f64, command: &JsString) -> Option<JsString> {
    no_daemon_notice_with(cwd, now, command, git_status_paths)
}

fn no_daemon_notice_with(
    cwd: &Path,
    now: f64,
    command: &JsString,
    git: impl FnOnce(&Path) -> Option<Vec<String>>,
) -> Option<JsString> {
    let root = find_worktree_root(cwd)?;
    let common = resolve_common_dir(&root).ok().flatten()?;
    let paths = StorePaths::of(&common);
    let id = worktree_id_for(&root).ok()?;
    let baseline = timing::read(&paths.store, StoreKind::Main, |s| {
        baseline(s, &id, &common, now)
    })
    .ok()??;
    // The collector may wait indefinitely after SIGTERM. Never pin the WAL across it.
    let listed = git(&root)?;
    staleness(&root, &baseline, &listed, command)
}

/// `statusLead(result, cwd, now, command)`: the notice and a line break while the snapshot is
/// available and its daemon is not alive, else empty.
pub fn status_lead(
    result: &squeal_json::Object,
    cwd: &Path,
    now: f64,
    command: &JsString,
) -> JsString {
    let available = result.get("available").and_then(Value::as_bool) == Some(true);
    let alive = result
        .get("daemon")
        .and_then(|d| d.get("state"))
        .and_then(Value::as_str)
        == Some("alive");
    if !available || alive {
        return JsString::new();
    }
    match no_daemon_notice(cwd, now, command) {
        Some(notice) => squeal_text::js![notice, "\n"],
        None => JsString::new(),
    }
}

/// A `file_hashes` row's stat (`FileHashRecord`).
struct Cached {
    path: String,
    mtime_ms: f64,
    ctime_ms: f64,
    size: f64,
    inode: f64,
}

/// Facts from one read attempt, without retaining the revision's change list.
struct Baseline {
    cached: Vec<Cached>,
    head: Option<String>,
    revision: Option<(i64, i64)>, // number, created_at
    advice: Advice,
}

fn baseline(
    s: &Snapshot<'_>,
    id: &str,
    common: &Path,
    now: f64,
) -> Result<Option<Baseline>, StoreError> {
    let row = worktree(s, id)?;
    if worktree_liveness(row.as_ref(), now).is_alive() {
        return Ok(None);
    }
    let cached = file_hashes(s, id)?;
    if cached.is_empty() {
        return Ok(None);
    }
    // The daemon as status reads it, in this same snapshot: its stop and any start under way.
    let view = daemon_view(s, id, now, row.as_ref(), Some(common), &System)?;
    let latest = latest_revision(s, id)?;
    let commit = squeal_states::header::revision_commit(s, id, latest.as_ref())?;
    // Revision 0 (row 026-w2-r3): the `HEAD` the start scan saw.
    let head = match (&commit, &latest) {
        (Some(commit), _) => commit
            .get("head")
            .and_then(Value::as_str)
            .map(str::to_owned),
        (None, Some(latest)) => latest.head.clone(),
        (None, None) => last_scanned_head(s, id)?,
    };
    Ok(Some(Baseline {
        cached,
        head,
        revision: latest.map(|r| (r.number, r.created_at)),
        advice: Advice::of(&view),
    }))
}

/// `staleness`: compare the saved baseline with the worktree after git returns.
fn staleness(
    root: &Path,
    baseline: &Baseline,
    listed: &[String],
    command: &JsString,
) -> Option<JsString> {
    let head = read_git_head(root).ok()?;
    let changed = changed_paths(root, &baseline.cached, listed);
    let mut what: Vec<JsString> = Vec::new();
    if let (Some(was), Some(head)) = (&baseline.head, &head)
        && head != was
    {
        let short: String = head.chars().take(7).collect();
        what.push(format!("the commit now at HEAD ({short})").into());
    }
    if !changed.is_empty() {
        let named: Vec<JsString> = changed.iter().map(JsString::from).collect();
        #[allow(clippy::cast_precision_loss)]
        let count = changed.len() as f64;
        what.push(squeal_text::js![
            "changes on disk to ",
            plural(count, "file"),
            " (",
            list_paths(&named, PATHS_NAMED),
            ")"
        ]);
    }
    if what.is_empty() {
        return None;
    }
    let revision = match baseline.revision {
        None => "0".to_owned(),
        #[allow(clippy::cast_precision_loss)]
        Some((number, created_at)) => format!("{number} ({})", utc_time_text(created_at as f64)),
    };
    Some(squeal_text::js![
        "No daemon is running for this worktree, so these results are as of revision ",
        revision,
        ", before ",
        squeal_text::js::join(&what, " and "),
        "; ",
        baseline.advice.remedy(command),
        " brings them up to date."
    ])
}

/// The stat's columns of a `file_hashes` row.
const COLUMNS: [&str; 5] = ["path", "mtime_ms", "ctime_ms", "size", "inode"];

/// `store.fileHashes.list(id)`, the stat of each, by path.
fn file_hashes(s: &Snapshot<'_>, id: &str) -> Result<Vec<Cached>, StoreError> {
    let rows = s.select(
        "file_hashes",
        &COLUMNS,
        "WHERE worktree_id = ?1 ORDER BY path",
        [id],
    )?;
    Ok(rows.iter().map(cached).collect())
}

fn cached(row: &Row) -> Cached {
    let real = |v: Option<&Stored>| match v {
        Some(Stored::Real(x)) => *x,
        #[allow(clippy::cast_precision_loss)]
        Some(Stored::Integer(n)) => *n as f64,
        _ => f64::NAN,
    };
    let path = row.get("path").and_then(Stored::as_text);
    Cached {
        path: path.unwrap_or_default().to_owned(),
        mtime_ms: real(row.get("mtime_ms")),
        ctime_ms: real(row.get("ctime_ms")),
        size: real(row.get("size")),
        inode: real(row.get("inode")),
    }
}

/// `lastScannedHead`: the `HEAD` the last finished start scan saw; `None` when none is
/// recorded, its start time is not a finite number, or `HEAD` was unborn then.
fn last_scanned_head(s: &Snapshot<'_>, id: &str) -> Result<Option<String>, StoreError> {
    let marker = s
        .meta(&format!("daemon-bootstrapped:{id}"))?
        .unwrap_or_default();
    let mut parts = marker.split(' ');
    let started = parts.next().unwrap_or("");
    let finite =
        !started.is_empty() && squeal_keys::js_number::string_to_number(started).is_finite();
    Ok(parts
        .next()
        .filter(|head| finite && !head.is_empty())
        .map(str::to_owned))
}

/// `changedPaths`: each cached path whose stat moved, then each listed path the cache does not
/// hold that is on disk, in JavaScript's sort order (UTF-16 code units).
fn changed_paths(root: &Path, cached: &[Cached], listed: &[String]) -> Vec<String> {
    let mut changed: Vec<String> = cached
        .iter()
        .filter(|c| !seen(Some(c), root, &c.path))
        .map(|c| c.path.clone())
        .collect();
    changed.extend(
        listed
            .iter()
            .filter(|path| !cached.iter().any(|c| &c.path == *path) && !seen(None, root, path))
            .cloned(),
    );
    changed.sort_by(|a, b| compare_utf16(a, b));
    changed
}

/// `seen(record, root, path)`: the cache holds `path` as it is on disk; a file gone is seen when
/// the cache has none.
fn seen(record: Option<&Cached>, root: &Path, path: &str) -> bool {
    let Ok(stat) = std::fs::symlink_metadata(root.join(path)) else {
        return record.is_none();
    };
    let Some(r) = record else {
        return false;
    };
    #[allow(clippy::cast_precision_loss)]
    let (size, inode) = (stat.size() as f64, stat.ino() as f64);
    r.mtime_ms == stat_ms(stat.mtime(), stat.mtime_nsec())
        && r.ctime_ms == stat_ms(stat.ctime(), stat.ctime_nsec())
        && r.size == size
        && r.inode == inode
}

/// `gitStatusPaths(root)`: the paths `git status` lists, untracked ones included; `None` when
/// git fails, is not done within [`STALE_GIT_TIMEOUT`] (then sent `SIGTERM`) or writes more than
/// Node's default `maxBuffer` (1 MiB over stdout and stderr together), as `spawnSync` read as
/// `status === 0` answers (`squeal-exec`'s `Policy::spawn_sync`). No path goes to git: its argv
/// is fixed.
fn git_status_paths(root: &Path) -> Option<Vec<String>> {
    git_status_paths_with(root, OsStr::new("git"), STALE_GIT_TIMEOUT)
}

/// [`git_status_paths`] with the program and the deadline given, for the tests.
fn git_status_paths_with(root: &Path, git: &OsStr, timeout: Duration) -> Option<Vec<String>> {
    let policy = Policy::spawn_sync(timeout);
    git_answer(&collect_git(root, git, &policy), &policy)
}

/// Runs `git status` with its fixed argv in `root`, the repository variables removed and
/// `GIT_OPTIONAL_LOCKS=0`; `Err` when it cannot be started.
fn collect_git(root: &Path, git: &OsStr, policy: &Policy) -> io::Result<Collected> {
    let args = GIT_STATUS_ARGS.map(OsStr::new);
    let call = Call {
        program: git,
        args: &args,
        cwd: Some(root),
        env: Env::Inherit {
            set: &[("GIT_OPTIONAL_LOCKS", "0")],
            remove: &REPOSITORY_VARIABLES,
        },
    };
    collect(&call, policy)
}

/// The paths of what [`collect_git`] read, when `policy`'s Node call answers (`status === 0`
/// for `spawnSync`), its stdout decoded as `utf8` decodes it.
fn git_answer(collected: &io::Result<Collected>, policy: &Policy) -> Option<Vec<String>> {
    let stdout = collected.as_ref().ok()?.output(policy.node)?;
    Some(parse_porcelain(&String::from_utf8_lossy(stdout)))
}

/// `splitNul` and the path of each `-z` porcelain entry; a rename or copy is followed by its
/// source field, which is not a path on disk.
fn parse_porcelain(output: &str) -> Vec<String> {
    let mut fields: Vec<&str> = output.split('\0').collect();
    if fields.last() == Some(&"") {
        fields.pop();
    }
    let mut paths = Vec::new();
    let mut i = 0;
    while i < fields.len() {
        let field = fields[i];
        // `field.slice(3)`: the first three units are the ASCII status and a space.
        paths.push(field.get(3..).unwrap_or("").to_owned());
        if field.starts_with('R') || field.starts_with('C') {
            i += 1;
        }
        i += 1;
    }
    paths
}

#[cfg(test)]
mod stopped;
#[cfg(test)]
mod wal;

#[cfg(test)]
mod tests {
    use super::{collect_git, git_answer, git_status_paths_with, parse_porcelain};
    use squeal_exec::Policy;
    use std::ffi::OsStr;
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;
    use std::sync::{PoisonError, RwLock};
    use std::time::{Duration, Instant};

    #[test]
    fn reads_each_entry_and_skips_a_rename_source() {
        let out = " M src/a.ts\0R  new.ts\0old.ts\0?? b c.ts\0C  copy.ts\0from.ts\0";
        assert_eq!(
            parse_porcelain(out),
            ["src/a.ts", "new.ts", "b c.ts", "copy.ts"]
        );
        assert_eq!(parse_porcelain(""), Vec::<String>::new());
    }

    /// Writing a stub against starting a command (review wave-3c-r2 N2). A child forked by
    /// another test thread while a stub is still open for writing holds that descriptor until
    /// it execs, and executing the stub then fails with `ETXTBSY` ("Text file busy"): no answer.
    /// A stub is written under the write lock; every command these tests start runs under the
    /// read lock, so no fork in this process overlaps a write and the commands still run side by
    /// side. Any test here that starts a command takes the read lock.
    static FORKS: RwLock<()> = RwLock::new(());

    /// A directory of its own holding an executable `git` stub with `body` after `#!/bin/sh`.
    fn stub(name: &str, body: &str) -> (PathBuf, PathBuf) {
        let dir = std::env::temp_dir().join(format!(
            "squeal-status-notice-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let git = dir.join("git");
        let _no_fork = FORKS.write().unwrap_or_else(PoisonError::into_inner);
        std::fs::write(&git, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&git, std::fs::Permissions::from_mode(0o755)).unwrap();
        (dir, git)
    }

    /// What git's stub answered, how long the call took, and how it ended, for the failure
    /// message (review wave-3c-r2 N2): the start error, or the exit, deadline and limit.
    struct Ran {
        listed: Option<Vec<String>>,
        took: Duration,
        how: String,
    }

    fn paths(name: &str, body: &str, timeout: Duration) -> Ran {
        let (dir, git) = stub(name, body);
        let policy = Policy::spawn_sync(timeout);
        let forks = FORKS.read().unwrap_or_else(PoisonError::into_inner);
        let started = Instant::now();
        let collected = collect_git(&dir, git.as_os_str(), &policy);
        let took = started.elapsed();
        drop(forks);
        let listed = git_answer(&collected, &policy);
        let how = match &collected {
            Err(e) => format!("not started: {e} ({:?})", e.kind()),
            Ok(c) => format!(
                "{:?}, sent SIGTERM {}, timed out {}, past the limit {}, {} bytes of stdout, stderr {:?}",
                c.ended,
                c.terminated,
                c.timed_out,
                c.overflowed,
                c.stdout.len(),
                String::from_utf8_lossy(&c.stderr[..c.stderr.len().min(200)])
            ),
        };
        std::fs::remove_dir_all(&dir).unwrap();
        Ran { listed, took, how }
    }

    #[test]
    fn git_gets_the_fixed_argv_in_the_root_with_optional_locks_off() {
        let ran = paths(
            "argv",
            r#"printf ' M %s\0' "$*" "lock=$GIT_OPTIONAL_LOCKS" "dir=${GIT_DIR-unset}" "$(basename "$PWD")""#,
            Duration::from_secs(5),
        );
        let dir = format!("squeal-status-notice-argv-{}", std::process::id());
        assert_eq!(
            ran.listed.as_deref(),
            Some(
                &[
                    "status --porcelain=v1 -z --untracked-files=all --ignore-submodules=all",
                    "lock=0",
                    "dir=unset",
                    &dir,
                ]
                .map(str::to_owned)[..]
            ),
            "{}",
            ran.how
        );
    }

    #[test]
    fn output_past_one_mib_over_both_streams_is_no_answer() {
        // `spawnSync`'s default `maxBuffer` counts stdout and stderr together (review wave-3c
        // B3): 1,048,576 bytes are an answer; one more is `ENOBUFS` and `SIGTERM`, and no answer
        // while git still runs. A git that exits 0 before the `SIGTERM` lands answers in Node and
        // here alike (`status === 0`), so the stubs past the limit keep running: Node 26 gives
        // `status: null` on them every time.
        let fill = |n: usize| format!("head -c {n} /dev/zero | tr '\\0' x");
        let entry = r"printf '?? a\0'";
        let at = paths(
            "at-limit",
            &format!("{entry}; {} >&2", fill(1024 * 1024 - 5)),
            Duration::from_secs(5),
        );
        assert_eq!(at.listed, Some(vec!["a".to_owned()]), "{}", at.how);
        let past = paths(
            "past-limit",
            &format!("{entry}; {} >&2; sleep 5", fill(1024 * 1024 - 4)),
            Duration::from_secs(5),
        );
        assert_eq!(past.listed, None, "{}", past.how);
        assert!(
            past.took < Duration::from_secs(2),
            "{:?}, {}",
            past.took,
            past.how
        );
        let stdout = paths(
            "past-limit-stdout",
            &format!("{entry}; {}; sleep 5", fill(1024 * 1024)),
            Duration::from_secs(5),
        );
        assert_eq!(stdout.listed, None, "{}", stdout.how);
        assert!(
            stdout.took < Duration::from_secs(2),
            "{:?}, {}",
            stdout.took,
            stdout.how
        );
    }

    #[test]
    fn a_late_git_is_no_answer_at_the_deadline() {
        let ran = paths(
            "late",
            r"printf '?? a\0'; sleep 5",
            Duration::from_millis(200),
        );
        assert_eq!(ran.listed, None, "{}", ran.how);
        assert!(
            ran.took < Duration::from_secs(2),
            "{:?}, {}",
            ran.took,
            ran.how
        );
    }

    #[test]
    fn a_git_that_exits_0_on_the_deadlines_sigterm_answers() {
        // Review wave-3c-r2 B3: `spawnSync` sends `SIGTERM` at its `timeout` and waits; a git
        // that exits 0 on it gives `status: 0` and what it wrote, so the notice names it.
        let ran = paths(
            "sigterm-exit-0",
            r"trap 'exit 0' TERM; printf '?? new.ts\0'; while :; do sleep 0.05; done",
            Duration::from_millis(200),
        );
        assert_eq!(ran.listed, Some(vec!["new.ts".to_owned()]), "{}", ran.how);
        assert!(
            ran.took < Duration::from_secs(2),
            "{:?}, {}",
            ran.took,
            ran.how
        );
    }

    #[test]
    fn a_grandchild_holding_stdout_does_not_hold_the_deadline() {
        // Git exited 0; a child it left holds stdout open past the deadline: `spawnSync`'s
        // `status` is 0 and its stdout what was read by then.
        let ran = paths(
            "grandchild",
            r"sleep 3 & printf '?? a\0'",
            Duration::from_millis(200),
        );
        assert_eq!(ran.listed, Some(vec!["a".to_owned()]), "{}", ran.how);
        assert!(
            ran.took < Duration::from_secs(2),
            "{:?}, {}",
            ran.took,
            ran.how
        );
    }

    #[test]
    fn a_git_that_cannot_start_or_fails_is_no_answer() {
        let missing = OsStr::new("/nonexistent/git");
        let forks = FORKS.read().unwrap_or_else(PoisonError::into_inner);
        let listed = git_status_paths_with(&std::env::temp_dir(), missing, Duration::from_secs(1));
        drop(forks);
        assert_eq!(listed, None);
        let failed = paths(
            "failed",
            r"printf '?? a\0'; exit 128",
            Duration::from_secs(5),
        );
        assert_eq!(failed.listed, None, "{}", failed.how);
    }
}
