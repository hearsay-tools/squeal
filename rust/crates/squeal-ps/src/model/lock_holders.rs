//! `src/core/store/lock-holders.ts` (spec 021 D5), the part `squeal ps --locks` and the held
//! commands read: `holdersFrom`, `describeHolders` and `shortCommand`. A store's write lock is
//! SQLite's POSIX lock on byte 120 of its `-shm` file, read from `/proc/locks`; no database is
//! opened. `lockHolders` and `refusedLockHolders` (a busy store's message) are the store's, not
//! `ps`'s.

use std::path::Path;

use squeal_json::JsString;
use squeal_keys::js::{is_js_whitespace, js_trim};

use crate::js::basename;
use crate::{LockEntry, PsSource};

/// `UNIX_SHM_BASE` of `os_unix.c`: the byte of `-shm` that is the WAL write lock.
const WRITE_LOCK_BYTE: f64 = 120.0;
/// A command longer than this, in UTF-16 units, is cut.
const COMMAND_CHARS: usize = 160;
/// What a holder whose command line cannot be read is called.
const NO_COMMAND: &str = "command unknown";

/// `LockHolder`: one process that holds, or waits for, the write lock.
#[derive(Debug, Clone, PartialEq)]
pub struct LockHolder {
    pub pid: f64,
    /// The command line, shortened; cut by UTF-16 index, so it may end in a lone surrogate.
    pub command: JsString,
    pub waiting: bool,
}

/// `holdersFrom(source, databasePath)`: holders first, then waiters; `None` where the source
/// cannot be read, or the `-shm` file exists and has no key. A database without `-shm` has none.
pub fn holders_from(source: &dyn PsSource, database_path: &str) -> Option<Vec<LockHolder>> {
    let shm = format!("{database_path}-shm");
    let Some(key) = source.file_key(Path::new(&shm)) else {
        return (!Path::new(&shm).exists()).then(Vec::new);
    };
    let locks = source.locks()?;
    let entries = on_write_lock(&locks, &key);
    let held: Vec<&LockEntry> = entries
        .iter()
        .copied()
        .filter(|e| !e.blocked && e.access.as_str() == "write")
        .collect();
    let waiting: Vec<&LockEntry> = entries.iter().copied().filter(|e| e.blocked).collect();
    let mut holders = named(source, &held, false);
    holders.extend(named(source, &waiting, true));
    Some(holders)
}

/// `onWriteLock`: the POSIX locks of processes whose range covers the write-lock byte of the
/// file `key` names; by the whole key when any matches it, else by the inode alone.
fn on_write_lock<'l>(locks: &'l [LockEntry], key: &str) -> Vec<&'l LockEntry> {
    let inode = inode_of(key);
    let on_byte: Vec<&LockEntry> = locks
        .iter()
        .filter(|e| {
            e.kind == "POSIX"
                && e.pid.is_some()
                && e.range.is_some_and(|r| {
                    r.start <= WRITE_LOCK_BYTE && r.end.is_none_or(|end| end >= WRITE_LOCK_BYTE)
                })
                && inode_of(&e.file) == inode
        })
        .collect();
    let exact: Vec<&LockEntry> = on_byte.iter().copied().filter(|e| e.file == key).collect();
    if exact.is_empty() { on_byte } else { exact }
}

/// `key.slice(key.lastIndexOf(":") + 1)`.
fn inode_of(key: &str) -> &str {
    key.rfind(':').map_or(key, |at| &key[at + 1..])
}

fn named(source: &dyn PsSource, entries: &[&LockEntry], waiting: bool) -> Vec<LockHolder> {
    let mut holders: Vec<LockHolder> = Vec::new();
    for entry in entries {
        let Some(pid) = entry.pid else { continue };
        if holders.iter().any(|h| h.pid == pid) {
            continue;
        }
        let command = source
            .cmdline(pid)
            .map_or_else(|| JsString::from(NO_COMMAND), |args| short_command(&args));
        holders.push(LockHolder {
            pid,
            command,
            waiting,
        });
    }
    holders
}

/// `shortCommand(args)`: the program and each script path cut to its base name, every run of
/// JavaScript white space one space, trimmed, at most 160 UTF-16 units.
pub fn short_command(args: &[String]) -> JsString {
    let words: Vec<&str> = args
        .iter()
        .enumerate()
        .map(|(at, arg)| {
            let cut = arg.starts_with('/') && (at == 0 || is_script_path(arg));
            if cut { basename(arg) } else { arg.as_str() }
        })
        .collect();
    let mut line = String::new();
    let mut space = false;
    for c in words.join(" ").chars() {
        if is_js_whitespace(c) {
            space = true;
        } else {
            if space {
                line.push(' ');
                space = false;
            }
            line.push(c);
        }
    }
    if space {
        line.push(' ');
    }
    let line = js_trim(&line);
    if line.is_empty() {
        return JsString::from(NO_COMMAND);
    }
    let line = JsString::from(line);
    if line.len_utf16() > COMMAND_CHARS {
        let mut cut = line.slice(0, COMMAND_CHARS - 3);
        cut.push_str("...");
        cut
    } else {
        line
    }
}

/// `/\.[cm]?[jt]s$/`: no `m` flag, so the end of the text only.
fn is_script_path(arg: &str) -> bool {
    [".js", ".ts", ".cjs", ".mjs", ".cts", ".mts"]
        .iter()
        .any(|end| arg.ends_with(end))
}

/// `describeHolders(holders)`: the first holder that does not wait, or that none is known.
pub fn describe_holders(holders: Option<&[LockHolder]>) -> JsString {
    match holders.and_then(|h| h.iter().find(|e| !e.waiting)) {
        None => JsString::from("the holder is not known"),
        Some(holder) => {
            let mut text =
                JsString::from(format!("held by pid {} (", squeal_json::number(holder.pid)));
            text.push_js(&holder.command);
            text.push_str(")");
            text
        }
    }
}
