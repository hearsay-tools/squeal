//! Crossings and per-consumer views.
use super::{
    CodeCheck, CodeState, Measure, Outcome, Store, Told, ViewEntry,
    states::{check, measure, outcome},
};
use rusqlite::{Error, Result, params};
use squeal_store::repos::Consumer;

#[derive(Clone, Debug, PartialEq)]
pub struct Transition {
    pub check: CodeCheck,
    pub measure: Measure,
    pub kind: String,
    pub from: Option<Outcome>,
    pub to: Option<Outcome>,
    pub from_value: Option<f64>,
    pub to_value: Option<f64>,
    pub threshold: Option<f64>,
    pub revision: i64,
    pub at: i64,
}
impl Transition {
    /// A crossing of a judged result, not a threshold-only change or a gap in knowledge.
    pub fn crossing(old: Option<&CodeState>, new: &CodeState, at: i64) -> Option<Self> {
        let from = old.map(|o| o.outcome);
        let kind = match (from, new.outcome) {
            (None, Outcome::Fail) => "first-seen-fail",
            (Some(Outcome::Pass), Outcome::Fail) => "pass-to-fail",
            (Some(Outcome::Fail), Outcome::Pass) => "fail-to-pass",
            _ => return None,
        };
        if let (Some(t), Some(v)) = (old.and_then(|s| s.threshold), new.value)
            && (v > t) != (new.outcome == Outcome::Fail)
        {
            return None;
        }
        Some(Self {
            check: new.check.clone(),
            measure: new.measure,
            kind: kind.into(),
            from,
            to: Some(new.outcome),
            from_value: old.and_then(|o| o.value),
            to_value: new.value,
            threshold: new.threshold,
            revision: new.counted_at,
            at,
        })
    }
    pub fn removed(old: &CodeState, revision: i64, at: i64) -> Self {
        Self {
            check: old.check.clone(),
            measure: old.measure,
            kind: "removed".into(),
            from: Some(old.outcome),
            to: None,
            from_value: old.value,
            to_value: None,
            threshold: old.threshold,
            revision,
            at,
        }
    }
}
const COLUMNS: &str = "worktree_id,check_id,measure,kind,from_outcome,to_outcome,from_value,to_value,threshold,revision,at";
impl<C: super::Database> Store<C> {
    pub fn append(&self, w: &str, t: &Transition) -> Result<()> {
        let sql = "INSERT INTO transitions (worktree_id, check_id, measure, kind, from_outcome,
            to_outcome, from_value, to_value, threshold, revision, at) VALUES (?,?,?,?,?,?,?,?,?,?,?)";
        self.db.execute_cached(
            sql,
            params![
                w,
                self.ensure(&t.check)?,
                t.measure.as_str(),
                t.kind,
                t.from.map(Outcome::as_str),
                t.to.map(Outcome::as_str),
                t.from_value,
                t.to_value,
                t.threshold,
                t.revision,
                t.at
            ],
        )?;
        Ok(())
    }
    pub fn history(&self, w: &str, c: &CodeCheck) -> Result<Vec<Transition>> {
        self.db
            .prepare("SELECT * FROM transitions WHERE worktree_id=? AND check_id=? ORDER BY id")?
            .query_map(params![w, self.check_id(c)?], |r| {
                Ok(Transition {
                    check: c.clone(),
                    measure: measure(r.get("measure")?)?,
                    kind: r.get("kind")?,
                    from: r
                        .get::<_, Option<String>>("from_outcome")?
                        .map(outcome)
                        .transpose()?,
                    to: r
                        .get::<_, Option<String>>("to_outcome")?
                        .map(outcome)
                        .transpose()?,
                    from_value: r.get("from_value")?,
                    to_value: r.get("to_value")?,
                    threshold: r.get("threshold")?,
                    revision: r.get("revision")?,
                    at: r.get("at")?,
                })
            })?
            .collect()
    }
    pub(crate) fn adopt_transitions(
        &self,
        w: &str,
        staged: &str,
        expected: usize,
    ) -> Result<usize> {
        let n: i64 = self.db.query_row(
            "SELECT count(*) FROM transitions WHERE worktree_id=?",
            [staged],
            |r| r.get(0),
        )?;
        if n != expected as i64 {
            return Ok(0);
        }
        self.db.execute(
            &format!(
                "INSERT INTO transitions ({COLUMNS})
            SELECT ?,check_id,measure,kind,from_outcome,to_outcome,from_value,to_value,
                threshold,revision,at FROM transitions WHERE worktree_id=? ORDER BY id"
            ),
            [w, staged],
        )
    }
    pub(crate) fn clear_stage(&self, staged: &str) -> Result<()> {
        if !staged.ends_with(" recount") {
            return Err(Error::InvalidParameterName(staged.into()));
        }
        self.remove_measure(staged, Measure::Complexity, None)?;
        self.db
            .execute("DELETE FROM transitions WHERE worktree_id=?", [staged])?;
        Ok(())
    }
    pub fn put_view(
        &self,
        user: &Consumer,
        v: &ViewEntry,
        threshold: Option<f64>,
        at: i64,
    ) -> Result<()> {
        let sql = "INSERT INTO views(worktree_id, session_id, agent_id, check_id, measure, outcome,
            threshold, told, told_at) VALUES (?,?,?,?,?,?,?,?,?) ON CONFLICT DO UPDATE SET
            outcome=excluded.outcome, threshold=excluded.threshold, told=excluded.told,
            told_at=excluded.told_at";
        self.db.execute_cached(
            sql,
            params![
                user.worktree_id,
                user.session_id,
                user.agent_id,
                self.ensure(&v.check)?,
                v.measure.as_str(),
                v.outcome.as_str(),
                threshold,
                v.told.as_str(),
                at
            ],
        )?;
        Ok(())
    }
    pub fn views(&self, user: &Consumer) -> Result<Vec<(ViewEntry, Option<f64>, i64)>> {
        let sql = "SELECT v.*, c.path, c.qualified_name, c.occurrence FROM views v JOIN checks c ON
            v.check_id=c.id WHERE worktree_id=? AND session_id=? AND agent_id=? AND
            outcome!='pass' ORDER BY c.path, c.qualified_name, c.occurrence, v.measure";
        self.db
            .prepare(sql)?
            .query_map(
                params![user.worktree_id, user.session_id, user.agent_id],
                |r| {
                    let name: String = r.get("told")?;
                    let told = [Told::Full, Told::Still, Told::Count]
                        .into_iter()
                        .find(|t| t.as_str() == name)
                        .ok_or(Error::InvalidParameterName(name))?;
                    Ok((
                        ViewEntry {
                            check: check(r)?,
                            measure: measure(r.get("measure")?)?,
                            outcome: outcome(r.get("outcome")?)?,
                            told,
                        },
                        r.get("threshold")?,
                        r.get("told_at")?,
                    ))
                },
            )?
            .collect()
    }
    pub fn remove_view(&self, user: &Consumer, c: &CodeCheck, m: Measure) -> Result<()> {
        let sql =
            "DELETE FROM views WHERE worktree_id=? AND session_id=? AND agent_id=? AND check_id=?
            AND measure=?";
        self.db.execute_cached(
            sql,
            params![
                user.worktree_id,
                user.session_id,
                user.agent_id,
                self.check_id(c)?,
                m.as_str()
            ],
        )?;
        Ok(())
    }
    pub fn clear_views(&self, user: &Consumer) -> Result<()> {
        self.db.execute_cached(
            "DELETE FROM views WHERE worktree_id=? AND session_id=? AND agent_id=?",
            params![user.worktree_id, user.session_id, user.agent_id],
        )?;
        Ok(())
    }
}
