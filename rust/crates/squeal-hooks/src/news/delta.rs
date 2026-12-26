use super::{
    Entry, History, Kind, Mark, Observation, Outcome, Patch, Plan, Snapshot, TempRoots, View,
};
use squeal_json::JsString;
use squeal_text::check::CheckId;
use std::collections::HashMap;

pub fn same_fingerprint(roots: &TempRoots, a: Option<&JsString>, b: Option<&JsString>) -> bool {
    a == b
        || a.zip(b).is_some_and(|(a, b)| {
            roots.renormalize_fingerprint(a) == roots.renormalize_fingerprint(b)
        })
}

pub fn transition(roots: &TempRoots, from: Option<&Observation>, to: &Observation) -> Option<Kind> {
    use Outcome::*;
    match (from.map(|o| o.outcome), to.outcome) {
        (Some(Pass), Fail) => Some(Kind::PassToFail),
        (Some(Fail), Fail) => (!same_fingerprint(
            roots,
            from.and_then(|o| o.fingerprint.as_ref()),
            to.fingerprint.as_ref(),
        ))
        .then_some(Kind::FailChanged),
        (_, Fail) => Some(Kind::FirstSeenFail),
        (Some(Fail), Pass) => Some(Kind::FailToPass),
        (Some(Pass | Fail), Unknown) => Some(Kind::ToUnknown),
        _ => None,
    }
}

fn before_failing(roots: &TempRoots, history: &[History], seen: &Observation) -> Option<Outcome> {
    let last = &history.last()?.to;
    if last.outcome != Outcome::Fail
        || !same_fingerprint(roots, last.fingerprint.as_ref(), seen.fingerprint.as_ref())
    {
        return None;
    }
    let mut back = history.iter().rev();
    let from = back.find(|h| h.kind != Kind::FailChanged)?.from?;
    if from == Outcome::Unknown {
        for step in back.take_while(|h| h.to.outcome == Outcome::Unknown) {
            match step.from {
                Some(Outcome::Pass) => return Some(Outcome::Pass),
                Some(Outcome::Unknown) => continue,
                _ => break,
            }
        }
    }
    Some(from)
}

/// A skip has no step of its own, so a pass can show only as a `from`.
fn passed(history: &[History]) -> bool {
    let pass = Some(Outcome::Pass);
    (history.iter()).any(|h| h.from == pass || Some(h.to.outcome) == pass)
}

// Use the typed identity, not a possibly capped name or a lossy UTF-8 conversion.
fn identity(c: &CheckId) -> (u8, &JsString, &JsString, Option<&JsString>) {
    match c {
        CheckId::Test {
            project,
            test_path,
            full_name,
        } => (0, project, test_path, Some(full_name)),
        CheckId::File { project, test_path } => (1, project, test_path, None),
        CheckId::Setup { project, test_path } => (2, project, test_path, None),
    }
}

fn rank(entry: &Entry<'_>) -> u8 {
    match entry.kind {
        Kind::FirstSeenFail if entry.baseline => 2,
        Kind::PassToFail | Kind::FirstSeenFail => 0,
        Kind::FailChanged => 1,
        Kind::ToUnknown => 3,
        Kind::FailToPass => 4,
        Kind::FailRetired => 5,
    }
}

/// No filter: unrestricted delivery, including silent first observations and removals.
/// A peek or waiter writes *only* entries it keeps, never an implicit pass mark.
pub fn plan<'a>(input: &Snapshot<'a>, keep: Option<&dyn Fn(&Entry<'_>) -> bool>) -> Plan<'a> {
    let Snapshot {
        roots,
        fresh,
        changes,
        revision,
        at,
        view,
        states,
        high_mark,
        mark,
        passes,
    } = *input;
    let mut told: HashMap<_, _> = view.iter().map(|v| (identity(&v.check), &v.seen)).collect();
    let mut patch = Patch::default();
    let mut entries = Vec::new();
    let mut still_failing = Vec::new();
    let pass = Observation::new(Outcome::Pass);
    for state in states {
        let check = &state.check;
        let explicit = told.remove(&identity(check));
        let implicit =
            high_mark.is_some() && state.born.zip(mark).is_some_and(|(b, m)| b <= m.mark);
        let before = explicit.or(implicit.then_some(&pass));
        let seen = &state.seen;
        let unproved = state.evidence.unproved;
        if seen.outcome == Outcome::Fail
            || (unproved && before.is_some_and(|b| b.outcome == Outcome::Fail))
        {
            still_failing.push(check);
        }
        if unproved {
            // What was told stays told. An untold check must not become a
            // told pass under an advanced mark.
            if before.is_none() && keep.is_none() {
                patch.writes.push(View {
                    check: check.clone(),
                    seen: Observation::new(Outcome::Unknown),
                    told_at: at,
                });
            }
            continue;
        }
        // The check was gone since, and no hook could prove that: its failure
        // is a new one (032-962).
        let returned = seen.outcome == Outcome::Fail
            && transition(roots, before, seen).is_none()
            && state.history.iter().any(|h| h.from.is_none());
        let before = before.filter(|_| !returned);
        let prior = if seen.outcome != Outcome::Fail {
            None
        } else if before.is_none_or(|b| b.outcome == Outcome::Unknown) {
            before_failing(roots, &state.history, seen).map(Observation::new)
        } else {
            // A told failure that passed since is a new one, also when nobody
            // was told of the pass: that hook can end before its vote
            // (032-576). What came after the pass, as a skip, changes nothing.
            (transition(roots, before, seen).is_none() && passed(&state.history))
                .then(|| pass.clone())
        };
        let from = if before.is_none() || prior.as_ref() == Some(&pass) {
            prior.as_ref()
        } else {
            before
        };
        if let Some(kind) = transition(roots, from, seen) {
            let from = from.map(|o| o.outcome);
            if kind == Kind::ToUnknown
                && from == Some(Outcome::Pass)
                && changes.is_some_and(|c| c.own_edit(state))
            {
                continue;
            }
            let baseline = kind == Kind::FirstSeenFail
                && state.baseline.as_ref().is_some_and(|fp| {
                    same_fingerprint(
                        roots,
                        Some(fp),
                        Some(seen.fingerprint.as_ref().unwrap_or(&JsString::new())),
                    )
                });
            let entry = Entry {
                check,
                kind,
                from,
                validity: Some(state.effective_validity(fresh)),
                facts: state.attribute(kind, from, changes, fresh),
                observed_at: state.observed_at.unwrap_or(revision),
                baseline,
                state: Some(state),
                retired_fingerprint: None,
            };
            if keep.is_some_and(|k| !k(&entry)) {
                continue;
            }
            entries.push(entry);
        } else if before.is_some() || keep.is_some() {
            continue;
        }
        if let Some(mark) = high_mark
            && keep.is_none()
            && explicit.is_none()
            && seen.outcome == Outcome::Pass
        {
            patch.advance = Some(Mark { mark, at });
        } else {
            // A result can be stamped after `at` and still be in this read.
            let last = state.history.last().map_or(at, |h| h.at);
            patch.writes.push(View {
                check: check.clone(),
                seen: seen.clone(),
                told_at: at.max(last),
            });
        }
    }
    for v in view {
        if !told.contains_key(&identity(&v.check)) {
            continue;
        }
        if v.seen.outcome == Outcome::Fail {
            let entry = Entry {
                check: &v.check,
                kind: Kind::FailRetired,
                from: Some(Outcome::Fail),
                observed_at: revision,
                baseline: false,
                state: None,
                validity: None,
                facts: Default::default(),
                retired_fingerprint: v.seen.fingerprint.as_ref(),
            };
            if keep.is_some_and(|k| !k(&entry)) {
                continue;
            }
            entries.push(entry);
        } else if keep.is_some() {
            continue;
        }
        patch.removals.push(v.check.clone());
    }
    if passes && keep.is_none() {
        patch.advance = high_mark.map(|mark| Mark { mark, at });
    }
    entries.sort_by_key(rank);
    Plan {
        still_failing,
        revision,
        entries,
        patch,
    }
}
