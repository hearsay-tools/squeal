//! Status, details, --changed and Stop read a single committed snapshot.
use super::*;
use json::{findings, scope, subject, version};
use snapshot::Snapshot;

fn went_to_fail<'a>(
    db: &LintStore<impl LintConnection>,
    id: &str,
    states: &'a [LintKnownState],
    cut: i64,
    bound: Option<&CodeBound>,
) -> Result<Vec<(&'a LintKnownState, i64)>> {
    use LintChangeKind::*;
    let Some(bound) = bound else {
        return Ok(vec![]);
    };
    if !states
        .iter()
        .any(|s| s.outcome == LintOutcome::Fail && !s.stale)
    {
        return Ok(vec![]);
    }
    // One scan suffices: for every entry into failure after the cut, the latest
    // transition for that check must also be after the cut.
    let mut into = HashMap::new();
    for row in db.after(id, cut)? {
        let t = row.transition;
        match t.change.kind {
            FirstSeenFail | PassToFail => {
                into.insert(t.check, (t.revision, true));
            }
            kind => {
                if let Some((_, failing)) = into.get_mut(&t.check) {
                    *failing = kind == FailChanged;
                }
            }
        }
    }
    Ok(states
        .iter()
        .filter(|s| s.outcome == LintOutcome::Fail && !s.stale)
        .filter_map(|s| {
            let &(rev, failing) = into.get(&s.check)?;
            (failing && bound.owns(rev)).then_some((s, rev))
        })
        .collect())
}
fn holds(asked: &str, path: &str) -> bool {
    let dir = asked
        .strip_prefix("./")
        .unwrap_or(asked)
        .trim_end_matches('/');
    matches!(dir, "" | ".")
        || path == dir
        || path.strip_prefix(dir).is_some_and(|s| s.starts_with('/'))
}
pub fn lint_status(
    db: &LintStore<impl LintConnection>,
    id: &str,
    now: i64,
    since: Option<(Since, &CodeBound)>,
) -> Result<LintStatus> {
    db.read(|| {
        let states = db.states(id, Default::default())?;
        let snap = Snapshot::read(db, id, now)?;
        let mut status = snap.status(&states);
        status.since = since.map(|s| s.0);
        status.since_registration =
            went_to_fail(db, id, &states, snap.keying.transition, since.map(|s| s.1))?.len();
        Ok(status)
    })
}
fn detail(db: &LintStore<impl LintConnection>, s: &LintKnownState) -> Result<Value> {
    let mut o = subject(&s.check, false);
    let j = s.judged.as_ref();
    o.insert("outcome", s.outcome.as_str());
    o.insert("stale", s.stale);
    o.insert("findings", findings_of(db, s)?.as_deref().map(findings));
    o.insert("revision", j.map(|j| j.revision));
    o.insert("blob", j.map(|j| &j.blob));
    o.insert("reason", s.reason.as_deref());
    Ok(o.into())
}
fn shown<'a>(
    states: &'a [LintKnownState],
    paths: Option<&[String]>,
    col: &squeal_code::Collation,
) -> (Vec<&'a LintKnownState>, Vec<String>) {
    let mut shown = vec![];
    let mut empty = vec![];
    if let Some(paths) = paths {
        let mut seen = HashSet::new();
        for p in paths {
            let mut found = false;
            for s in states.iter().filter(|s| holds(p, &s.check.path)) {
                found = true;
                if seen.insert(&s.check) {
                    shown.push(s);
                }
            }
            if !found {
                empty.push(p.clone());
            }
        }
    } else {
        shown.extend(states.iter().filter(|s| s.outcome == LintOutcome::Fail));
        let revision = |s: &LintKnownState| s.judged.as_ref().map_or(0, |j| j.revision);
        shown.sort_by(|a, b| {
            revision(b)
                .cmp(&revision(a))
                .then_with(|| col.compare(&a.check.path, &b.check.path))
        });
    }
    (shown, empty)
}
pub fn lint_details(
    db: &LintStore<impl LintConnection>,
    id: &str,
    now: i64,
    paths: Option<&[String]>,
) -> Result<Value> {
    db.read(|| {
        let states = db.states(id, Default::default())?;
        let snap = Snapshot::read(db, id, now)?;
        let status = snap.status(&states);
        let c = status.counts;
        let col = squeal_code::Collation::new("en");
        let (shown, empty) = shown(&states, paths, &col);
        let mut o = version();
        o.insert(
            "files",
            shown
                .into_iter()
                .map(|s| detail(db, s))
                .collect::<Result<Vec<_>>>()?,
        );
        let (not_linted, waiting) = if snap.keyed() {
            (empty, vec![])
        } else {
            (vec![], empty)
        };
        o.insert("notLinted", not_linted);
        o.insert("waiting", waiting);
        o.insert("pending", c.pending as i64);
        o.insert("stale", c.stale as i64);
        o.insert("unknown", c.unknown as i64);
        let mut unknown: Vec<_> = states
            .iter()
            .filter(|s| s.outcome == LintOutcome::Unknown)
            .collect();
        unknown.sort_by(|a, b| {
            col.compare(&a.check.path, &b.check.path)
                .then(a.check.tool.cmp(&b.check.tool))
        });
        let unknown: Vec<_> = unknown
            .into_iter()
            .take(UNKNOWN_FILES_LISTED)
            .map(|s| {
                let mut o = subject(&s.check, false);
                o.insert("reason", s.reason.as_deref());
                o
            })
            .collect();
        o.insert("unknownFiles", unknown);
        if let Some(p) = status.linting {
            p.append(&mut o);
        }
        status.reasons.append(&mut o);
        Ok(o.into())
    })
}
fn changed_entry(
    db: &LintStore<impl LintConnection>,
    t: &LintTransition,
    s: Option<&LintKnownState>,
) -> Result<Object> {
    let mut o = subject(&t.check, false);
    let j = s.and_then(|s| s.judged.as_ref());
    o.insert("kind", t.change.kind.as_str());
    o.insert("added", findings(&t.change.added));
    o.insert("removed", findings(&t.change.removed));
    o.insert("revision", t.revision);
    o.insert("outcome", s.map(|s| s.outcome.as_str()));
    o.insert("stale", s.is_some_and(|s| s.stale));
    o.insert(
        "findings",
        s.map(|s| findings_of(db, s))
            .transpose()?
            .flatten()
            .map(|f| f.len() as i64),
    );
    o.insert("blob", j.map(|j| &j.blob));
    o.insert("judgedAt", j.map(|j| j.revision));
    o.insert("reason", s.and_then(|s| s.reason.as_deref()));
    Ok(o)
}
pub fn lint_changed(
    db: &LintStore<impl LintConnection>,
    id: &str,
    since: Option<(Since, &CodeBound)>,
    paths: Option<&[String]>,
) -> Result<Value> {
    db.read(|| {
        let mut last = vec![];
        if let Some((_, b)) = since {
            last.extend(
                db.latest(id)?
                    .into_iter()
                    .map(|r| r.transition)
                    .filter(|t| {
                        b.owns(t.revision)
                            && paths.is_none_or(|ps| ps.iter().any(|p| holds(p, &t.check.path)))
                    }),
            );
        }
        let paths: Vec<_> = last.iter().map(|t| t.check.path.clone()).collect();
        let states = db.states(
            id,
            LintStateFilter {
                paths: Some(&paths),
                ..Default::default()
            },
        )?;
        let states: HashMap<_, _> = states.iter().map(|s| (&s.check, s)).collect();
        let col = squeal_code::Collation::new("en");
        last.sort_by(|a, b| {
            b.revision
                .cmp(&a.revision)
                .then_with(|| col.compare(&a.check.path, &b.check.path))
        });
        let entries = last
            .iter()
            .map(|t| changed_entry(db, t, states.get(&t.check).copied()))
            .collect::<Result<Vec<_>>>()?;
        let mut o = version();
        o.insert("since", scope(since.map(|s| s.0)));
        o.insert("entries", entries);
        Snapshot::read(db, id, 0)?.reasons.append(&mut o);
        Ok(o.into())
    })
}
pub fn lint_stop(
    db: &LintStore<impl LintConnection>,
    id: &str,
    blocking: bool,
    bound: Option<&CodeBound>,
) -> Result<Option<Value>> {
    if !blocking {
        return Ok(None);
    }
    db.read(|| {
        let states = db.states(id, Default::default())?;
        let snap = Snapshot::read(db, id, 0)?;
        let c = counts_of(&states);
        let mut files = vec![];
        for (s, revision) in went_to_fail(db, id, &states, snap.keying.transition, bound)? {
            let mut o = subject(&s.check, false);
            o.insert("findings", findings_of(db, s)?.map(|f| f.len() as i64));
            o.insert("revision", revision);
            files.push(o);
        }
        let not_current = object! {
            "pending" => c.pending as i64,
            "stale" => c.stale as i64,
            "unknown" => c.unknown as i64
        };
        Ok(Some(
            object! {"v" => 1_i64, "files" => files, "notCurrent" => not_current},
        ))
    })
}
