use super::{Budget, Collected, RecordedClass, budget::CHECKS, evidence, identity};
use crate::consumers::{Pin, View};
use rusqlite::{Error, Result, Row, Transaction, params};
use squeal_hooks::news::{
    self, CheckId, History, Kind, Mark, Observation, Outcome, State, Validity,
};
use squeal_json::{JsString, Value};
use squeal_states::model;

pub(super) fn prior(
    tx: &Transaction<'_>,
    pin: &Pin,
    b: &mut Budget,
) -> Result<(View, Option<Mark>, i64)> {
    let c = pin.key().identity();
    let w = &c.worktree_id;
    // Pin::view also reads implied membership. Refuse oversize inputs before
    // that full read, including the shared slot objects it has to decode.
    let mut q = tx.prepare(
        "SELECT key,value FROM meta WHERE key IN
        ('dev.inventory.growth','dev.consumer-generation:'||?1,'view-mark:'||?1,'registered-keys:'||?1,
         'revision-registered:'||?1,'states-marker.'||?1,'dev.ledger.'||?1||'.stamp') ORDER BY key",
    )?;
    let mut rows = q.query([w])?;
    while let Some(row) = rows.next()? {
        b.row(row)?;
    }
    let mut q = tx.prepare(
        "SELECT check_id,outcome,fingerprint,told_at FROM consumer_views
        WHERE worktree_id=? AND session_id=? AND agent_id=? ORDER BY check_id",
    )?;
    let mut rows = q.query(params![w, c.session_id, c.agent_id])?;
    let mut n = 0;
    while let Some(row) = rows.next()? {
        n += 1;
        if n > CHECKS {
            return Err(Error::InvalidQuery);
        }
        b.row(row)?;
    }
    tx.query_row(
        "SELECT count(*) FROM (SELECT 1 FROM state_born WHERE worktree_id=? LIMIT ?)",
        params![w, CHECKS as i64 + 1],
        |r| {
            if r.get::<_, i64>(0)? > CHECKS as i64 {
                return Err(Error::InvalidQuery);
            }
            Ok(())
        },
    )?;
    let revision = tx.query_row(
        "SELECT coalesce(max(number),0) FROM revisions WHERE worktree_id=?",
        [w],
        |r| {
            b.row(r)?;
            r.get(0)
        },
    )?;
    let prior = pin.view(tx)?;
    let mark = prior
        .mark()
        .map(|m| -> Result<_> {
            let mark = m["mark"].as_i64().ok_or(Error::InvalidQuery)?;
            if mark < 0 || Some(mark) > prior.high() {
                return Err(Error::InvalidQuery);
            }
            Ok(Mark {
                mark,
                at: m["at"].as_i64().ok_or(Error::InvalidQuery)?,
            })
        })
        .transpose()?;
    Ok((prior, mark, revision))
}

fn outcome(s: &str) -> Result<Outcome> {
    match s {
        "pass" => Ok(Outcome::Pass),
        "fail" => Ok(Outcome::Fail),
        "skip" => Ok(Outcome::Skip),
        "unknown" => Ok(Outcome::Unknown),
        _ => Err(Error::InvalidQuery),
    }
}

fn history(tx: &Transaction<'_>, wt: &str, id: i64, b: &mut Budget) -> Result<Vec<History>> {
    let mut q = tx.prepare(
        "SELECT kind,from_outcome,to_outcome,to_fingerprint FROM transitions
        WHERE worktree_id=? AND check_id=? ORDER BY id",
    )?;
    let mut rows = q.query(params![wt, id])?;
    let mut out = vec![];
    while let Some(r) = rows.next()? {
        b.row(r)?;
        let kind = match r.get_ref(0)?.as_str()? {
            "pass-to-fail" => Kind::PassToFail,
            "first-seen-fail" => Kind::FirstSeenFail,
            "fail-changed" => Kind::FailChanged,
            "fail-to-pass" => Kind::FailToPass,
            "to-unknown" => Kind::ToUnknown,
            _ => return Err(Error::InvalidQuery),
        };
        out.push(History {
            kind,
            from: r
                .get::<_, Option<String>>(1)?
                .as_deref()
                .map(outcome)
                .transpose()?,
            to: Observation {
                outcome: outcome(r.get_ref(2)?.as_str()?)?,
                fingerprint: js(r, 3)?,
            },
        });
    }
    Ok(out)
}

pub(super) fn js(r: &Row<'_>, i: usize) -> Result<Option<JsString>> {
    Ok(r.get::<_, Option<String>>(i)?.map(Into::into))
}

fn check(r: &Row<'_>) -> Result<model::CheckId> {
    let kind = model::Kind::of(r.get_ref(3)?.as_str()?).ok_or(Error::InvalidQuery)?;
    let project = r.get_ref(1)?.as_str()?;
    let test_path = r.get_ref(2)?.as_str()?;
    let full_name = r.get_ref(4)?.as_str()?;
    if [project, test_path, full_name]
        .iter()
        .any(|s| s.contains('\0'))
        || (kind != model::Kind::Test && !full_name.is_empty())
    {
        return Err(Error::InvalidQuery);
    }
    Ok(model::CheckId {
        kind,
        project: project.into(),
        test_path: test_path.into(),
        full_name: (kind == model::Kind::Test).then(|| full_name.into()),
    })
}

fn display(stored: &model::CheckId) -> CheckId {
    let project = stored.project.as_str().into();
    let test_path = stored.test_path.as_str().into();
    match stored.kind {
        model::Kind::Test => CheckId::Test {
            project,
            test_path,
            full_name: stored.full_name.as_deref().unwrap().into(),
        },
        model::Kind::File => CheckId::File { project, test_path },
        model::Kind::Setup => CheckId::Setup { project, test_path },
    }
}

// LEFT JOIN from membership: a missing identity is an error, not a retirement.
const CHECKS_SQL: &str = "WITH ids(id) AS (
    SELECT check_id FROM known_states WHERE worktree_id=?1 UNION
    SELECT check_id FROM consumer_views WHERE worktree_id=?1 AND session_id=?2 AND agent_id=?3)
    SELECT i.id,c.project,c.test_path,c.kind,c.full_name,s.outcome,s.validity,s.observed_at,
           s.summary,s.fingerprint,b.id,s.location_path,s.location_line,s.location_column,
           s.origin_kind,s.origin_worktree,s.origin_commit,s.pending_phase,s.commit_sha
    FROM ids i LEFT JOIN checks c ON c.id=i.id
    LEFT JOIN known_states s ON s.worktree_id=?1 AND s.check_id=i.id
    LEFT JOIN state_born b ON b.worktree_id=?1 AND b.check_id=i.id
    ORDER BY c.project,c.test_path,c.kind,c.full_name";

pub(super) enum Target<'a> {
    Full(&'a View, &'a mut Collected),
    Guard(&'a View, &'a mut Vec<Checked>),
}

pub(super) struct Checked {
    pub id: i64,
    pub check: model::CheckId,
    pub seen: Option<Observation>,
}

pub(super) fn collect(
    tx: &Transaction<'_>,
    pin: &Pin,
    mut target: Target<'_>,
    b: &mut Budget,
) -> Result<()> {
    let c = pin.key().identity();
    let w = &c.worktree_id;
    let output = match &mut target {
        Target::Full(_, read) => Some(&mut **read),
        Target::Guard(..) => None,
    };
    let context = evidence::Context::load(tx, pin, output, b)?;
    let mut q = tx.prepare(CHECKS_SQL)?;
    let mut rows = q.query(params![w, c.session_id, c.agent_id])?;
    let mut count = 0;
    while let Some(r) = rows.next()? {
        b.row(r)?;
        let id = r.get(0)?;
        let stored = check(r)?;
        let seen = r.get_ref(5)?.as_str_or_null()?;
        let (prior, check) = match &mut target {
            Target::Full(prior, read) => {
                let check = display(&stored);
                let member = super::Member {
                    id,
                    state: seen.map(|_| read.states.len()),
                };
                if read.ids.insert(identity(&check), member).is_some() {
                    return Err(Error::InvalidQuery);
                }
                if let Some(entry) = prior.stored().get(&id) {
                    read.view.push(news::View {
                        check: check.clone(),
                        told_at: entry.told_at,
                        seen: Observation {
                            outcome: super::proof::outcome(entry.outcome),
                            fingerprint: entry.fingerprint.as_ref().map(Into::into),
                        },
                    });
                }
                (*prior, Some(check))
            }
            Target::Guard(prior, checks) => {
                // CHECKS_SQL orders by the entire validated identity, including
                // retired rows. Equal identities must be adjacent.
                if checks.last().is_some_and(|last| last.check == stored) {
                    return Err(Error::InvalidQuery);
                }
                (*prior, None)
            }
        };
        let Some(seen) = seen else {
            if let Target::Guard(_, checks) = &mut target {
                checks.push(Checked {
                    id,
                    check: stored,
                    seen: None,
                });
            }
            continue;
        };
        count += 1;
        let born: i64 = r.get(10)?;
        if count > CHECKS || born <= 0 || Some(born) > prior.high() {
            return Err(Error::InvalidQuery);
        }
        let seen = Observation {
            outcome: outcome(seen)?,
            fingerprint: js(r, 9)?,
        };
        let failed = seen.outcome == Outcome::Fail;
        let validity = Validity::decode(&Value::from(r.get_ref(6)?.as_str()?), "validity")
            .map_err(|_| Error::InvalidQuery)?;
        let observed_at = r.get(7)?;
        let summary = r.get_ref(8)?.as_str_or_null()?;
        let history = if failed
            && prior
                .told(id)
                .is_none_or(|e| e.outcome == squeal_engine::outcomes::Outcome::Unknown)
        {
            history(tx, w, id, b)?
        } else {
            vec![]
        };
        let pending = r.get_ref(17)?.as_str_or_null()?.is_some();
        match &mut target {
            Target::Guard(_, checks) => {
                context.fill(tx, r, &stored, failed, None, b)?;
                checks.push(Checked {
                    id,
                    check: stored,
                    seen: Some(seen),
                });
            }
            Target::Full(_, read) => {
                if !read.fresh {
                    read.stored.push(match validity {
                        Validity::Current => None,
                        Validity::Pending => Some(RecordedClass::Pending),
                        Validity::Stale => Some(RecordedClass::Stale),
                        Validity::Unknown => Some(RecordedClass::Unknown),
                    });
                }
                let mut state = State {
                    check: check.unwrap(),
                    seen,
                    validity: if pending { Validity::Pending } else { validity },
                    observed_at,
                    summary: summary.map(Into::into),
                    born: Some(born),
                    history,
                    baseline: None,
                    evidence: Default::default(),
                };
                context.fill(tx, r, &stored, failed, Some(&mut state), b)?;
                read.states.push(state);
            }
        }
    }
    Ok(())
}
