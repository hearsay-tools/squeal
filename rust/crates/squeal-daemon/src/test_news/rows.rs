use super::records::{self, Record};
use super::{Budget, Collected, RecordedClass, asks::Asks, budget::CHECKS, evidence, identity};
use crate::consumers::{Pin, View};
use rusqlite::{Error, Result, Row, Transaction, params};
use squeal_hooks::news::{
    self, CheckId, History, Kind, Mark, Observation, Outcome, State, Validity,
};
use squeal_json::JsString;
use squeal_states::model;
use std::borrow::Cow;

/// `of`: the checks of a read of some files. The view then answers for those.
pub(super) fn prior(
    tx: &Transaction<'_>,
    pin: &Pin,
    of: Option<&records::Records>,
    b: &mut Budget,
) -> Result<(View, Option<Mark>, i64)> {
    let c = pin.key().identity();
    let w = &c.worktree_id;
    // A whole view also reads implied membership. Refuse oversize inputs before
    // that full read, including the shared slot objects it has to decode.
    let mut q = tx.prepare(
        "SELECT key,value FROM meta WHERE key IN
        ('dev.inventory.growth','dev.consumer-generation:'||?1,'view-mark:'||?1,'registered-keys:'||?1,
         'revision-registered:'||?1,'states-marker.'||?1,'dev.ledger.'||?1||'.stamp') ORDER BY key",
    )?;
    let mut rows = q.query([w])?;
    while let Some(row) = rows.next()? {
        b.shared(row, |name, text| pin.own_part(name, text))?;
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
    if of.is_none() {
        let born: i64 = tx.query_row(
            "SELECT count(*) FROM (SELECT 1 FROM state_born WHERE worktree_id=? LIMIT ?)",
            params![w, CHECKS as i64 + 1],
            |r| r.get(0),
        )?;
        if born > CHECKS as i64 {
            return Err(Error::InvalidQuery);
        }
    }
    let revision = tx.query_row(
        "SELECT coalesce(max(number),0) FROM revisions WHERE worktree_id=?",
        [w],
        |r| {
            b.row(r)?;
            r.get(0)
        },
    )?;
    let of = of.map(|records| records.iter().map(|saved| saved.1.id).collect());
    let prior = pin.view_of(tx, of)?;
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

pub(super) fn outcome(s: &str) -> Result<Outcome> {
    match s {
        "pass" => Ok(Outcome::Pass),
        "fail" => Ok(Outcome::Fail),
        "skip" => Ok(Outcome::Skip),
        "unknown" => Ok(Outcome::Unknown),
        _ => Err(Error::InvalidQuery),
    }
}

/// Oldest first. Only what is newer than `told`, the time this consumer was
/// told of the check. Read from the newest: a check can have 1,000 old steps.
fn history(
    asks: &mut Asks<'_>,
    wt: &str,
    id: i64,
    told: Option<i64>,
    b: &mut Budget,
) -> Result<Vec<History>> {
    let q = asks.ask(
        "SELECT kind,from_outcome,to_outcome,to_fingerprint,at FROM transitions
        WHERE worktree_id=? AND check_id=? ORDER BY id DESC",
    )?;
    let mut rows = q.query(params![wt, id])?;
    let mut out = vec![];
    while let Some(r) = rows.next()? {
        let at = r.get(4)?;
        if told.is_some_and(|told| at <= told) {
            break;
        }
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
            at,
        });
    }
    out.reverse();
    Ok(out)
}

pub(super) fn js(r: &Row<'_>, i: usize) -> Result<Option<JsString>> {
    Ok(r.get::<_, Option<String>>(i)?.map(Into::into))
}

pub(super) fn check(r: &Row<'_>) -> Result<model::CheckId> {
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
";

pub(super) enum Target<'a, 'r> {
    Full(&'a View, &'a mut Collected),
    Guard(&'a View, &'a mut Vec<Checked<'r>>),
}

/// Borrowed from an image, else owned: SQLite lends a row until the next one.
pub(super) struct Checked<'r> {
    pub id: i64,
    pub check: Cow<'r, model::CheckId>,
    pub seen: Option<Cow<'r, Observation>>,
}

pub(super) fn collect<'r>(
    tx: &Transaction<'_>,
    pin: &Pin,
    mut target: Target<'_, 'r>,
    records: Option<&'r records::Records>,
    b: &mut Budget,
) -> Result<()> {
    let c = pin.key().identity();
    let w = &c.worktree_id;
    let output = match &mut target {
        Target::Full(_, read) => Some(&mut **read),
        Target::Guard(..) => None,
    };
    let context = evidence::Context::load(tx, pin, output, b, records.is_some())?;
    let mut asks = Asks::new(tx);
    let mut count = 0;
    let mut visit = |record: &Record, kept: Option<&'r Record>, b: &mut Budget| -> Result<()> {
        let id = record.id;
        let stored = &record.check;
        let seen = record.state.as_ref();
        let (prior, check) = match &mut target {
            Target::Full(prior, read) => {
                let check = display(stored);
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
                if checks.last().is_some_and(|last| &*last.check == stored) {
                    return Err(Error::InvalidQuery);
                }
                (*prior, None)
            }
        };
        let checked = |seen| Checked {
            id,
            check: kept.map_or_else(|| Cow::Owned(stored.clone()), |r| Cow::Borrowed(&r.check)),
            seen,
        };
        let Some(fact) = seen else {
            if let Target::Guard(_, checks) = &mut target {
                checks.push(checked(None));
            }
            return Ok(());
        };
        count += 1;
        let born = fact.born;
        if count > CHECKS || born <= 0 || Some(born) > prior.high() {
            return Err(Error::InvalidQuery);
        }
        let failed = fact.seen.outcome == Outcome::Fail;
        let validity = fact.validity;
        let history = if failed {
            let told =
                (prior.told(id)).filter(|e| e.outcome != squeal_engine::outcomes::Outcome::Unknown);
            history(&mut asks, w, id, told.map(|e| e.told_at), b)?
        } else {
            vec![]
        };
        let pending = fact.pending;
        match &mut target {
            Target::Guard(_, checks) => {
                context.fill(&mut asks, record, fact, failed, None, b)?;
                let seen = kept.and_then(|r| r.state.as_ref()).map_or_else(
                    || Cow::Owned(fact.seen.clone()),
                    |fact| Cow::Borrowed(&fact.seen),
                );
                checks.push(checked(Some(seen)));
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
                    seen: fact.seen.clone(),
                    validity: if pending { Validity::Pending } else { validity },
                    observed_at: fact.observed_at,
                    summary: fact.summary.clone(),
                    born: Some(born),
                    history,
                    baseline: None,
                    evidence: Default::default(),
                };
                context.fill(&mut asks, record, fact, failed, Some(&mut state), b)?;
                read.states.push(state);
            }
        }
        Ok(())
    };
    if let Some(records) = records {
        for saved in records {
            saved.0.replay(b, None)?;
            visit(&saved.1, Some(&saved.1), b)?;
        }
    } else {
        let mut q = tx.prepare(&format!("{CHECKS_SQL} {}", records::SELECT))?;
        let mut rows = q.query(params![w, c.session_id, c.agent_id])?;
        while let Some(r) = rows.next()? {
            b.row(r)?;
            visit(&Record::decode(r)?, None, b)?;
        }
    }
    Ok(())
}
