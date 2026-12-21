//! Row 032-448: the native owner of `refined.<worktree>` (spec 001 D2 as amended;
//! stable's owner is `src/core/scheduler/refined.ts`). Every reader holds a revision
//! above it unlisted, so a marker a stable daemon left must advance with the native
//! inventory, or the next revision stays unlisted forever.
use super::{Cursor, get, put};
use rusqlite::{Result, Transaction};
use squeal_keys::js_number::string_to_number;
use std::cmp::Ordering;

/// The runner part of `cursor`'s revision is applied. Call only in the inventory
/// transaction, after `replace_exact` checked `cursor` against the durable ledger, so
/// it names exactly the revision that inventory lists. The native inventory commits
/// in one transaction, so no slice holds it back (stable's `holdPending`).
///
/// Raises the marker as stable compares it, `!(Number(previous) >= revision)`
/// (`recordRefinedFailed`): a stale completion never lowers it, and a marker no
/// whole number reads as is replaced.
pub fn applied(tx: &Transaction<'_>, cursor: &Cursor) -> Result<()> {
    let key = format!("refined.{}", cursor.id);
    let previous = get(tx, &key)?.map_or(f64::NAN, |raw| string_to_number(&raw));
    #[allow(clippy::cast_precision_loss)] // Revisions are SQLite integers far below 2^53.
    let revision = cursor.revision as f64;
    // NaN compares as nothing: `!(NaN >= revision)` writes.
    if previous.partial_cmp(&revision).is_none_or(Ordering::is_lt) {
        put(tx, &key, &cursor.revision.to_string())?;
    }
    Ok(())
}
