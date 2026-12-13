//! Main-store removal. Return pins for post-commit side-store and lock cleanup.
use super::{Key, Pin, ProcessId, Slot, evidence, slots, snapshots, view};
use rusqlite::{Result, Transaction};
use squeal_hooks::Generation;

fn remove(tx: &Transaction<'_>, key: &Key, at: i64, expire: bool) -> Result<()> {
    if expire {
        snapshots::forget(tx, key)?;
    } else {
        evidence::park(tx, key, at)?;
    }
    tx.execute(
        "DELETE FROM consumer_views WHERE worktree_id=? AND session_id=? AND agent_id=?",
        key.args(),
    )?;
    tx.execute(
        "DELETE FROM consumers WHERE worktree_id=? AND session_id=? AND agent_id=?",
        key.args(),
    )?;
    for &slot in Slot::ALL {
        slot.write(tx, key, None)?;
    }
    view::forget(tx, key)?;
    slots::write(tx, key, "dev.consumer-generation:", None)?;
    super::epoch::forget(tx, key)?;
    slots::write(tx, key, "dev.consumer-harness:", None)?;
    evidence::prune(tx, key)?;
    slots::put(tx, &key.meta("departed:"), at.into())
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
    sweep(tx, main, false, at).map(Some)
}

impl Key {
    pub(crate) fn session_keys(&self, tx: &Transaction<'_>) -> Result<Vec<Key>> {
        let mut q = tx.prepare(
            "SELECT worktree_id,agent_id FROM consumers
         WHERE session_id=? ORDER BY worktree_id,agent_id",
        )?;
        q.query_map([&self.0.session_id], |r| {
            Key::new(
                r.get_ref(0)?.as_str()?,
                &self.0.session_id,
                r.get_ref(1)?.as_str()?,
            )
        })?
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
        let leaving = Slot::Leaving
            .get(tx, key)?
            .and_then(|v| v["at"].as_i64())
            .is_some_and(|at| now.saturating_sub(at) > 10_000);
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
    q.query_map([worktree], |row| {
        let key = Key::new(
            worktree,
            row.get_ref(0)?.as_str()?,
            row.get_ref(1)?.as_str()?,
        )?;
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
        let leaving_at = Slot::Leaving.get(tx, &key)?.and_then(|v| v["at"].as_i64());
        Ok(Candidate {
            pin,
            process,
            last_seen_at: row.get(2)?,
            last_delivered_at: row.get(3)?,
            leaving_at,
        })
    })?
    .collect()
}
