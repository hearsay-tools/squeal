//! The legacy meta row lives only in the initialized scratch Main store.
use crate::{consumers, scratch::Scratch, writer};
use rusqlite::{Error, OptionalExtension, Result, Transaction};
use squeal_keys::digest::sha256;
use squeal_store::{StoreKind, repos::HEARTBEAT_GRACE_INTERVALS};
use std::{io, path::PathBuf, time::Instant};

#[derive(Default)]
pub(super) struct State {
    pub fresh: bool,
    pub beat: Option<i64>,
    pub raw: Option<String>,
}

fn state(tx: &Transaction<'_>, root: &str, id: &str, at: i64) -> Result<State> {
    let mut state = State::default();
    let mut statement = tx.prepare(
        "SELECT root = ?1, daemon_socket IS NOT NULL, daemon_heartbeat_at, daemon_heartbeat_interval_ms
         FROM worktrees WHERE id = ?2",
    )?;
    let mut rows = statement.query((root, id))?;
    if let Some(row) = rows.next()? {
        if !row.get::<_, bool>(0)? {
            return Err(Error::InvalidQuery);
        }
        state.beat = row.get(2)?;
        if row.get::<_, bool>(1)? {
            let interval: Option<i64> = row.get(3)?;
            let age = at
                .checked_sub(state.beat.ok_or(Error::InvalidQuery)?)
                .ok_or(Error::InvalidQuery)?;
            let grace = interval
                .filter(|n| *n > 0)
                .and_then(|n| n.checked_mul(HEARTBEAT_GRACE_INTERVALS))
                .ok_or(Error::InvalidQuery)?;
            state.fresh = age <= grace;
        }
    }
    state.raw = tx.query_row(
        "SELECT CASE WHEN length(CAST(value AS BLOB)) <= 4096 THEN value END FROM meta WHERE key=?",
        [format!("daemon-stopped:{id}")],
        |r| r.get(0),
    ).optional()?;
    Ok(state)
}

pub(super) fn read(scratch: &Scratch, root: &str, id: &str, at: i64) -> io::Result<State> {
    if !consumers::has_store(scratch)? {
        return Ok(State::default());
    }
    writer::snapshot(scratch, StoreKind::Main, |tx| state(tx, root, id, at))
}

/// Move to an authorized scratch Main job. Return only the committed bool;
/// rejection, rollback, timeout and ambiguous replies are errors, never retry.
pub struct LegacyChange {
    pub(super) db: PathBuf,
    pub(super) root: String,
    pub(super) id: String,
    pub(super) prior: [u8; 32],
    pub(super) beat: Option<i64>,
    pub(super) at: i64,
    pub(super) deadline: Instant,
    pub(super) replacement: Option<String>,
}

impl LegacyChange {
    pub fn job(self) -> writer::Job<bool> {
        writer::Job::new(self.id.clone(), writer::Priority::Edit, move |tx| {
            self.apply(tx)
        })
    }
    pub fn apply(&self, tx: &Transaction<'_>) -> Result<bool> {
        if tx.path() != self.db.to_str() || Instant::now() >= self.deadline {
            return Err(Error::InvalidQuery);
        }
        let now = state(tx, &self.root, &self.id, self.at)?;
        if now.fresh
            || self.beat != now.beat
            || now
                .raw
                .as_ref()
                .is_none_or(|raw| sha256(&[raw.as_bytes()]) != self.prior)
        {
            return Ok(false);
        }
        let key = format!("daemon-stopped:{}", self.id);
        let changed = match &self.replacement {
            Some(raw) => tx.execute("UPDATE meta SET value=? WHERE key=?", (raw, key))?,
            None => tx.execute("DELETE FROM meta WHERE key=?", [key])?,
        };
        Ok(changed == 1)
    }
}
