//! Transaction-local main-store hook state. Run mutations only on the scratch
//! writer, propagate errors, and publish returned values only after commit.
mod absence;
mod comparison;
mod departure;
mod epoch;
mod evidence;
mod handoff;
mod idle;
mod leaving;
mod lifecycle;
mod slots;
mod snapshots;
mod stamp;
mod turn;
mod view;

pub use absence::{Absence, Look};
pub use comparison::{compare_prior, preflight};
pub(crate) use departure::retire_legacy_consumers;
pub use departure::{Candidate, Cleanup, candidates, end_session};
pub use epoch::TurnStamp;
pub use handoff::HandoffStamp;
pub use leaving::LeaveStamp;
pub use lifecycle::{Facts, Opened, ProcessId, has_store, open, open_at_stop};
pub use slots::{Change, Patch, Prior, Slot, apply};
pub use turn::{Idle, Turn};
#[cfg(test)]
pub(crate) use view::BIRTHS;
pub use view::{Entry, View};

use rusqlite::{Error, OptionalExtension, Result, Transaction, params};
use squeal_hooks::{Generation, Harness};
use squeal_json::Value;
use squeal_store::repos::{Consumer, slot};

const GENERATION: &str = "dev.consumer-generation:";
const HARNESS: &str = "dev.consumer-harness:";

/// Validated identity. Never collapse two hook IDs into one SQLite spelling or slot.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Key(Consumer);

impl Key {
    pub fn new(worktree: &str, session: &str, agent: &str) -> Result<Self> {
        if [worktree, session, agent]
            .iter()
            .any(|id| id.is_empty() || id.contains(['\n', '\0']))
        {
            return Err(Error::InvalidQuery);
        }
        Ok(Self(Consumer {
            worktree_id: worktree.into(),
            session_id: session.into(),
            agent_id: agent.into(),
        }))
    }

    pub fn identity(&self) -> &Consumer {
        &self.0
    }
    fn root(&self) -> &str {
        &self.0.worktree_id
    }
    fn slot(&self) -> String {
        slot(&self.0)
    }
    fn args(&self) -> [&str; 3] {
        [self.root(), &self.0.session_id, &self.0.agent_id]
    }

    /// None means absent. A damaged or missing generation on a live row is not absence.
    pub fn resolve(&self, tx: &Transaction<'_>) -> Result<Option<Pin>> {
        let registered_at = tx
            .query_row(
                "SELECT registered_at FROM consumers
             WHERE worktree_id=? AND session_id=? AND agent_id=?",
                self.args(),
                |r| r.get(0),
            )
            .optional()?;
        let Some(registered_at) = registered_at else {
            return Ok(None);
        };
        let row = slots::all(tx, &self.meta(GENERATION))?;
        let id = row
            .get(&self.slot())
            .and_then(Value::as_str)
            .filter(|s| crate::primitives::valid_generation(s))
            .ok_or(Error::InvalidQuery)?;
        let pin = Pin {
            key: self.clone(),
            registered_at,
            generation: Generation(id.into()),
        };
        // An interrupted first Stop is neither restorable nor absent. Any
        // value (even malformed) fences this generation across owner restart.
        if tx
            .prepare("SELECT 1 FROM meta WHERE key=?")?
            .exists([pin.unfinished_stop()])?
        {
            return Err(Error::InvalidQuery);
        }
        Ok(Some(pin))
    }
    fn meta(&self, prefix: &str) -> String {
        format!("{prefix}{}", self.root())
    }
}

pub(crate) fn unfinished_stop(generation: &str) -> String {
    format!("dev.unfinished-stop:{generation}")
}

/// Distinct from a server or engine registration. The submission gate checks those.
#[derive(Clone, PartialEq, Eq)]
pub struct Pin {
    key: Key,
    generation: Generation,
    registered_at: i64,
}
impl Pin {
    pub(crate) fn unfinished_stop(&self) -> String {
        unfinished_stop(&self.generation.0)
    }

    pub fn key(&self) -> &Key {
        &self.key
    }
    pub fn generation(&self) -> &Generation {
        &self.generation
    }
    pub fn registered_at(&self) -> i64 {
        self.registered_at
    }
    pub fn current(&self, tx: &Transaction<'_>) -> Result<bool> {
        Ok(self.key.resolve(tx)?.as_ref() == Some(self))
    }

    /// Scratch-only provenance. A request cannot supply a missing harness on restore.
    pub fn harness(&self, tx: &Transaction<'_>) -> Result<Harness> {
        use Harness::*;
        if !self.current(tx)? {
            return Err(Error::QueryReturnedNoRows);
        }
        let row = slots::all(tx, &self.key.meta(HARNESS))?;
        let name = row.get(&self.key.slot()).and_then(Value::as_str);
        [ClaudeCode, Codex, Antigravity, Pi, OpenCode]
            .into_iter()
            .find(|h| Some(h.name()) == name)
            .ok_or(Error::InvalidQuery)
    }

    pub fn touch(&self, tx: &Transaction<'_>, at: i64, delivered: bool) -> Result<bool> {
        if !self.current(tx)? {
            return Ok(false);
        }
        let [w, s, a] = self.key.args();
        tx.execute(
            "UPDATE consumers SET last_seen_at=?4,
             last_delivered_at=CASE WHEN ?5 THEN ?4 ELSE last_delivered_at END
             WHERE worktree_id=?1 AND session_id=?2 AND agent_id=?3",
            params![w, s, a, at, delivered],
        )?;
        Ok(true)
    }
}
