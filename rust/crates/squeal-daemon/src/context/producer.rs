//! The seed and the confirming publication must make exactly the same join.
use super::*;
use crate::test_news::Read;
use squeal_states::{
    FingerprintRules, ScratchFailures, Witness,
    model::{KnownState, Origin},
    unsaved_run,
};
use squeal_text::check::CheckId;

pub(super) fn annotate<'a>(
    tx: &Transaction<'_>,
    pin: &Pin,
    read: &Read,
    failures: impl Iterator<Item = &'a KnownState>,
    rules: &FingerprintRules,
    newest: &newest::Newest,
) -> Result<Vec<Value>> {
    let mut verified = read.failures();
    let mut out = Vec::new();
    let mut failures = failures.peekable();
    if failures.peek().is_some() {
        let wt = &pin.key().identity().worktree_id;
        let s = Snapshot::borrowed(tx, StoreKind::Main);
        let mut rows = ScratchFailures::new(&s, wt, rules).map_err(store)?;
        let revision = read.snapshot(&rules.roots).revision;
        for state in failures {
            let (id, seen, producer) = verified.next().ok_or(Error::InvalidQuery)?;
            if seen.check != CheckId::decode(&state.check.json(), "check").map_err(invalid)?
                || seen.observed_at != state.observed_at
                || seen.seen.fingerprint.as_ref().map(J::as_str)
                    != state.fingerprint.as_deref().map(Some)
            {
                return Err(Error::InvalidQuery);
            }
            let witness = if let Some(p) = producer {
                if state.origin != Some(Origin::Own)
                    || p.run.worktree != *wt
                    || Some(p.run.revision) != state.observed_at
                    || p.run.commit != state.commit
                {
                    return Err(Error::InvalidQuery);
                }
                Some(Witness {
                    key: seen
                        .evidence
                        .result_key
                        .as_deref()
                        .filter(|k| !k.is_empty())
                        .ok_or(Error::InvalidQuery)?,
                    run: &p.run.run_id,
                    at: p.at,
                    remote: p.remote.as_deref(),
                })
            } else {
                None
            };
            let Some(place) = newest.place(state) else {
                continue; // Verified, and counted by the record.
            };
            let mut failure = states::known_failure(state, revision);
            // Verification recovered the JS units that could not round-trip via TEXT.
            if let Some(summary) = &seen.summary {
                failure.insert("summary", summary);
            }
            if let Some(location) = &seen.evidence.location {
                failure.insert("location", object! {"path" => &location.path, "line" => location.line, "column" => location.column});
            }
            if seen.evidence.unsaved.is_some() {
                failure.insert("unsaved", true);
                // As in `squeal_states::known_failures`.
                let file = state.check.test_file();
                if let Some(run) = unsaved_run(&s, wt, &file).map_err(store)? {
                    let validity = run.validity(&s, wt, &file, state.validity);
                    failure.insert("validity", validity.map_err(store)?.as_str());
                }
            } else {
                rows.attribute(id, state, witness, &mut failure)
                    .map_err(store)?;
            }
            out.push((place, Value::Object(failure)));
        }
    }
    if verified.next().is_some() {
        return Err(Error::InvalidQuery);
    }
    out.sort_by_key(|(place, _)| *place);
    let mut out: Vec<_> = out.into_iter().map(|(_, failure)| failure).collect();
    paths::annotate(tx, pin, &mut out)?;
    Ok(out)
}
