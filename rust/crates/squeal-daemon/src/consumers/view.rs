//! Birth marks compress passes only. A retired and reintroduced state gets a
//! different birth. A vote compares consumer evidence, never today's outcome.
use super::{Key, Patch, Pin, apply, slots};
use rusqlite::{Error, Result, Transaction, params};
use squeal_engine::outcomes::Outcome;
use squeal_json::{Value, object};
use std::collections::{BTreeMap, HashSet};

pub(super) const MARK: &str = "view-mark:";

fn high(tx: &Transaction<'_>) -> Result<Option<i64>> {
    let armed: bool = tx.query_row(
        "SELECT count(*)=3 FROM sqlite_schema WHERE
        (type='table' AND name='state_born') OR (type='trigger' AND name IN
        ('squeal_born_known_states_insert','squeal_born_known_states_delete'))",
        [],
        |r| r.get(0),
    )?;
    if !armed {
        return Ok(None);
    }
    tx.query_row(
        "SELECT coalesce((SELECT seq FROM sqlite_sequence WHERE name='state_born'),0)",
        [],
        |r| r.get(0),
    )
    .map(Some)
}

/// The writer has already reserved this transaction. No result can land
/// between this seed and reading the registration header in this same job.
/// But one can have landed after `at`, when the hook began. The first text
/// tells each failure of this seed, so it is told as of its own last step, as
/// `news::plan` does it (032-906). A later time would hide a step that a slower
/// result brings, and what this text does not tell keeps `at`.
pub(super) fn seed(tx: &Transaction<'_>, key: &Key, at: i64) -> Result<()> {
    let mark = high(tx)?;
    let [w, s, a] = key.args();
    tx.execute(
        "INSERT INTO consumer_views
         (worktree_id,session_id,agent_id,check_id,outcome,fingerprint,told_at)
         SELECT worktree_id,?2,?3,check_id,outcome,fingerprint,
             max(?4,CASE outcome WHEN 'fail' THEN coalesce((SELECT t.at FROM transitions t
                 WHERE t.worktree_id=?1 AND t.check_id=s.check_id ORDER BY t.id DESC LIMIT 1),0) ELSE 0 END)
         FROM known_states s WHERE worktree_id=?1 AND (?5 OR outcome!='pass')",
        params![w, s, a, at, mark.is_none()],
    )?;
    slots::write(tx, key, MARK, mark.map(|m| object! {"mark"=>m,"at"=>at}))
}

pub(super) fn forget(tx: &Transaction<'_>, key: &Key) -> Result<()> {
    slots::write(tx, key, MARK, None)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub outcome: Outcome,
    pub fingerprint: Option<String>,
    pub told_at: i64,
}

fn stored(tx: &Transaction<'_>, key: &Key) -> Result<BTreeMap<i64, Entry>> {
    let mut q = tx.prepare(
        "SELECT check_id,outcome,fingerprint,told_at FROM consumer_views
        WHERE worktree_id=? AND session_id=? AND agent_id=?",
    )?;
    q.query_map(key.args(), |r| {
        let outcome = match r.get_ref(1)?.as_str()? {
            "pass" => Outcome::Pass,
            "fail" => Outcome::Fail,
            "skip" => Outcome::Skip,
            "unknown" => Outcome::Unknown,
            _ => return Err(Error::InvalidQuery),
        };
        Ok((
            r.get(0)?,
            Entry {
                outcome,
                fingerprint: r.get(2)?,
                told_at: r.get(3)?,
            },
        ))
    })?
    .collect()
}

pub struct View {
    pin: Pin,
    mark: Option<Value>,
    entries: BTreeMap<i64, Entry>,
    implied: HashSet<i64>,
    /// The checks that `implied` speaks of. None: all.
    of: Option<HashSet<i64>>,
    high: Option<i64>,
}
#[cfg(test)]
thread_local! {
    /// Births read on this thread.
    pub(crate) static BIRTHS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}
impl Pin {
    /// Up to which birth this consumer was told of every pass. None in a store
    /// without trusted births, or before its first mark.
    pub(crate) fn told_up_to(&self, tx: &Transaction<'_>) -> Result<Option<i64>> {
        if !self.current(tx)? {
            return Err(Error::QueryReturnedNoRows);
        }
        let Some(high) = high(tx)? else {
            return Ok(None);
        };
        let marks = slots::all(tx, &self.key.meta(MARK))?;
        let mark = marks.get(&self.key.slot()).and_then(|m| m["mark"].as_i64());
        Ok(mark.filter(|mark| (0..=high).contains(mark)))
    }

    pub fn view(&self, tx: &Transaction<'_>) -> Result<View> {
        self.view_of(tx, None)
    }

    /// `told` answers for the checks in `of` only. A hook after a tool speaks
    /// of a few files, and the births of all checks are read in their order
    /// (032-871).
    pub(crate) fn view_of(&self, tx: &Transaction<'_>, of: Option<HashSet<i64>>) -> Result<View> {
        if !self.current(tx)? {
            return Err(Error::QueryReturnedNoRows);
        }
        let key = &self.key;
        let mark = slots::all(tx, &key.meta(MARK))?.get(&key.slot()).cloned();
        let high = high(tx)?;
        let mut implied = HashSet::new();
        if high.is_some()
            && let Some(n) = mark.as_ref().and_then(|m| m["mark"].as_i64())
        {
            if let Some(of) = &of {
                let mut q = tx.prepare(
                    "SELECT 1 FROM state_born WHERE worktree_id=? AND check_id=? AND id<=?",
                )?;
                for id in of {
                    if q.exists(params![key.root(), id, n])? {
                        implied.insert(*id);
                    }
                }
            } else {
                let mut q =
                    tx.prepare("SELECT check_id FROM state_born WHERE worktree_id=? AND id<=?")?;
                implied = q
                    .query_map(params![key.root(), n], |r| r.get(0))?
                    .collect::<Result<_>>()?;
            }
            #[cfg(test)]
            BIRTHS.set(BIRTHS.get() + of.as_ref().map_or(implied.len(), HashSet::len));
        }
        Ok(View {
            pin: self.clone(),
            mark,
            entries: stored(tx, key)?,
            implied,
            of,
            high,
        })
    }
}
impl View {
    /// Immutable inputs for held-effect admission, including unlisted passes.
    pub(crate) fn retained(&self) -> (&Pin, Option<&Value>, usize) {
        (&self.pin, self.mark.as_ref(), self.implied.capacity())
    }

    pub fn stored(&self) -> &BTreeMap<i64, Entry> {
        &self.entries
    }
    pub fn told(&self, check_id: i64) -> Option<Entry> {
        if let Some(entry) = self.entries.get(&check_id) {
            return Some(entry.clone());
        }
        debug_assert!(self.of.as_ref().is_none_or(|of| of.contains(&check_id)));
        if !self.implied.contains(&check_id) {
            return None;
        }
        Some(Entry {
            outcome: Outcome::Pass,
            fingerprint: None,
            told_at: self.mark.as_ref()?["at"].as_i64()?,
        })
    }

    /// Restricted (peek/waiter) delivery. None retires one stored entry.
    pub fn commit(
        &self,
        tx: &Transaction<'_>,
        updates: &[(i64, Option<Entry>)],
        patches: &[Patch],
    ) -> Result<bool> {
        self.record(tx, updates, patches, None)
    }

    /// Only for a complete unrestricted plan accounting for every state at
    /// preparation, with first passes: the *captured* high mark tells them all,
    /// also those that `updates` leaves out.
    pub fn commit_complete(
        &self,
        tx: &Transaction<'_>,
        updates: &[(i64, Option<Entry>)],
        patches: &[Patch],
        at: i64,
    ) -> Result<bool> {
        self.record(tx, updates, patches, Some(at))
    }

    fn record(
        &self,
        tx: &Transaction<'_>,
        updates: &[(i64, Option<Entry>)],
        patches: &[Patch],
        complete: Option<i64>,
    ) -> Result<bool> {
        let key = &self.pin.key;
        let mut seen = HashSet::new();
        if !self.pin.current(tx)?
            || patches.iter().any(|p| !p.belongs_to(&self.pin))
            || updates.iter().any(|(id, _)| !seen.insert(*id))
            || slots::all(tx, &key.meta(MARK))?.get(&key.slot()) != self.mark.as_ref()
            || high(tx)?.is_some() != self.high.is_some()
            || stored(tx, key)? != self.entries
            || !apply(tx, patches)?
        {
            return Ok(false);
        }
        let [w, s, a] = key.args();
        let mut insert = tx.prepare(
            "INSERT OR REPLACE INTO consumer_views
             (worktree_id,session_id,agent_id,check_id,outcome,fingerprint,told_at)
             VALUES(?,?,?,?,?,?,?)",
        )?;
        let mut remove = tx.prepare(
            "DELETE FROM consumer_views
             WHERE worktree_id=? AND session_id=? AND agent_id=? AND check_id=?",
        )?;
        let advance = (self.high.zip(complete)).map(|(mark, at)| object! {"mark"=>mark,"at"=>at});
        for (id, entry) in updates {
            let Some(entry) = entry else {
                remove.execute(params![w, s, a, id])?;
                continue;
            };
            if advance.is_some() && entry.outcome == Outcome::Pass && !self.entries.contains_key(id)
            {
                continue;
            }
            let outcome = match entry.outcome {
                Outcome::Pass => "pass",
                Outcome::Fail => "fail",
                Outcome::Skip => "skip",
                Outcome::Unknown => "unknown",
            };
            insert.execute(params![
                w,
                s,
                a,
                id,
                outcome,
                entry.fingerprint,
                entry.told_at
            ])?;
        }
        if advance.is_some() {
            slots::write(tx, key, MARK, advance)?;
        }
        Ok(true)
    }
}

impl View {
    /// Original slot and trusted upper birth bound from this decision read.
    pub fn mark(&self) -> Option<&Value> {
        self.mark.as_ref()
    }

    pub fn high(&self) -> Option<i64> {
        self.high
    }
}
