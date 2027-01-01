//! An earlier result, from the rows that its run stored at that key: this
//! worktree's own (032-655), or a pass of another one that has moved on since
//! (032-657). Only an accepted run writes them, and it replaces the whole set
//! of the file at the key. So unlike `known_states` they say themselves which
//! key and which run they are of. A set that a later run elsewhere replaced is
//! that run's.
//!
//! They do not say how many they were, and a clean-up of a TypeScript daemon
//! (`prune.ts`) can take any of them: it keeps the newest result of the main
//! worktree for each check, not for each set. So the run records a digest of
//! each set beside the file's name in its own row (`recorded`), and a set counts
//! only if it still has that digest at that key. That row stays while a result
//! names the run. TypeScript and older betas read only the name there and
//! record nothing: a set that one of them has written or a copy to another key
//! does not count.
//!
//! An import has no run, so its set has no digest (032-719). It counts by the
//! record of the import. An export leaves out each file with a failure and,
//! where its header says so, each set that is not whole: a row that is gone can
//! hide none. A run at that key replaces the file's own row in
//! any case, and the look-up starts there: what is left of the import beside a
//! failed run is not asked for.
use super::*;
use rusqlite::{Error, OptionalExtension, Row, Statement};
use squeal_engine::outcomes::Known;
use squeal_json::parse;
use squeal_keys::failure::SourceLocation;

/// The file's item in the `test_files` of the run that stores these sets.
pub(super) fn recorded<'a>(
    file: &TestFileRef,
    sets: impl Iterator<Item = (&'a str, &'a [State])>,
    ignored_computed: bool,
) -> Value {
    let sets: Vec<_> = sets.map(|(k, s)| Value::from(digest(k, s))).collect();
    if sets.is_empty() {
        return file.json();
    }
    let mut row = object! { "project" => &file.project, "path" => &file.path, "sets" => sets };
    if ignored_computed && let Value::Object(o) = &mut row {
        o.insert("ignoredComputed", true);
    }
    row
}

fn digest(key: &str, states: &[State]) -> String {
    let rows = states.iter().map(|s| {
        let (kind, name) = match &s.check {
            Check::Setup => unreachable!("setup in file results"),
            Check::File => ("file", None),
            Check::Test(name) => ("test", Some(name.to_string_lossy())),
        };
        (kind, name, write::outcome(s.outcome))
    });
    squeal_store::result_set::digest(key, rows)
}

struct Run {
    worktree: String,
    revision: i64,
    ended_at: Option<i64>,
    completed: bool,
    sets: HashMap<TestFileRef, Vec<String>>,
}

pub(super) struct Stored<'a> {
    rows: Statement<'a>,
    run: Statement<'a>,
    imports: Option<imported::Imports<'a>>,
    /// Decoded once in this transaction, however many of its files are asked for.
    runs: HashMap<String, Option<Run>>,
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
                "SELECT worktree_id,revision,ended_at,end_state,test_files FROM runs WHERE id=?",
            )?,
            imports: imported::Imports::new(tx)?,
            runs: HashMap::new(),
        })
    }

    fn run(&mut self, id: &str) -> Result<Option<&Run>> {
        if !self.runs.contains_key(id) {
            let run = self.run.query_row([id], decode).optional()?;
            self.runs.insert(id.into(), run);
        }
        Ok(self.runs[id].as_ref())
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

    /// Another worktree's: only a pass (001-170), and only of a completed run.
    pub fn pass(&mut self, wt: &str, f: &TestFileRef, key: &str) -> Result<Option<Known>> {
        let Some(k) = self.read(wt, f, key)? else {
            return Ok(None);
        };
        if k.states.iter().any(|s| s.outcome == Outcome::Fail) {
            return Ok(None);
        }
        // `imports` gets its row when the import has ended.
        let completed =
            imported::id(wt).is_some() || self.run(&k.run.run_id)?.is_some_and(|r| r.completed);
        Ok(completed.then_some(k))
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
                seen_at: None,
                remote: None,
                states: vec![],
            });
            if run.worktree != wt || k.run != run || k.recorded_at != at {
                return Ok(None);
            }
            k.states.push(state(r)?);
        }
        drop(rows);
        // A file without a test says too little: it runs.
        let Some(k) = known.filter(|k| k.states.len() > 1) else {
            return Ok(None);
        };
        if let Some(import) = imported::id(wt) {
            let given = match &mut self.imports {
                Some(imports) if k.run.run_id == wt => imports.gave(import, f, key)?,
                _ => false,
            };
            return Ok(given.then_some(k));
        }
        let whole = self.run(&k.run.run_id)?.is_some_and(|r| {
            r.worktree == wt
                && r.revision == k.run.revision
                && r.ended_at == Some(k.recorded_at)
                && (r.sets.get(f)).is_some_and(|sets| sets.contains(&digest(key, &k.states)))
        });
        Ok(whole.then_some(k))
    }
}

fn decode(r: &Row<'_>) -> Result<Run> {
    let files = parse(r.get_ref(4)?.as_str()?).map_err(|_| Error::InvalidQuery)?;
    let item = |v: &Value| {
        let text = |v: &Value| v.as_str().map(str::to_owned);
        let sets = v.get("sets")?.as_array()?.iter().filter_map(text);
        Some((TestFileRef::from_json(v)?, sets.collect()))
    };
    Ok(Run {
        worktree: r.get(0)?,
        revision: r.get(1)?,
        ended_at: r.get(2)?,
        completed: r.get_ref(3)?.as_str_or_null()? == Some("completed"),
        sets: files
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(item)
            .collect(),
    })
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
