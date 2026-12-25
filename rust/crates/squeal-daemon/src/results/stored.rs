//! An earlier result, from the rows that its run stored at that key: this
//! worktree's own (032-655), or a pass of another one that has moved on since
//! (032-657). Only an accepted run writes them, and it replaces the whole set
//! of the file at the key. So unlike `known_states` they say themselves which
//! key and which run they are of. A set that a later run elsewhere replaced is
//! that run's.
//!
//! They do not say how many they were, and the clean-up of a TypeScript daemon
//! (`prune.ts`) can end inside a set: it takes the least recently used first,
//! and of one time the lowest rowid. A set has one such time. So `Writer`
//! gives the file's row the lowest rowid, and a set that starts with it has
//! lost none. TypeScript and the betas up to 81 have that row last: such a set
//! never counts, also not one that is down to that row. The rows of a CI import
//! have no run at all, and `import:` as their worktree.
use super::*;
use rusqlite::{Error, Row, Statement};
use squeal_engine::outcomes::Known;
use squeal_json::parse;
use squeal_keys::failure::SourceLocation;

pub(super) struct Stored<'a> {
    rows: Statement<'a>,
    run: Statement<'a>,
}

impl<'a> Stored<'a> {
    pub fn new(tx: &'a Transaction<'_>) -> Result<Self> {
        Ok(Self {
            rows: tx.prepare(
                "SELECT c.kind,c.full_name,r.outcome,r.duration_ms,r.location_path,r.location_line,
                r.location_column,f.summary,r.fingerprint,f.errors,
                r.worktree_id,r.run_id,r.revision,r.commit_sha,r.dirty,r.recorded_at
             FROM checks c JOIN results r ON r.check_id=c.id AND r.key=?
             LEFT JOIN failure_texts f ON f.id=r.failure_id
             WHERE c.project=? AND c.test_path=? AND c.kind IN ('test','file')
             ORDER BY r.rowid",
            )?,
            run: tx.prepare(
                "SELECT 1 FROM runs WHERE id=? AND worktree_id=? AND revision=? AND ended_at=?
                 AND end_state='completed' AND EXISTS (SELECT 1 FROM json_each(test_files)
                 WHERE value->>'project'=? AND value->>'path'=?)",
            )?,
        })
    }

    /// None also for a set that is not whole or of one run, or that cannot be
    /// decoded.
    pub fn read(&mut self, wt: &str, f: &TestFileRef, key: &str) -> Result<Option<Known>> {
        match self.set(wt, f, key) {
            Err(
                Error::InvalidQuery
                | Error::FromSqlConversionFailure(..)
                | Error::InvalidColumnType(..)
                | Error::Utf8Error(..),
            ) => Ok(None),
            set => set,
        }
    }

    /// Another worktree's: only a pass (001-170), and only of a run that is on
    /// record as completed with this file.
    pub fn pass(&mut self, wt: &str, f: &TestFileRef, key: &str) -> Result<Option<Known>> {
        let Some(k) = self.read(wt, f, key)? else {
            return Ok(None);
        };
        let p = &k.run;
        let run = params![p.run_id, wt, p.revision, k.recorded_at, f.project, f.path];
        let failed = k.states.iter().any(|s| s.outcome == Outcome::Fail);
        Ok((!failed && self.run.exists(run)?).then_some(k))
    }

    fn set(&mut self, wt: &str, f: &TestFileRef, key: &str) -> Result<Option<Known>> {
        let mut rows = self.rows.query(params![key, f.project, f.path])?;
        let mut known: Option<Known> = None;
        while let Some(r) = rows.next()? {
            let run = Provenance {
                worktree: r.get(10)?,
                run_id: r.get(11)?,
                revision: r.get(12)?,
                commit: r.get(13)?,
                dirty: r.get(14)?,
            };
            let at = r.get(15)?;
            let k = known.get_or_insert_with(|| Known {
                key: Some(key.into()),
                run: run.clone(),
                recorded_at: at,
                remote: None,
                states: vec![],
            });
            if run.worktree != wt || k.run != run || k.recorded_at != at {
                return Ok(None);
            }
            k.states.push(state(r)?);
        }
        Ok(known.filter(|k| k.states[0].check == Check::File && k.states.len() > 1))
    }
}

fn state(r: &Row<'_>) -> Result<State> {
    let check = match r.get_ref(0)?.as_str()? {
        "file" => Check::File,
        _ => Check::Test(r.get::<_, String>(1)?.into()),
    };
    let outcome = match r.get_ref(2)?.as_str()? {
        "pass" => Outcome::Pass,
        "skip" => Outcome::Skip,
        "fail" => Outcome::Fail,
        _ => return Err(Error::InvalidQuery),
    };
    let mut location = match r.get::<_, Option<String>>(4)? {
        Some(path) => Some(SourceLocation {
            path: path.into(),
            line: r.get(5)?,
            column: r.get(6)?,
        }),
        None => None,
    };
    let text = |i| Ok::<_, Error>(r.get::<_, Option<String>>(i)?.map(Into::into));
    if outcome == Outcome::Fail {
        // A state has the place of its first error, if that has one.
        let errors = parse(r.get_ref(9)?.as_str()?).map_err(|_| Error::InvalidQuery)?;
        let first = &errors[0]["location"];
        if let (Some(path), Some(line), Some(column)) = (
            first["path"].as_js_str(),
            first["line"].as_i64(),
            first["column"].as_i64(),
        ) {
            location = Some(SourceLocation {
                path: path.clone(),
                line,
                column,
            });
        }
    }
    Ok(State {
        check,
        outcome,
        duration_ms: r.get(3)?,
        location,
        summary: text(7)?,
        fingerprint: text(8)?,
    })
}
