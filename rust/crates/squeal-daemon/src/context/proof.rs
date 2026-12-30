use super::*;
use squeal_engine::outcomes::{Check, Outcome};
use squeal_scheduler::Phase;
use squeal_states::model::Phase as Pending;
use std::{
    cell::Cell,
    collections::HashMap,
    time::{Duration, Instant},
};

/// Bind every current result to the same SQL snapshot. The inventory and
/// key query are ordered by project/path; the check comparison borrows TEXT.
pub(super) fn check(
    e: &Evidence,
    tx: &Transaction<'_>,
    id: &str,
    rev: i64,
    keys: &mut [KeyRow],
) -> Result<bool> {
    if !e.fresh
        || e.worktree != id
        || e.revision != rev
        || e.files.len() != keys.len()
        || keys.len() > crate::test_news::FILES
    {
        return Err(Error::InvalidQuery);
    }
    // A prior successful check for this exact owner projection and SQL
    // epoch proves the current check set, not the live phases in this copy.
    let epoch = crate::writer::epoch(tx);
    let checked = epoch
        .as_ref()
        .and_then(|v| v.current.get())
        .map(AsRef::as_ref)
        == Some(e);
    let mut phase_override = false;
    // Take each match once without copying either engine or SQLite strings.
    // SQLite lends its keys only until the next row.
    let mut expected = HashMap::new();
    for (f, k) in e.files.iter().zip(keys) {
        let pending = match f.phase {
            Some(Phase::Queued) => Some(Pending::Queued),
            Some(Phase::Running(_)) => Some(Pending::Running),
            _ => None,
        };
        if f.project != k.test_file.project
            || f.path != k.test_file.path
            || k.key.as_deref() != f.verified_key()
            || (pending.is_some() && f.current)
        {
            return Err(Error::InvalidQuery);
        }
        if k.pending.is_some() && k.pending != pending {
            return Err(phase_differs(epoch.as_deref(), id));
        }
        phase_override |= k.pending != pending;
        k.pending = pending;
        // Its rows still have to be the results that the engine knows. What
        // the hooks read then has them as pending, never as current.
        let again = f.runs_again();
        if checked || !(f.current || again) {
            continue;
        }
        let known = f.known.as_ref().ok_or(Error::InvalidQuery)?;
        if !f.keyed || known.key.as_ref() != Some(&f.key) || known.checks.is_empty() {
            return Err(Error::InvalidQuery);
        }
        for c in &known.checks {
            let name = match &c.check {
                Check::Setup => return Err(Error::InvalidQuery),
                Check::File => None,
                Check::Test(n) => Some(n.as_str().ok_or(Error::InvalidQuery)?),
            };
            let outcome = match c.outcome {
                Outcome::Pass => "pass",
                Outcome::Fail => "fail",
                Outcome::Skip => "skip",
                Outcome::Unknown if again => continue,
                Outcome::Unknown => return Err(Error::InvalidQuery),
            };
            let fingerprint = c
                .fingerprint
                .as_ref()
                .map(|fp| fp.as_str().ok_or(Error::InvalidQuery))
                .transpose()?;
            if expected
                .insert(
                    (f.project.as_str(), f.path.as_str(), name),
                    (Cell::new(Some((outcome, fingerprint))), again),
                )
                .is_some()
            {
                return Err(Error::InvalidQuery);
            }
        }
    }
    if checked {
        return Ok(phase_override);
    }
    let mut q = tx.prepare(
        "SELECT c.kind,c.project,c.test_path,c.full_name,s.outcome,s.fingerprint
             FROM known_states s LEFT JOIN checks c ON c.id=s.check_id
             WHERE s.worktree_id=? AND s.validity='current'",
    )?;
    let mut rows = q.query([id])?;
    #[cfg(test)]
    super::STATUS_QUERIES.set(super::STATUS_QUERIES.get() + 1);
    while let Some(r) = rows.next()? {
        let name = match r.get_ref(0)?.as_str()? {
            // A setup belongs to the worktree, not a file key.
            "setup" => continue,
            "file" => None,
            "test" => Some(r.get_ref(3)?.as_str()?),
            _ => return Err(Error::InvalidQuery),
        };
        let key = (r.get_ref(1)?.as_str()?, r.get_ref(2)?.as_str()?, name);
        if expected.get(&key).and_then(|(row, _)| row.take())
            != Some((r.get_ref(4)?.as_str()?, r.get_ref(5)?.as_str_or_null()?))
        {
            return Err(Error::InvalidQuery);
        }
    }
    if (expected.values()).any(|(row, again)| !again && row.get().is_some()) {
        return Err(Error::InvalidQuery);
    }
    if let Some(v) = epoch
        && let Some(proof) = v.evidence().filter(|proof| proof.as_ref() == e)
    {
        let _ = v.current.set(proof.clone());
    }
    Ok(phase_override)
}

/// A run writes its start beside the engine's own step, so the row and the
/// engine's copy can be of two moments (032-606). That is no damage: another
/// read finds them equal. A phase that still differs so long after, with no
/// write to this worktree's rows since, is wrong.
fn phase_differs(epoch: Option<&crate::test_news::cache::Epoch>, id: &str) -> Error {
    let first = epoch.map(|e| e.disputed.get_or_init(|| (id.into(), Instant::now())));
    if first.is_some_and(|(wt, at)| wt == id && at.elapsed() >= SETTLES) {
        return Error::InvalidQuery;
    }
    crate::hook_read::Moved::sql("a run started or ended")
}
/// Far more than a claim waits for the writer.
const SETTLES: Duration = Duration::from_secs(1);

pub(super) fn historical(states: &mut WorktreeStates) {
    for g in &mut states.groups {
        if g.validity == Validity::Current {
            g.validity = Validity::Stale;
            g.origin = None
        }
    }
    for (_, f) in &mut states.files {
        f.current_at = None;
        f.current_up_to = None;
        for tally in [&mut f.all, &mut f.checks] {
            tally.validity[Validity::Stale.index()] +=
                std::mem::take(&mut tally.validity[Validity::Current.index()]);
        }
    }
    for state in &mut states.notable {
        if state.validity == Validity::Current {
            state.validity = Validity::Stale
        }
    }
}
