//! Registration, two-phase delivery with a compare-and-set acknowledgement, and atomic tell.
use super::*;
use snapshot::Snapshot;

#[derive(Clone, Debug)]
pub struct LintAck {
    pub prior: Option<LintToldMark>,
    pub reseed: bool,
    pub writes: Vec<LintViewEntry>,
    pub removals: Vec<LintCheckId>,
    pub mark: LintToldMark,
}
#[derive(Clone, Debug)]
pub struct LintNewsRead {
    pub news: Option<LintNews>,
    pub ack: Option<LintAck>,
    pub untold: Vec<LintNewsEntry>,
}
#[derive(Default, Clone, Copy)]
pub struct LintBoundary {
    pub stop: bool,
    pub ride: bool,
}
fn seed(states: &[LintKnownState], at: i64) -> Vec<LintViewEntry> {
    states
        .iter()
        .filter_map(|s| {
            let j = s.judged.as_ref()?;
            (j.outcome == JudgedOutcome::Fail).then(|| LintViewEntry {
                check: s.check.clone(),
                outcome: LintOutcome::Fail,
                fingerprint: j.fingerprint.clone(),
                told: LintTold::Count,
                told_at: at,
            })
        })
        .collect()
}
pub fn register_lint(
    db: &LintStore<impl LintConnection>,
    c: &Consumer,
    at: i64,
) -> Result<LintRegistration> {
    db.transaction(|| {
        let id = &c.worktree_id;
        let states = db.states(id, Default::default())?;
        db.clear_views(c)?;
        db.write_views(c, &seed(&states, at))?;
        let snap = Snapshot::read(db, id, at)?;
        let mark = LintToldMark {
            transition: db.last_id(id)?,
            keying: (snap.keying.seq - i64::from(!snap.keying_linted(&states))).max(0),
            failures: snap.failures,
            offs: snap.offs,
            deferred: vec![],
        };
        write_told(db, c, &mark)?;
        let s = snap.status(&states);
        Ok(LintRegistration {
            failing: s.counts.failing,
            stale: s.counts.stale,
            linting: s.linting,
            reasons: s.reasons,
        })
    })
}
pub fn read_lint_news(
    db: &LintStore<impl LintConnection>,
    c: &Consumer,
    at: i64,
    bound: Option<&CodeBound>,
    boundary: LintBoundary,
) -> Result<LintNewsRead> {
    db.read(|| step(db, c, at, bound, boundary))
}
fn step(
    db: &LintStore<impl LintConnection>,
    c: &Consumer,
    at: i64,
    bound: Option<&CodeBound>,
    boundary: LintBoundary,
) -> Result<LintNewsRead> {
    let prior = read_told(db, c)?;
    let empty = LintToldMark::default();
    let mark = prior.as_ref().unwrap_or(&empty);
    let id = &c.worktree_id;
    let snap = Snapshot::read(db, id, at)?;
    let view = db.views(c)?;
    let mut plan = news::plan(db, c, &snap, mark, &view, bound, at)?;
    let failed = snap
        .reasons
        .failed
        .clone()
        .filter(|_| snap.failures > mark.failures);
    let off = snap.reasons.off.clone().filter(|_| snap.offs > mark.offs);
    let entries: Vec<_> = plan.entries.iter().take(LINT_LISTED_MAX).cloned().collect();
    let full: HashSet<_> = entries.iter().map(|e| &e.check).collect();
    let mut summary = None;
    let mut reseed = false;
    if snap.keying.seq > mark.keying
        && let Some(reason) = snap.keying.mode
    {
        let states = db.states(id, Default::default())?;
        if snap.keying_linted(&states) {
            let counts = counts_of(&states);
            let clean = counts.failing == 0 && counts.stale == 0;
            let had_failure = view.iter().any(|v| v.outcome == LintOutcome::Fail);
            if clean
                && had_failure
                && boundary.stop
                && !boundary.ride
                && entries.is_empty()
                && failed.is_none()
                && off.is_none()
            {
                return Ok(LintNewsRead {
                    news: None,
                    ack: None,
                    untold: plan.entries,
                });
            }
            if !clean || had_failure {
                summary = Some(LintSummary {
                    reason,
                    revision: snap.keying.revision,
                    failing: counts.failing,
                    stale: counts.stale,
                });
            }
            reseed = true;
            let mut writes = seed(&states, at);
            writes.retain(|v| !full.contains(&v.check));
            writes.extend(plan.writes.into_iter().filter(|v| full.contains(&v.check)));
            plan.writes = writes;
            plan.removals.clear();
            plan.deferred.clear();
        }
    }
    for v in &mut plan.writes {
        if !full.contains(&v.check) {
            v.told = LintTold::Count;
        }
    }
    let next = LintToldMark {
        transition: db.last_id(id)?,
        keying: if reseed { snap.keying.seq } else { mark.keying },
        deferred: plan.deferred,
        failures: snap.failures,
        offs: snap.offs,
    };
    let changed = reseed || !plan.writes.is_empty() || !plan.removals.is_empty() || *mark != next;
    let ack = changed.then_some(LintAck {
        prior,
        reseed,
        writes: plan.writes,
        removals: plan.removals,
        mark: next,
    });
    let more = plan.entries.len() - entries.len();
    let news = (!entries.is_empty() || summary.is_some() || failed.is_some() || off.is_some())
        .then_some(LintNews {
            entries,
            more,
            summary,
            failed,
            off,
        });
    Ok(LintNewsRead {
        news,
        ack,
        untold: plan.entries,
    })
}
/// A delayed ack must not overwrite a newer told mark.
pub fn acknowledge_lint(
    db: &LintStore<impl LintConnection>,
    c: &Consumer,
    ack: &LintAck,
) -> Result<bool> {
    db.transaction(|| {
        if read_told(db, c)? != ack.prior {
            return Ok(false);
        }
        if ack.reseed {
            db.clear_views(c)?;
        }
        db.remove_views(c, &ack.removals)?;
        db.write_views(c, &ack.writes)?;
        write_told(db, c, &ack.mark)?;
        Ok(true)
    })
}
pub fn tell_lint(
    db: &LintStore<impl LintConnection>,
    c: &Consumer,
    at: i64,
    bound: Option<&CodeBound>,
) -> Result<Option<LintNews>> {
    let probe = read_lint_news(db, c, at, bound, Default::default())?;
    if probe.ack.is_none() {
        return Ok(probe.news);
    }
    db.transaction(|| {
        let read = step(db, c, at, bound, Default::default())?;
        if let Some(ack) = &read.ack {
            acknowledge_lint(db, c, ack)?;
        }
        Ok(read.news)
    })
}
pub fn drop_lint(db: &LintStore<impl LintConnection>, gone: &[Consumer]) -> Result<()> {
    db.transaction(|| {
        for c in gone {
            db.clear_views(c)?;
            forget_told(db, c)?;
        }
        Ok(())
    })
}
