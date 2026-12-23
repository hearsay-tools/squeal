//! Row 032-448: the native owner of `refined.<worktree>` (spec 001 D2 as amended;
//! stable's owner is `src/core/scheduler/refined.ts`). Every reader holds a revision
//! above it unlisted, so a marker a stable daemon left must advance with the native
//! inventory, or the next revision stays unlisted forever.
use super::{Cursor, get, put};
use rusqlite::{Result, Transaction};
use squeal_keys::js_number::string_to_number;

/// The runner part of `cursor`'s revision is applied. Call only in the inventory
/// transaction, after `replace_exact` checked `cursor` against the durable ledger, so
/// it names exactly the revision that inventory lists. The native inventory commits
/// in one transaction, so no slice holds it back (stable's `holdPending`).
///
/// Keeps a marker only when every reader reads it as a whole number at or above the
/// revision (`readRefined`: `Number.isInteger(Number(raw))`, as `header.rs` reads it),
/// so a stale completion never lowers it. Anything else, including `Infinity`, a
/// fraction or `NaN`, is replaced by the checked revision.
pub(crate) fn applied(tx: &Transaction<'_>, cursor: &Cursor) -> Result<()> {
    let key = format!("refined.{}", cursor.id);
    let kept = get(tx, &key)?
        .map(|raw| string_to_number(&raw))
        .filter(|n| n.is_finite() && n.fract() == 0.0);
    #[allow(clippy::cast_precision_loss)] // Revisions are SQLite integers far below 2^53.
    let revision = cursor.revision as f64;
    if kept.is_none_or(|n| n < revision) {
        put(tx, &key, &cursor.revision.to_string())?;
    }
    Ok(())
}
