//! Is an agent of the worktree in a turn (032-903, spec 004 D2)? The store
//! holds each session's turn; hooks and the cleaner write it.
use super::{Owner, epoch};
use crate::{scratch::Scratch, writer};
use rusqlite::OptionalExtension;
use squeal_engine::assembly::WorktreeEngine;
use squeal_store::StoreKind;
use std::io;

/// How long a turn is taken to go on. Its end wakes the owner sooner.
pub(super) const RECHECK_MS: u64 = 15_000;
/// How long a pause is, while its group waits for capacity or low load.
const PAUSE_MS: u64 = 250;
const EXPIRY_MS: i64 = 12 * 60 * 60 * 1000;

/// A session that nobody heard for 12 h does not count, as the stable.
pub(super) fn in_turn(scratch: &Scratch, worktree: &str, now: i64) -> io::Result<bool> {
    let (turns, heard) = writer::snapshot(scratch, StoreKind::Main, |tx| {
        let turns = tx
            .query_row(
                "SELECT value FROM meta WHERE key=?",
                [format!("turn:{worktree}")],
                |r| r.get::<_, String>(0),
            )
            .optional()?;
        let heard = tx
            .prepare(
                "SELECT session_id||char(10)||agent_id FROM consumers WHERE worktree_id=?
            AND max(last_seen_at,coalesce(last_delivered_at,0))>=?",
            )?
            .query_map((worktree, now - EXPIRY_MS), |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok((turns, heard))
    })?;
    let turns = turns
        .as_deref()
        .map(squeal_json::parse)
        .transpose()
        .map_err(|_| io::ErrorKind::InvalidData)?;
    Ok(turns.is_some_and(|t| heard.iter().any(|key| t[key.as_str()]["turn"] == "in-turn")))
}

/// The answer that the engine has, and its end. Read only when a group at
/// `pause` or `stop` has files to start, not after each edit.
#[derive(Default)]
pub(super) struct Turns {
    until: Option<u64>,
}

impl Turns {
    /// Before a step: an old answer starts nothing.
    pub fn expire(&mut self, e: &mut WorktreeEngine, now: u64) {
        if self.until.is_some_and(|t| t <= now) {
            self.forget(e);
        }
    }
    pub fn forget(&mut self, e: &mut WorktreeEngine) {
        self.until = None;
        e.set_paused(None);
    }
    /// After a step. True: step again now, with the answer.
    pub fn answer(&mut self, owner: &Owner, e: &mut WorktreeEngine) -> bool {
        if !e.asks_paused() {
            return false;
        }
        let read = epoch().and_then(|now| in_turn(&owner.pool.scratch, &owner.id, now));
        // A store that cannot be read now is no reason to end this owner.
        let working = read.unwrap_or(true);
        let keep = if working { RECHECK_MS } else { PAUSE_MS };
        self.until = Some(owner.pool.now().saturating_add(keep));
        e.set_paused(Some(!working));
        true
    }
}
