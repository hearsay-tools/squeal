//! Changes after a told mark. Reconcile evidence only from the current keying and the
//! consumer's own revisions. Keep an individual cursor for each unsettled check.
use super::*;
use snapshot::Snapshot;

#[derive(Default)]
pub(super) struct Plan {
    pub entries: Vec<LintNewsEntry>,
    pub writes: Vec<LintViewEntry>,
    pub removals: Vec<LintCheckId>,
    pub deferred: Vec<(LintCheckId, i64)>,
}

/// Cancel opposite evidence by the raw rule and message, preserving first-seen group order.
pub fn net_change(ts: &[&LintTransition]) -> FindingDelta {
    let mut index = HashMap::new();
    let mut groups = Vec::new();
    for t in ts {
        for (adding, items) in [(true, &t.change.added), (false, &t.change.removed)] {
            for f in items {
                let i = *index.entry((&f.rule, &f.message)).or_insert_with(|| {
                    groups.push((Vec::new(), Vec::new()));
                    groups.len() - 1
                });
                if adding {
                    groups[i].0.push(f);
                } else {
                    groups[i].1.push(f);
                }
            }
        }
    }
    let mut added = vec![];
    let mut removed = vec![];
    for (a, r) in groups {
        added.extend(a.iter().skip(r.len()).copied().cloned());
        removed.extend(
            r.iter()
                .take(r.len().saturating_sub(a.len()))
                .copied()
                .cloned(),
        );
    }
    FindingDelta { added, removed }
}
fn rank(kind: LintChangeKind) -> u8 {
    match kind {
        LintChangeKind::Removed => 2,
        LintChangeKind::FailToPass => 1,
        _ => 0,
    }
}

pub(super) fn plan(
    db: &LintStore<impl LintConnection>,
    c: &Consumer,
    snap: &Snapshot,
    mark: &LintToldMark,
    view: &[LintViewEntry],
    bound: Option<&CodeBound>,
    at: i64,
) -> Result<Plan> {
    let records = db.after(&c.worktree_id, from_id(mark))?;
    let mut bases: HashMap<_, _> = mark.deferred.iter().cloned().collect();
    let mut groups = HashMap::<_, Vec<_>>::new();
    for row in &records {
        let check = &row.transition.check;
        let base = bases.get(check).copied().unwrap_or(mark.transition);
        if row.id <= base {
            continue;
        }
        bases.insert(check.clone(), base);
        if row.id > snap.keying.transition {
            groups.entry(check).or_default().push(&row.transition);
        }
    }
    let mut plan = Plan::default();
    if bases.is_empty() {
        return Ok(plan);
    }
    let paths: Vec<_> = bases.keys().map(|id| id.path.clone()).collect();
    let states = db.states(
        &c.worktree_id,
        LintStateFilter {
            paths: Some(&paths),
            ..Default::default()
        },
    )?;
    let states: HashMap<_, _> = states.iter().map(|s| (&s.check, s)).collect();
    let view: HashMap<_, _> = view.iter().map(|v| (&v.check, v)).collect();
    let mut keys: Vec<_> = bases.into_iter().collect();
    keys.sort_by_cached_key(|(id, _)| lint_check_name(id).encode_utf16().collect::<Vec<_>>());
    for (check, base) in keys {
        let now = states.get(&check).copied();
        if now.is_some_and(|s| {
            s.judged.is_none()
                || !(s.outcome == LintOutcome::Fail || s.outcome == LintOutcome::Pass && !s.stale)
        }) {
            plan.deferred.push((check, base));
            continue;
        }
        let told = view.get(&check);
        let was = told.is_some_and(|v| v.outcome == LintOutcome::Fail);
        let failing = now.filter(|s| s.outcome == LintOutcome::Fail);
        let fingerprint = failing.and_then(|s| s.judged.as_ref()?.fingerprint.clone());
        if was == failing.is_some()
            && (!was || told.and_then(|v| v.fingerprint.as_ref()) == fingerprint.as_ref())
        {
            continue;
        }
        let ts = groups.remove(&check).unwrap_or_default();
        let own = |t: &LintTransition| bound.is_none_or(|b| b.owns(t.revision));
        let last = ts.last().copied().filter(|t| own(t));
        let ours: Vec<_> = ts.into_iter().filter(|t| own(t)).collect();
        let FindingDelta { added, removed } = net_change(&ours);
        let tell = last.filter(|_| !added.is_empty() || !removed.is_empty());
        if failing.is_some() {
            plan.writes.push(LintViewEntry {
                check: check.clone(),
                outcome: LintOutcome::Fail,
                fingerprint,
                told: if tell.is_some() {
                    LintTold::Full
                } else {
                    LintTold::Count
                },
                told_at: at,
            });
        } else if told.is_some() {
            plan.removals.push(check.clone());
        }
        let Some(last) = tell else { continue };
        use LintChangeKind::*;
        let kind = match now {
            None => Removed,
            Some(s) if s.outcome == LintOutcome::Pass => FailToPass,
            _ if was => FailChanged,
            _ if ours[0].change.kind == FirstSeenFail => FirstSeenFail,
            _ => PassToFail,
        };
        let findings = match failing {
            Some(s) => findings_of(db, s)?.map(|f| f.len()),
            None => Some(0),
        };
        plan.entries.push(LintNewsEntry {
            check,
            change: LintChange {
                kind,
                added,
                removed,
            },
            findings,
            revision: last.revision,
            stale: now.is_some_and(|s| s.stale),
        });
    }
    plan.entries.sort_by_key(|e| rank(e.change.kind));
    Ok(plan)
}
