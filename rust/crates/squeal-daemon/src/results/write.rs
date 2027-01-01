mod setup;
use super::*;
use rusqlite::{Error, OptionalExtension, Statement};
use squeal_engine::outcomes::{Kind, transitions};
use squeal_json::JsString;
use squeal_keys::{failure::SourceLocation, volatile::TempRoots};
use std::borrow::Cow;

pub(super) fn text(value: &Option<JsString>) -> Option<Cow<'_, str>> {
    value.as_ref().map(JsString::to_string_lossy)
}
pub(super) fn location(
    loc: Option<&SourceLocation>,
) -> (Option<Cow<'_, str>>, Option<i64>, Option<i64>) {
    (
        loc.map(|l| l.path.to_string_lossy()),
        loc.map(|l| l.line),
        loc.map(|l| l.column),
    )
}
pub(super) fn outcome(o: Outcome) -> &'static str {
    match o {
        Outcome::Pass => "pass",
        Outcome::Fail => "fail",
        Outcome::Skip => "skip",
        Outcome::Unknown => "unknown",
    }
}

// Keep the birth mark on updates. An unknown is observed at completion,
// with the head of that revision (or the previous commit if it has none).
const STATE: &str = "INSERT INTO main.known_states(worktree_id,check_id,outcome,validity,pending_phase,
    observed_at,commit_sha,origin_kind,duration_ms,location_path,location_line,location_column,summary,fingerprint)
    VALUES (?,?,?,?,?,?,?,'own',?,?,?,?,?,?)
    ON CONFLICT(worktree_id,check_id) DO UPDATE SET
    outcome=excluded.outcome,validity=excluded.validity,pending_phase=excluded.pending_phase,
    observed_at=excluded.observed_at,commit_sha=CASE WHEN excluded.outcome='unknown'
    THEN COALESCE(excluded.commit_sha,commit_sha) ELSE excluded.commit_sha END,
    origin_kind='own',origin_worktree=NULL,origin_commit=NULL,duration_ms=excluded.duration_ms,
    location_path=excluded.location_path,location_line=excluded.location_line,
    location_column=excluded.location_column,summary=excluded.summary,fingerprint=excluded.fingerprint";

// rusqlite's optional cache is disabled. Prepare once per tier instead of
// compiling the upsert and its triggers for every test case.
pub(super) struct Writer<'a> {
    evidence: history::Evidence<'a>,
    pub(super) witness: Statement<'a>,
    state: Statement<'a>,
    check: Statement<'a>,
    find: Statement<'a>,
    failure: Statement<'a>,
    result: Statement<'a>,
    stored: Statement<'a>,
    transition: Statement<'a>,
}

impl<'a> Writer<'a> {
    pub fn new(tx: &'a Transaction<'_>) -> Result<Self> {
        Ok(Self {
            evidence: history::Evidence::new(tx)?,
            witness: tx.prepare("INSERT OR REPLACE INTO meta(key,value) VALUES (?,?)")?,
            state: tx.prepare(STATE)?,
            check: tx.prepare(
                "INSERT INTO checks(project,test_path,kind,full_name,templated,first_seen_at)
                 VALUES (?,?,?,?,0,?) ON CONFLICT DO NOTHING",
            )?,
            find: tx.prepare(
                "SELECT id FROM checks WHERE project=? AND test_path=? AND kind=? AND full_name=?",
            )?,
            failure: tx.prepare(
                "INSERT INTO failure_texts(id,summary,errors) VALUES (?,?,?) ON CONFLICT DO NOTHING",
            )?,
            result: tx.prepare(
                "INSERT INTO results (check_id,key,outcome,duration_ms,location_path,
                 location_line,location_column,fingerprint,failure_id,worktree_id,revision,
                 commit_sha,dirty,run_id,recorded_at,last_used_at)
                  VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
            )?,
            stored: tx.prepare(
                "SELECT outcome,fingerprint FROM known_states WHERE worktree_id=? AND check_id=?",
            )?,
            transition: tx.prepare(
                "INSERT INTO transitions(worktree_id,check_id,kind,from_outcome,to_outcome,
                 from_fingerprint,to_fingerprint,revision,at) VALUES (?,?,?,?,?,?,?,?,?)",
            )?,
        })
    }

    pub(super) fn ensure(&mut self, file: &TestFileRef, check: &Check, at: i64) -> Result<i64> {
        let (kind, name) = match check {
            Check::Setup => ("setup", Cow::Borrowed("")),
            Check::File => ("file", Cow::Borrowed("")),
            Check::Test(n) => ("test", n.to_string_lossy()),
        };
        // Nearly every check is known: one look-up, not two (032-1390).
        let check = params![file.project, file.path, kind, name];
        if let Some(id) = self.find.query_row(check, |r| r.get(0)).optional()? {
            return Ok(id);
        }
        self.check
            .insert(params![file.project, file.path, kind, name, at])
    }

    fn result(&mut self, b: &Captured, c: &Change, id: i64, key: &str, s: &State) -> Result<()> {
        let (failure, loc) = if s.outcome == Outcome::Fail {
            let f = c.failures.get(&s.check).ok_or(Error::QueryReturnedNoRows)?;
            let t = &f.text;
            self.failure
                .execute(params![t.id, text(&t.summary), t.errors])?;
            (Some(&t.id), f.location.as_ref())
        } else {
            (None, s.location.as_ref())
        };
        let (path, line, column) = location(loc);
        let p = &b.run;
        self.result.execute(params![
            id,
            key,
            outcome(s.outcome),
            s.duration_ms,
            path,
            line,
            column,
            text(&s.fingerprint),
            failure,
            p.worktree,
            p.revision,
            p.commit,
            p.dirty,
            p.run_id,
            b.at,
            b.at
        ])?;
        Ok(())
    }

    /// The checks that `order` lacks are no longer in this file.
    pub(super) fn retire(
        tx: &Transaction<'_>,
        wt: &str,
        f: &TestFileRef,
        order: &[i64],
    ) -> Result<()> {
        tx.execute(
            "DELETE FROM main.known_states WHERE worktree_id=? AND check_id IN
             (SELECT id FROM checks WHERE project=? AND test_path=? AND kind IN ('test','file'))
             AND check_id NOT IN (SELECT value FROM json_each(?))",
            params![wt, f.project, f.path, to_string(&Value::from(order))],
        )?;
        Ok(())
    }

    /// A step from nothing is of a check that the engine did not know. The
    /// store can still know it: a start leaves out what it cannot prove. The
    /// step is then from what is stored, and the same failure is none (032-962).
    /// A pass without a proof is no fix: it counts as unknown.
    fn stored_step(
        &mut self,
        wt: &str,
        f: &TestFileRef,
        at: i64,
        t: &Transition,
    ) -> Result<Option<Transition>> {
        let state = |outcome, fingerprint| State {
            check: t.check.clone(),
            outcome,
            fingerprint,
            duration_ms: None,
            location: None,
            summary: None,
        };
        let id = self.ensure(f, &t.check, at)?;
        let mut rows = self.stored.query(params![wt, id])?;
        let Some(r) = rows.next()? else {
            return Ok(Some(t.clone()));
        };
        let fingerprint = r.get::<_, Option<String>>(1)?.map(JsString::from);
        let before = match history::outcome(&r.get::<_, String>(0)?)? {
            Outcome::Pass => state(Outcome::Unknown, None),
            other => state(other, fingerprint),
        };
        let next = state(t.to, t.to_fingerprint.clone());
        Ok(transitions(&[before], &[next], &TempRoots::new(&["/tmp"])).pop())
    }

    /// At this revision and time of the worktree that is told.
    pub(super) fn append(
        &mut self,
        (wt, revision, at): (&str, i64, i64),
        file: &TestFileRef,
        id: i64,
        t: &Transition,
    ) -> Result<Notification> {
        let kind = match t.kind {
            Kind::FirstSeenFail => "first-seen-fail",
            Kind::FailChanged => "fail-changed",
            Kind::PassToFail => "pass-to-fail",
            Kind::FailToPass => "fail-to-pass",
            Kind::ToUnknown => "to-unknown",
        };
        let row = self.transition.insert(params![
            wt,
            id,
            kind,
            t.from.map(outcome),
            outcome(t.to),
            text(&t.from_fingerprint),
            text(&t.to_fingerprint),
            revision,
            at
        ])?;
        Ok(Notification {
            id: row,
            worktree: wt.into(),
            revision,
            at,
            file: file.clone(),
            transition: t.clone(),
        })
    }

    pub(super) fn replace(
        &mut self,
        tx: &Transaction<'_>,
        b: &Captured,
        c: &Change,
        notes: &mut Vec<Notification>,
    ) -> Result<()> {
        let p = &b.run;
        let f = &c.file;
        let scope = params![p.worktree, f.project, f.path];
        let (key, pending): (Option<String>, Option<String>) = tx.query_row(
            "SELECT key,pending FROM test_file_keys WHERE worktree_id=? AND project=? AND path=?",
            scope,
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let (observed, commit) = if let Some(k) = &c.key {
            tx.execute(
                "DELETE FROM results WHERE key=? AND check_id IN
                 (SELECT id FROM checks WHERE project=? AND test_path=? AND kind IN ('test','file'))",
                params![k, f.project, f.path],
            )?;
            (p.revision, p.commit.clone())
        } else {
            let head = tx
                .prepare("SELECT head FROM revisions WHERE worktree_id=? AND number=?")?
                .query_row(params![p.worktree, b.revision], |r| {
                    r.get::<_, Option<String>>(0)
                })
                .optional()?
                .flatten();
            (b.revision, head)
        };
        // Historical results for the actual machine do not participate in
        // known-state replacement or transition generation for the selection.
        if let Some((actual, states)) = &c.other {
            tx.execute("DELETE FROM results WHERE key=? AND check_id IN (SELECT id FROM checks WHERE project=? AND test_path=? AND kind IN ('test','file'))",params![actual,f.project,f.path])?;
            for s in states {
                let id = self.ensure(f, &s.check, b.at)?;
                self.result(b, c, id, actual, s)?;
            }
        }
        // Before the states are written.
        let mut steps = vec![];
        for t in &c.transitions {
            steps.extend(match t.from {
                Some(_) => Some(t.clone()),
                None => self.stored_step(&p.worktree, f, b.at, t)?,
            });
        }
        let mut ids = HashMap::new();
        for s in &c.states {
            let id = self.ensure(f, &s.check, b.at)?;
            ids.insert(&s.check, id);
            let (validity, phase) = classify(
                s.outcome,
                c.key.as_deref(),
                key.as_deref(),
                pending.as_deref(),
            );
            let (path, line, column) = location(s.location.as_ref());
            self.state.execute(params![
                p.worktree,
                id,
                outcome(s.outcome),
                validity,
                phase,
                observed,
                commit,
                s.duration_ms,
                path,
                line,
                column,
                text(&s.summary),
                text(&s.fingerprint)
            ])?;
        }
        if let Some(k) = &c.key {
            for s in &c.states {
                self.result(b, c, ids[&s.check], k, s)?;
            }
        }
        // Diff against disk, not only the engine's retired list: after a partial
        // restart the engine may not even know the rows which must be retired.
        let order: Vec<_> = c.states.iter().map(|s| ids[&s.check]).collect();
        Self::retire(tx, &p.worktree, f, &order)?;
        history::save(&mut self.evidence, &mut self.witness, b, c, &order)?;
        for t in &steps {
            let id = *ids.get(&t.check).ok_or(Error::QueryReturnedNoRows)?;
            notes.push(self.append((&p.worktree, b.revision, b.at), f, id, t)?);
        }
        Ok(())
    }
}
