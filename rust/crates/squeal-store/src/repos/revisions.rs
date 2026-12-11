//! `revisions` rows (`toRevision` in `src/core/store/repos/workspace.ts`).

use squeal_json::Value;

use super::codec::{integer, text, text_or_null};
use crate::{Snapshot, StoreError};

/// What made a revision (`RevisionTrigger`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trigger {
    Watch,
    Interval,
    /// A daemon's start scan: what changed while no daemon ran.
    Start,
    DroppedEvents,
}

impl Trigger {
    fn of(text: &str) -> Option<Self> {
        Some(match text {
            "watch" => Trigger::Watch,
            "interval" => Trigger::Interval,
            "start" => Trigger::Start,
            "dropped-events" => Trigger::DroppedEvents,
            _ => return None,
        })
    }
}

/// A worktree revision.
#[derive(Debug, Clone, PartialEq)]
pub struct Revision {
    pub worktree_id: String,
    pub number: i64,
    pub created_at: i64,
    pub head: Option<String>,
    pub dirty: bool,
    pub trigger: Trigger,
    /// The file changes, as stored: a JSON array of `{ path, oldHash, newHash }`.
    pub changes: Value,
}

const COLUMNS: [&str; 7] = [
    "worktree_id",
    "number",
    "created_at",
    "head",
    "dirty",
    "trigger",
    "changes",
];

/// Revision `number` of `worktree_id`; `None` when there is none.
pub fn revision(
    s: &Snapshot<'_>,
    worktree_id: &str,
    number: i64,
) -> Result<Option<Revision>, StoreError> {
    let tail = "WHERE worktree_id = ?1 AND number = ?2";
    let rows = s.select("revisions", &COLUMNS, tail, (worktree_id, number))?;
    rows.first().map(|row| decode(s, row)).transpose()
}

/// The latest revision of `worktree_id`; `None` before the first.
pub fn latest_revision(
    s: &Snapshot<'_>,
    worktree_id: &str,
) -> Result<Option<Revision>, StoreError> {
    let tail = "WHERE worktree_id = ?1 ORDER BY number DESC LIMIT 1";
    let rows = s.select("revisions", &COLUMNS, tail, [worktree_id])?;
    rows.first().map(|row| decode(s, row)).transpose()
}

fn decode(s: &Snapshot<'_>, row: &crate::Row) -> Result<Revision, StoreError> {
    let bad = |column: &str, reason: String| StoreError::Decode {
        store: s.store().to_owned(),
        column: column.to_owned(),
        reason,
    };
    let trigger = text(s, row, "trigger")?;
    let changes = text(s, row, "changes")?;
    Ok(Revision {
        worktree_id: text(s, row, "worktree_id")?,
        number: integer(s, row, "number")?,
        created_at: integer(s, row, "created_at")?,
        head: text_or_null(s, row, "head")?,
        dirty: integer(s, row, "dirty")? != 0,
        trigger: Trigger::of(&trigger)
            .ok_or_else(|| bad("trigger", format!("has unexpected value {trigger}")))?,
        changes: squeal_json::parse(&changes).map_err(|e| bad("changes", e.to_string()))?,
    })
}
