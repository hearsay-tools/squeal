//! `flags-files.ts` (spec 014 D7, the files): a socket no live daemon of its id holds, a pool
//! mark past its freshness, and, for `--full`, the files whose lock the OS frees, counted by
//! kind. Each is read by `readdir` and `lstat` alone; nothing here removes a file.

use std::fs;
use std::os::unix::fs::MetadataExt;

use squeal_json::JsString;
use squeal_text::words::shell_word;

use crate::js::string_to_number;
use crate::model::path::join;
use crate::model::reads::{names, pool_dirs};
use crate::model::types::{PsPlaces, PsUnknown};

use super::model::{PsFileFlag, PsModel, PsUnflaggedFiles};
use super::units::date_of;

/// `SLOT_WAITER_FRESH_MS` (`slow/slot-files.ts`).
const SLOT_WAITER_FRESH_MS: f64 = 30_000.0;

/// `FileFindings`.
pub(super) struct FileFindings {
    pub files: Vec<PsFileFlag>,
    pub unflagged: Vec<PsUnflaggedFiles>,
    pub unknown: Vec<PsUnknown>,
}

/// `fileFlags(model)`. `Err`: a file time `toISOString` cannot hold.
pub(super) fn file_flags(model: &PsModel<'_>) -> Result<FileFindings, String> {
    let mut unknown = Vec::new();
    let mut files = stale_sockets(model, &mut unknown)?;
    files.extend(stale_pool_marks(model)?);
    Ok(FileFindings {
        files,
        unflagged: unflagged(model),
        unknown,
    })
}

fn rm(path: &str) -> JsString {
    let mut command = JsString::from("rm ");
    command.push_js(&shell_word(&JsString::from(path)));
    command
}

fn stale_sockets(
    model: &PsModel<'_>,
    unknown: &mut Vec<PsUnknown>,
) -> Result<Vec<PsFileFlag>, String> {
    let mut flags = Vec::new();
    for socket in &model.discovery.sockets {
        if socket.daemon_pid.is_some() {
            continue;
        }
        if socket.listening == Some(true) {
            let why = format!(
                "a process listens at it, but no daemon of worktree {} was found",
                socket.worktree_id
            );
            unknown.push(PsUnknown::new(format!("socket {}", socket.path), why));
            continue;
        }
        flags.push(PsFileFlag {
            flag: "stale-socket",
            reason: format!(
                "no live daemon of worktree {} holds its lock; changed {}",
                socket.worktree_id,
                date_of(socket.mtime_ms)?
            ),
            path: socket.path.clone(),
            count: 1.0,
            bytes: 0.0,
            command: rm(&socket.path),
        });
    }
    Ok(flags)
}

/// `MARK`: `/^pool\.mark\.(?:exec\.)?[^.]+$/`.
fn is_mark(name: &str) -> bool {
    let Some(rest) = name.strip_prefix("pool.mark.") else {
        return false;
    };
    let rest = rest
        .strip_prefix("exec.")
        .filter(|r| no_dot(r))
        .unwrap_or(rest);
    no_dot(rest)
}

fn no_dot(text: &str) -> bool {
    !text.is_empty() && !text.contains('.')
}

/// `lstatOrNull(path)`'s mtime in ms and size, for a regular file only.
fn file_stat(path: &str) -> Option<(f64, f64)> {
    let meta = fs::symlink_metadata(path).ok()?;
    if !meta.file_type().is_file() {
        return None;
    }
    // `Stats#mtimeMs`: seconds and nanoseconds as a double of milliseconds.
    let mtime = meta.mtime() as f64 * 1000.0 + meta.mtime_nsec() as f64 / 1e6;
    Some((mtime, meta.size() as f64))
}

fn stale_pool_marks(model: &PsModel<'_>) -> Result<Vec<PsFileFlag>, String> {
    let mut flags = Vec::new();
    for dir in pool_dirs(model.places) {
        for name in names(&dir) {
            if !is_mark(&name) {
                continue;
            }
            let path = join(&[&dir, &name]);
            let Some((mtime, size)) = file_stat(&path) else {
                continue;
            };
            if model.now - mtime <= SLOT_WAITER_FRESH_MS {
                continue;
            }
            flags.push(PsFileFlag {
                flag: "stale-pool-mark",
                reason: format!(
                    "unchanged since {}; readers skip a mark older than {} s",
                    date_of(mtime)?,
                    squeal_json::number(SLOT_WAITER_FRESH_MS / 1000.0)
                ),
                command: rm(&path),
                path,
                count: 1.0,
                bytes: size,
            });
        }
    }
    Ok(flags)
}

/// `lockFileWorktreeId`: `/^([0-9a-f]{16})\.sqlite$/`.
pub(super) fn lock_file_worktree_id(name: &str) -> Option<&str> {
    name.strip_suffix(".sqlite").filter(|id| is_id(id))
}

/// `socketWorktreeId`: `/^squeal-([0-9a-f]{16})\.sock$/`.
pub(super) fn socket_worktree_id(name: &str) -> Option<&str> {
    name.strip_prefix("squeal-")
        .and_then(|rest| rest.strip_suffix(".sock"))
        .filter(|id| is_id(id))
}

fn is_id(text: &str) -> bool {
    text.len() == 16
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// `WAITER_LOCK`: `/^waiter-.+\.sqlite$/`; `.` is any character but a line terminator.
fn is_waiter_lock(name: &str) -> bool {
    name.strip_prefix("waiter-")
        .and_then(|rest| rest.strip_suffix(".sqlite"))
        .is_some_and(|mid| !mid.is_empty() && !mid.contains(['\n', '\r', '\u{2028}', '\u{2029}']))
}

/// `PERMIT`: `/^pool\.(\d+)\.lock$/`'s index.
fn permit_index(name: &str) -> Option<&str> {
    name.strip_prefix("pool.")
        .and_then(|rest| rest.strip_suffix(".lock"))
        .filter(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit()))
}

/// The store's lock directory: `<commonDir>/squeal/locks`.
fn locks_dir(common_dir: &str) -> String {
    join(&[common_dir, "squeal", "locks"])
}

/// D7's last paragraph, for `--full`: the files that never get a flag, by kind.
fn unflagged(model: &PsModel<'_>) -> Vec<PsUnflaggedFiles> {
    let mut counts = [0.0_f64; 4];
    let mut common_dirs: Vec<&str> = Vec::new();
    let dirs = model
        .discovery
        .daemons
        .iter()
        .map(|d| d.common_dir.as_deref())
        .chain([model.places.common_dir.as_deref()]);
    for dir in dirs.flatten() {
        if !common_dirs.contains(&dir) {
            common_dirs.push(dir);
        }
    }
    for dir in common_dirs {
        for name in names(&locks_dir(dir)) {
            if lock_file_worktree_id(&name).is_some() {
                counts[0] += 1.0;
            } else if is_waiter_lock(&name) {
                counts[1] += 1.0;
            }
        }
    }
    for dir in pool_dirs(model.places) {
        for name in names(&dir) {
            if permit_index(&name).is_some_and(|i| string_to_number(i) >= model.pool.pool.slots) {
                counts[2] += 1.0;
            }
        }
    }
    for dir in session_dirs(model.places) {
        counts[3] += names(&dir).len() as f64;
    }
    ["lock", "waiter-lock", "surplus-permit", "session-root"]
        .into_iter()
        .zip(counts)
        .filter(|(_, n)| *n != 0.0)
        .map(|(kind, count)| PsUnflaggedFiles { kind, count })
        .collect()
}

/// The session roots' directories.
fn session_dirs(places: &PsPlaces) -> Vec<String> {
    let user = format!("squeal-{}", squeal_json::number(places.uid));
    let mut dirs = vec![join(&[&places.temp_dir, &user, "squeal-sessions"])];
    if let Some(runtime) = &places.runtime_dir {
        dirs.push(join(&[runtime, "squeal-sessions"]));
    }
    dirs
}
