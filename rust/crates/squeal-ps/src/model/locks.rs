//! `locks.ts` (spec 021 D5, row 021-10): `squeal ps --locks`, who holds or waits for the write
//! lock of each store and code store, from `/proc/locks`. It opens no database.

use std::path::Path;

use squeal_json::JsString;
use squeal_keys::js::sort_utf16;

use crate::model::discover::{discover, store_path_of};
use crate::model::lock_holders::{LockHolder, describe_holders, holders_from};
use crate::model::path::join;
use crate::model::types::PsPlaces;
use crate::{PsSource, TableError};

/// `PS_LOCKS_VERSION`.
pub const PS_LOCKS_VERSION: f64 = 1.0;

/// `PsLockedFile`.
#[derive(Debug, Clone, PartialEq)]
pub struct PsLockedFile {
    pub path: String,
    pub exists: bool,
    /// Holders first, then waiters; `None` when `/proc/locks` cannot be read.
    pub holders: Option<Vec<LockHolder>>,
}

/// `PsRepositoryLocks`.
#[derive(Debug, Clone, PartialEq)]
pub struct PsRepositoryLocks {
    pub common_dir: String,
    pub current: bool,
    pub store: PsLockedFile,
    pub code_store: PsLockedFile,
}

/// `PsLocks`: this repository first, then the others by path.
#[derive(Debug, Clone, PartialEq)]
pub struct PsLocks {
    pub version: f64,
    pub repositories: Vec<PsRepositoryLocks>,
}

/// `readLocks(source, places, repo)`: this repository's stores and, without `repo`, those of
/// every repository a daemon of this user serves. Fails as the macOS table read throws.
pub fn read_locks(
    source: &dyn PsSource,
    places: &PsPlaces,
    repo: bool,
) -> Result<PsLocks, TableError> {
    let mut others: Vec<String> = Vec::new();
    if !repo {
        let table = source.process_table(None, None)?;
        let locks = source.locks();
        for daemon in discover(source, &table, places, locks.as_deref()).daemons {
            match daemon.common_dir {
                Some(dir) if Some(&dir) != places.common_dir.as_ref() && !others.contains(&dir) => {
                    others.push(dir);
                }
                _ => {}
            }
        }
        sort_utf16(&mut others);
    }
    let current = places.common_dir.iter().cloned();
    let repositories = current
        .chain(others)
        .map(|common_dir| PsRepositoryLocks {
            current: Some(&common_dir) == places.common_dir.as_ref(),
            store: locked_file(source, store_path_of(&common_dir)),
            code_store: locked_file(source, code_store_of(&common_dir)),
            common_dir,
        })
        .collect();
    Ok(PsLocks {
        version: PS_LOCKS_VERSION,
        repositories,
    })
}

/// `codeStoreOf(commonDir)`: `<commonDir>/squeal/code.sqlite`.
pub fn code_store_of(common_dir: &str) -> String {
    join(&[common_dir, "squeal", "code.sqlite"])
}

fn locked_file(source: &dyn PsSource, path: String) -> PsLockedFile {
    PsLockedFile {
        exists: Path::new(&path).exists(),
        holders: holders_from(source, &path),
        path,
    }
}

/// `renderLocks(locks, cwd)`: the text of `squeal ps --locks`.
pub fn render_locks(locks: &PsLocks, cwd: &str) -> JsString {
    if locks.repositories.is_empty() {
        return JsString::from(format!(
            "No Squeal store to show: no daemon of this user runs, and {cwd} is not inside a git repository.\n"
        ));
    }
    let mut lines: Vec<JsString> = vec![
        "Write locks of each Squeal store, from /proc/locks:".into(),
        "".into(),
    ];
    for r in &locks.repositories {
        let current = if r.current { " (this repository)" } else { "" };
        lines.push(format!("{}{current}", join(&[&r.common_dir, "squeal"])).into());
        lines.extend(file_lines("store.sqlite", &r.store));
        lines.extend(file_lines("code.sqlite", &r.code_store));
    }
    let quiet = locks
        .repositories
        .iter()
        .flat_map(|r| [&r.store, &r.code_store])
        .all(|f| f.holders.as_ref().is_some_and(Vec::is_empty));
    if quiet {
        lines.push("".into());
        lines.push("No process holds or waits for a store's write lock.".into());
    }
    let mut text = JsString::new();
    for line in &lines {
        text.push_js(line);
        text.push_str("\n");
    }
    text
}

/// `"store.sqlite".length + 2`.
const NAME_WIDTH: usize = 14;

fn file_lines(name: &str, file: &PsLockedFile) -> Vec<JsString> {
    let label = format!("  {name:<NAME_WIDTH$}");
    let indent = " ".repeat(label.len());
    if !file.exists {
        return vec![format!("{label}no file").into()];
    }
    let Some(holders) = &file.holders else {
        return vec![format!("{label}holders unknown: /proc/locks cannot be read").into()];
    };
    if holders.is_empty() {
        return vec![format!("{label}not held").into()];
    }
    let mut clauses: Vec<JsString> = holders
        .iter()
        .map(|h| {
            if h.waiting {
                let mut c = JsString::from(format!("pid {} waits (", squeal_json::number(h.pid)));
                c.push_js(&h.command);
                c.push_str(")");
                c
            } else {
                describe_holders(Some(std::slice::from_ref(h)))
            }
        })
        .collect();
    if holders.iter().all(|h| h.waiting) {
        clauses.insert(0, "not held".into());
    }
    clauses
        .into_iter()
        .enumerate()
        .map(|(at, clause)| {
            let mut line = JsString::from(if at == 0 {
                label.as_str()
            } else {
                indent.as_str()
            });
            line.push_js(&clause);
            line
        })
        .collect()
}
