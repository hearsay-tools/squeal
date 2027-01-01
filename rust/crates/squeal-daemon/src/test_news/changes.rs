//! Registration-relative changedAfter, excluding gaps and keeping ambiguous
//! start-scan paths out of the definite set.
use super::{Budget, Collected};
use crate::consumers::Pin;
use rusqlite::{Error, Result, Transaction, params};
use squeal_hooks::news::Changes;
use squeal_json::{JsString, Value, parse};
use std::{collections::HashMap, sync::Mutex};

pub(super) struct Registration {
    pub keys: Value,
    pub commit: Option<JsString>,
}

pub(super) fn registration(
    tx: &Transaction<'_>,
    pin: &Pin,
    read: Option<&mut Collected>,
    b: &mut Budget,
) -> Result<Option<Registration>> {
    let Some(v) = pin.key().registration(tx)? else {
        return Ok(None);
    };
    let since = v
        .as_i64()
        .or_else(|| v["since"].as_i64())
        .ok_or(Error::InvalidQuery)?;
    let scanned = v["scanned"].as_i64();
    let mut gaps = vec![];
    if v.as_i64().is_none() {
        let mut last = since;
        for pair in v["gaps"].as_array().ok_or(Error::InvalidQuery)? {
            let Some([Value::Int(after), Value::Int(to)]) = pair.as_array().map(Vec::as_slice)
            else {
                return Err(Error::InvalidQuery);
            };
            if *after < last || to < after {
                return Err(Error::InvalidQuery);
            }
            gaps.push((*after, *to));
            last = *to;
        }
    }
    let mut gaps = gaps.as_slice();
    let mut commit = None;
    let mut changes = Changes::default();
    let wt = &pin.key().identity().worktree_id;
    if let Some(at) = scanned {
        let mut q = tx.prepare("SELECT daemon_started_at FROM worktrees WHERE id=?")?;
        if let Some(r) = q.query([wt])?.next()? {
            b.row(r)?;
            changes.sees_every_change = Some(at) == r.get(0)?;
        }
    }
    let mut q = tx.prepare("SELECT number,trigger,changes,head FROM revisions WHERE worktree_id=? AND number>=? ORDER BY number")?;
    let mut rows = q.query(params![wt, since])?;
    while let Some(r) = rows.next()? {
        b.row(r)?;
        let n: i64 = r.get(0)?;
        let start = r.get_ref(1)?.as_str()? == "start";
        if n == since {
            commit = super::rows::js(r, 3)?;
            if !start || scanned.is_some() {
                continue;
            }
        }
        // Both streams are chronological. Visit each gap at most once.
        while gaps.first().is_some_and(|&(_, to)| n > to) {
            gaps = &gaps[1..];
        }
        if gaps.first().is_some_and(|&(after, _)| n > after) {
            continue;
        }
        let json = parse(r.get_ref(2)?.as_str()?).map_err(|_| Error::InvalidQuery)?;
        let paths = if start {
            &mut changes.unknown
        } else {
            &mut changes.changed
        };
        for change in json.as_array().ok_or(Error::InvalidQuery)? {
            let path = change["path"].as_js_str().ok_or(Error::InvalidQuery)?;
            if read.is_some() {
                paths.insert(path.clone());
            }
        }
    }
    if let Some(read) = read {
        read.changes = Some(changes);
    }
    Ok(Some(Registration {
        keys: pin.keys(tx)?,
        commit,
    }))
}

/// What the paths of each worktree said of its packages, and the stamp of the
/// ledger that had them. Every write of these rows by a daemon gives the ledger
/// a new stamp, also one without a revision (`ledger::apply`).
#[derive(Default)]
pub(super) struct Installs(Mutex<HashMap<String, (String, Option<bool>)>>);

/// The exact installed file set, not any tracked manifest or lockfile. Each
/// hook asks, so all paths of a worktree are read once for each ledger.
pub(super) fn installed(
    tx: &Transaction<'_>,
    wt: &str,
    kept: Option<&Installs>,
    b: &mut Budget,
) -> Result<Option<bool>> {
    let stamp = match kept {
        Some(_) => crate::ledger::stamp(tx, wt)?,
        None => None,
    };
    let known = kept.zip(stamp.as_ref()).and_then(|(kept, stamp)| {
        let kept = kept.0.lock().unwrap();
        let (_, found) = kept.get(wt).filter(|(at, _)| at == stamp)?;
        Some(*found)
    });
    let found = match known {
        Some(found) => {
            #[cfg(all(debug_assertions, any(test, feature = "dev-harness")))]
            {
                let look = || locked(tx, wt, &mut Budget::default());
                #[cfg(test)]
                let look = || crate::writer::steps::without(look);
                assert_eq!(look()?, found, "other paths under one stamp of the ledger");
            }
            found
        }
        None => {
            #[cfg(test)]
            SCANS.set(SCANS.get() + 1);
            let found = locked(tx, wt, b)?;
            if let (Some(kept), Some(stamp)) = (kept, stamp) {
                kept.0.lock().unwrap().insert(wt.into(), (stamp, found));
            }
            found
        }
    };
    // The guard compares what was found, never how.
    tx.query_row("SELECT 'installed',?", [found], |r| b.row(r))?;
    if found != Some(false) {
        return Ok(found);
    }
    linked(tx, wt, b)
}

#[cfg(test)]
thread_local! {
    /// Worktrees whose paths were all read on this thread.
    pub(super) static SCANS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Whether a package manager left its list among the files of the worktree.
/// None: it has no files yet.
fn locked(tx: &Transaction<'_>, wt: &str, b: &mut Budget) -> Result<Option<bool>> {
    const LOCKS: [&str; 9] = [
        "node_modules/.package-lock.json",
        "node_modules/.yarn-state.yml",
        ".pnp.cjs",
        ".pnp.js",
        "node_modules/.yarn-integrity",
        "node_modules/.pnpm/lock.yaml",
        ".rush/temp/shrinkwrap-deps.json",
        "bun.lock",
        "bun.lockb",
    ];
    let mut q = tx.prepare("SELECT path FROM file_hashes WHERE worktree_id=? ORDER BY path")?;
    let mut rows = q.query([wt])?;
    let mut result = None;
    while let Some(r) = rows.next()? {
        b.in_time()?;
        let path = r.get_ref(0)?.as_str()?;
        if LOCKS.iter().any(|s| {
            path.strip_suffix(s)
                .is_some_and(|p| p.is_empty() || p.ends_with('/'))
        }) {
            return Ok(Some(true));
        }
        result = Some(false);
    }
    Ok(result)
}

/// Packages behind a link have no row there: the listing never looks behind
/// one (032-603). The keys do, and say here whether they found an install.
/// The stable makes these tables with the first environment it stores.
fn linked(tx: &Transaction<'_>, wt: &str, b: &mut Budget) -> Result<Option<bool>> {
    if tx.table_exists(None, "environments")?
        && tx.table_exists(None, "worktree_environment_hashes")?
    {
        let mut q = tx.prepare(
            "SELECT json_extract(e.descriptor,'$.installedDependencies')
             FROM worktree_environment_hashes h
             JOIN environments e ON e.hash=h.hash WHERE h.worktree_id=? ORDER BY h.project",
        )?;
        let mut rows = q.query([wt])?;
        while let Some(r) = rows.next()? {
            b.row(r)?;
            let found: Option<String> = r.get(0)?;
            if found.is_some_and(|f| !matches!(f.as_str(), "none" | "")) {
                return Ok(Some(true));
            }
        }
    }
    Ok(Some(false))
}
