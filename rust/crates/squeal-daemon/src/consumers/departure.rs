//! Main-store removal. Return pins for post-commit side-store and lock cleanup.
use super::{Key, Pin, ProcessId, Slot, absence, evidence, slots, snapshots, view};
use rusqlite::{Error, Result, Transaction};
use squeal_hooks::Generation;
use std::collections::HashSet;

fn remove(tx: &Transaction<'_>, key: &Key, at: i64, expire: bool) -> Result<()> {
    if expire {
        snapshots::forget(tx, key)?;
    } else {
        evidence::park(tx, key, at)?;
    }
    delete_rows(tx, key)?;
    for &slot in Slot::ALL {
        slot.write(tx, key, None)?;
    }
    view::forget(tx, key)?;
    slots::write(tx, key, super::GENERATION, None)?;
    super::epoch::forget(tx, key)?;
    slots::write(tx, key, super::HARNESS, None)?;
    evidence::prune(tx, key)?;
    slots::put(tx, &key.meta("departed:"), at.into())
}

fn delete_rows(tx: &Transaction<'_>, key: &Key) -> Result<()> {
    tx.execute(
        "DELETE FROM consumer_views WHERE worktree_id=? AND session_id=? AND agent_id=?",
        key.args(),
    )?;
    tx.execute(
        "DELETE FROM consumers WHERE worktree_id=? AND session_id=? AND agent_id=?",
        key.args(),
    )?;
    Ok(())
}

// TS could persist IDs that cannot form a native slot. Leave those rows
// untouched. Only key construction can opt out, never a read or pin check.
fn persisted_key(worktree: &str, session: &str, agent: &str) -> Result<Option<Key>> {
    match Key::new(worktree, session, agent) {
        Ok(key) => Ok(Some(key)),
        Err(Error::InvalidQuery) => Ok(None),
        Err(e) => Err(e),
    }
}

/// Live Main startup only. TS registrations have no private provenance and
/// cannot be restored. Never treat a partial or unreadable Rust pin as TS.
pub(crate) fn retire_legacy_consumers(tx: &Transaction<'_>) -> Result<()> {
    let mut keys = Vec::new();
    let mut query =
        tx.prepare("SELECT worktree_id,session_id,agent_id FROM consumers ORDER BY worktree_id")?;
    let mut rows = query.query([])?;
    while let Some(row) = rows.next()? {
        if let Some(key) = persisted_key(
            row.get_ref(0)?.as_str()?,
            row.get_ref(1)?.as_str()?,
            row.get_ref(2)?.as_str()?,
        )? {
            keys.push(key);
        }
    }
    for group in keys.chunk_by(|a, b| a.root() == b.root()) {
        retire_worktree(tx, group)?;
    }
    Ok(())
}

fn retire_worktree(tx: &Transaction<'_>, keys: &[Key]) -> Result<()> {
    let first = &keys[0];
    let mut legacy: HashSet<_> = keys.iter().map(Key::slot).collect();
    for prefix in [super::GENERATION, super::epoch::PREFIX, super::HARNESS] {
        let private = match slots::all(tx, &first.meta(prefix)) {
            Ok(row) => row,
            Err(Error::InvalidQuery) => return Ok(()), // Not a JSON object. Preserve this worktree.
            Err(e) => return Err(e),
        };
        if prefix == super::GENERATION && !private.is_empty() {
            super::handoff::discard_unpaired(tx, keys, &private)?;
        }
        for (slot, _) in private.iter() {
            if let Some(slot) = slot.as_str() {
                legacy.remove(slot);
            }
        }
        if legacy.is_empty() {
            return Ok(());
        }
    }

    // Unlike ordinary departure, do not park registrations, prune unrelated
    // slots or touch private evidence. Rewrite each shared map at most once.
    for key in keys {
        if legacy.contains(&key.slot()) {
            delete_rows(tx, key)?;
        }
    }
    for prefix in Slot::ALL
        .iter()
        .map(|s| s.prefix())
        .chain([view::MARK, evidence::REGISTERED])
    {
        let name = first.meta(prefix);
        let row = match slots::all(tx, &name) {
            Ok(row) => row,
            // An unreadable public map fences only its own bytes, not sibling maps.
            Err(Error::InvalidQuery) => continue,
            Err(e) => return Err(e),
        };
        let kept = slots::without(&row, &legacy);
        if kept.len() != row.len() {
            slots::put(tx, &name, kept.into())?;
        }
    }
    snapshots::forget_legacy(tx, first, &legacy)
}

pub fn end_session(
    tx: &Transaction<'_>,
    main: &Key,
    expected: Option<&Generation>,
    at: i64,
) -> Result<Option<Vec<Pin>>> {
    if main.0.agent_id != "main" {
        return Ok(None);
    }
    if let Some(g) = expected
        && main.resolve(tx)?.as_ref().map(Pin::generation) != Some(g)
    {
        return Ok(None);
    }
    let removed = sweep(tx, main, false, at)?;
    absence::ended(tx, main)?;
    // The same session in other worktrees.
    let others = removed.iter().map(Pin::key).filter(|key| *key != main);
    for key in others.filter(|key| key.0.agent_id == "main") {
        absence::ended(tx, key)?;
    }
    Ok(Some(removed))
}

impl Key {
    pub(crate) fn session_keys(&self, tx: &Transaction<'_>) -> Result<Vec<Key>> {
        let mut q = tx.prepare(
            "SELECT worktree_id,agent_id FROM consumers
         WHERE session_id=? ORDER BY worktree_id,agent_id",
        )?;
        q.query_map([&self.0.session_id], |r| {
            persisted_key(
                r.get_ref(0)?.as_str()?,
                &self.0.session_id,
                r.get_ref(1)?.as_str()?,
            )
        })?
        .filter_map(Result::transpose)
        .collect()
    }
}

pub(super) fn sweep(tx: &Transaction<'_>, main: &Key, except: bool, at: i64) -> Result<Vec<Pin>> {
    let keys = main.session_keys(tx)?;
    let mut removed = vec![];
    for k in keys {
        if except && k == *main {
            continue;
        }
        if let Some(pin) = k.resolve(tx)? {
            remove(tx, &k, at, false)?;
            removed.push(pin);
        }
    }
    Ok(removed)
}

/// Evidence from outside SQL. Missing/busy locks never count as free.
#[derive(Default)]
pub struct Cleanup {
    pub free_lock: bool,
    pub gone: Option<ProcessId>,
}

impl Pin {
    pub fn end(&self, tx: &Transaction<'_>, at: i64) -> Result<bool> {
        if !self.current(tx)? {
            return Ok(false);
        }
        remove(tx, &self.key, at, false)?;
        Ok(true)
    }

    /// The caller obtained this pin before probing. Recheck both the
    /// generation and the exact predicate in the removing transaction.
    pub fn expire(&self, tx: &Transaction<'_>, now: i64, facts: &Cleanup) -> Result<bool> {
        if !self.current(tx)? {
            return Ok(false);
        }
        let key = &self.key;
        let last: i64 = tx.query_row(
            "SELECT max(last_seen_at,coalesce(last_delivered_at,0)) FROM consumers
            WHERE worktree_id=? AND session_id=? AND agent_id=?",
            key.args(),
            |r| r.get(0),
        )?;
        let idle = now.saturating_sub(last);
        let expired = idle > evidence::EXPIRY;
        let leaving = self
            .leave_stamp(tx)?
            .is_some_and(|mark| now.saturating_sub(mark.at()) > 10_000);
        let gone = if let Some(process) = &facts.gone {
            Slot::Process.get(tx, key)? == Some(process.encode())
        } else {
            false
        };
        if !expired && !leaving && !gone && !(facts.free_lock && idle > 600_000) {
            return Ok(false);
        }
        remove(tx, key, now, expired)?;
        Ok(true)
    }
}

/// Snapshot before checking waiter locks and process identity outside SQL.
pub struct Candidate {
    pub pin: Pin,
    pub process: Option<ProcessId>,
    pub last_seen_at: i64,
    pub last_delivered_at: Option<i64>,
    pub leaving_at: Option<i64>,
}

pub fn candidates(tx: &Transaction<'_>, worktree: &str) -> Result<Vec<Candidate>> {
    let mut q = tx.prepare(
        "SELECT session_id,agent_id,last_seen_at,last_delivered_at FROM consumers
        WHERE worktree_id=? ORDER BY session_id,agent_id",
    )?;
    let mut rows = q.query([worktree])?;
    let mut candidates = Vec::new();
    while let Some(row) = rows.next()? {
        let Some(key) = persisted_key(
            worktree,
            row.get_ref(0)?.as_str()?,
            row.get_ref(1)?.as_str()?,
        )?
        else {
            continue;
        };
        let pin = key
            .resolve(tx)?
            .ok_or(rusqlite::Error::QueryReturnedNoRows)?;
        let process = Slot::Process.get(tx, &key)?.and_then(|v| {
            Some(ProcessId {
                pid: u32::try_from(v["pid"].as_i64()?).ok()?,
                start_time: v["startTime"].as_i64()?,
                namespace: v["pidNamespace"].as_str()?.into(),
            })
        });
        let leaving_at = pin.leave_stamp(tx)?.map(|mark| mark.at());
        candidates.push(Candidate {
            pin,
            process,
            last_seen_at: row.get(2)?,
            last_delivered_at: row.get(3)?,
            leaving_at,
        });
    }
    Ok(candidates)
}
