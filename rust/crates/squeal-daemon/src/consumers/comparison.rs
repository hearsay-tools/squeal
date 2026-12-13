//! Tag 12 compares observations. It never restores a receipt, turn or mark.
use super::{Key, LeaveStamp, Pin, Slot};
use crate::socket::native::{Prior, Stamp};
use rusqlite::{Error, Result, Transaction};
use squeal_hooks::{Action, Event, Harness, Hook};

/// Capture in the preflight Main snapshot. `local` is the consumer resolved
/// under lifecycle exclusion, not inferred from a request. None observes
/// absence only here, not continuously until the next admission.
pub fn preflight(
    tx: &Transaction<'_>,
    key: &Key,
    local: Option<&Pin>,
    harness: Harness,
) -> Result<Option<Stamp>> {
    match local {
        None if key.resolve(tx)?.is_none() => Ok(None),
        Some(c) if c.key() == key && c.harness(tx)? == harness => {
            Ok(Some(c.turn_stamp(tx)?.stamp(None)))
        }
        _ => Err(Error::QueryReturnedNoRows),
    }
}

/// After tag 12 validation and **local** pin resolution, compare in the same
/// Main snapshot as the decision. Recheck `book.quiescent` on that receipt
/// pin afterwards and repeat the guards at mutation. Never bind after reading.
/// A mismatch is an error. Success returns only a locally verified child mark,
/// or None for other admissions. A wait record is registration-wide, not a
/// handoff, proof of elapsed time, or an event token.
pub fn compare_prior(
    tx: &Transaction<'_>,
    key: &Key,
    local: Option<&Pin>,
    hook: &Hook,
    prior: &Prior,
) -> Result<Option<LeaveStamp>> {
    let id = key.identity();
    if hook.session != id.session_id.as_str() || hook.agent != id.agent_id.as_str() {
        return Err(Error::QueryReturnedNoRows);
    }
    let prepare = match &hook.action {
        Action::Prepare(p) => p,
        Action::PrepareKept(p) if matches!(prior, Prior::Paired) => p,
        _ => return Err(Error::InvalidQuery),
    };
    let observed = preflight(tx, key, local, hook.harness)?;
    let pinned = prepare.generation.as_ref();
    match (prior, local, observed) {
        (Prior::Missing, None, None) if pinned.is_none() => Ok(None),
        (Prior::Paired, Some(c), _) if pinned == Some(c.generation()) => Ok(None),
        (Prior::Expected(expected), Some(c), Some(mut actual))
            if pinned.is_none_or(|g| g == c.generation()) =>
        {
            let leave = match prepare.event {
                Event::SubagentStop { fork: false, .. } => {
                    let mark = c.leave_stamp(tx)?.ok_or(Error::QueryReturnedNoRows)?;
                    actual.leave = Some(mark.native());
                    Some(mark)
                }
                Event::StopSlow { guarded: false }
                    if !c.read(tx, Slot::StopWait)?.waits(hook.harness) =>
                {
                    return Err(Error::QueryReturnedNoRows);
                }
                _ => None,
            };
            if actual != *expected {
                return Err(Error::QueryReturnedNoRows);
            }
            Ok(leave)
        }
        _ => Err(Error::QueryReturnedNoRows),
    }
}
