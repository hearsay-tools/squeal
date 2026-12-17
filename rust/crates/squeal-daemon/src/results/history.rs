//! One compact witness per file. Neither shared results nor the inventory
//! identifies the run which produced this worktree's known_states.
use super::*;
use crate::sql_budget::SqlBudget;
use rusqlite::{Error, OptionalExtension, Row, Statement};
use sha2::{Digest, Sha256};
use squeal_engine::outcomes::Known;
use squeal_json::{JsString, array, object, parse};
use squeal_keys::failure::SourceLocation;

pub(super) fn name(wt: &str, file: &TestFileRef) -> String {
    format!(
        "dev.results.{}",
        to_string(&array![wt, &file.project, &file.path])
    )
}

// Include every observed column, not validity or pending_phase: only those
// two are derived again at each new inventory. Use the same projection at
// commit and recovery, including SQLite's actual REAL and TEXT encodings.
const ROWS: &str = "SELECT s.check_id,c.kind,c.full_name,s.outcome,s.duration_ms,s.location_path,
    s.location_line,s.location_column,s.summary,s.fingerprint,s.observed_at,s.commit_sha,
    s.origin_kind,s.origin_worktree,s.origin_commit
    FROM checks c CROSS JOIN known_states s ON s.worktree_id=? AND s.check_id=c.id
    WHERE c.project=? AND c.test_path=? AND c.kind IN ('test','file') ORDER BY c.kind,c.full_name";

/// One transaction only. Digest each run's ordered selection once, not
/// once for every selected file, even when recovering a large tier.
pub(super) struct Evidence<'a> {
    meta: Statement<'a>,
    states: Statement<'a>,
    run: Statement<'a>,
    runs: HashMap<String, [u8; 32]>,
    budget: SqlBudget,
}

impl<'a> Evidence<'a> {
    pub fn new(tx: &'a Transaction<'_>) -> Result<Self> {
        Ok(Self {
            meta: tx.prepare("SELECT value FROM meta WHERE key=?")?,
            states: tx.prepare(ROWS)?,
            run: tx.prepare(
                "SELECT id,worktree_id,revision,test_files,checkpoint_id,log_dir,started_at,
                    ended_at,end_state FROM runs WHERE id=?",
            )?,
            runs: HashMap::new(),
            budget: SqlBudget::history(usize::MAX),
        })
    }

    fn digest(
        &mut self,
        wt: &str,
        f: &TestFileRef,
        key: &str,
        id: &str,
        body: &str,
        mut visit: impl FnMut(&Row<'_>) -> Result<()>,
    ) -> Result<Option<String>> {
        if !self.runs.contains_key(id) {
            let mut rows = self.run.query([id])?;
            let Some(row) = rows.next()? else {
                return Ok(None);
            };
            let mut hash = Sha256::new();
            self.budget.row(&mut hash, row)?;
            self.runs.insert(id.into(), hash.finalize().into());
        }
        let mut hash = Sha256::new();
        hash.update(self.runs[id]);
        hash.update(key);
        hash.update(body);
        let mut rows = self.states.query(params![wt, f.project, f.path])?;
        while let Some(row) = rows.next()? {
            self.budget.row(&mut hash, row)?;
            visit(row)?;
        }
        Ok(Some(squeal_keys::digest::hex(&hash.finalize())))
    }

    pub fn verified(
        &mut self,
        wt: &str,
        f: &TestFileRef,
        visit: impl FnMut(&Row<'_>) -> Result<()>,
    ) -> Result<Option<Value>> {
        let key = name(wt, f);
        let value: Option<String> = self
            .meta
            .query_row([&key], |r| self.budget.history_meta(r))
            .optional()?;
        let Some((sum, body)) = value.as_deref().and_then(|v| v.split_once(':')) else {
            return Ok(None);
        };
        let Ok(record) = parse(body) else {
            return Ok(None);
        };
        let Some(id) = record["run"].as_str() else {
            return Ok(None);
        };
        Ok((self.digest(wt, f, &key, id, body, visit)?.as_deref() == Some(sum)).then_some(record))
    }
}

// Preserve JS code units the frozen UTF-8 TEXT projection cannot represent.
// Normally each entry is just a check id, in report (not SQL) order.
pub(super) fn entry(id: i64, s: &State) -> Value {
    let fields = [
        match &s.check {
            Check::Test(n) => Some(n),
            Check::File => None,
        },
        s.location.as_ref().map(|l| &l.path),
        s.summary.as_ref(),
        s.fingerprint.as_ref(),
    ];
    if fields.iter().flatten().all(|v| v.is_well_formed()) {
        return id.into();
    }
    let mut values = vec![id.into()];
    values.extend(fields.map(|v| Value::from(v.filter(|s| !s.is_well_formed()))));
    Value::Array(values)
}

pub(super) fn save(
    evidence: &mut Evidence<'_>,
    put: &mut Statement<'_>,
    b: &Captured,
    c: &Change,
    ids: &[i64],
) -> Result<()> {
    let p = &b.run;
    let order: Vec<_> = ids
        .iter()
        .zip(&c.states)
        .map(|(&id, s)| entry(id, s))
        .collect();
    let body = to_string(&object! {
        "run" => &p.run_id, "revision" => p.revision, "commit" => p.commit.as_ref(),
        "dirty" => p.dirty, "at" => b.at, "key" => c.key.as_ref(),
        "remote" => c.remote.as_ref(), "order" => order,
    });
    witness(
        evidence,
        put,
        &p.worktree,
        &c.file,
        &p.run_id,
        &body,
        ids.len(),
    )
}

pub(super) fn witness(
    evidence: &mut Evidence<'_>,
    put: &mut Statement<'_>,
    wt: &str,
    file: &TestFileRef,
    run: &str,
    body: &str,
    len: usize,
) -> Result<()> {
    let key = name(wt, file);
    let mut count = 0;
    let sum = evidence
        .digest(wt, file, &key, run, body, |_| {
            count += 1;
            Ok(())
        })?
        .ok_or(Error::QueryReturnedNoRows)?;
    if count != len {
        return Err(Error::InvalidQuery);
    }
    put.execute(params![key, format!("{sum}:{body}")])?;
    Ok(())
}

mod decode;
use decode::{decode, ordered};

pub(super) fn read(
    evidence: &mut Evidence<'_>,
    wt: &str,
    f: &TestFileRef,
) -> Result<Option<Known>> {
    let mut rows = HashMap::new();
    let Some(record) = evidence.verified(wt, f, |r| {
        rows.insert(r.get(0)?, decode(r)?);
        Ok(())
    })?
    else {
        return Ok(None);
    };
    let run_id = record["run"].as_str().ok_or(Error::InvalidQuery)?;
    let revision = record["revision"].as_i64().ok_or(Error::InvalidQuery)?;
    let at = record["at"].as_i64().ok_or(Error::InvalidQuery)?;
    let string = |key: &str| record[key].as_str().map(str::to_owned);
    let run = Provenance {
        worktree: string("producer").unwrap_or_else(|| wt.into()),
        run_id: run_id.into(),
        revision,
        commit: string("commit"),
        dirty: record["dirty"].as_bool().ok_or(Error::InvalidQuery)?,
    };
    Ok(ordered(&record, rows).map(|states| Known {
        run,
        recorded_at: at,
        key: string("key"),
        remote: string("remote"),
        states,
    }))
}

pub(super) const FILES: &str =
    "SELECT project,path,key,pending FROM test_file_keys WHERE worktree_id=? ORDER BY project,path";

/// The saved key is historical. Only the engine's independently validated
/// complete key can promote it to a hit. Unproved sets are not seeded.
pub fn load(tx: &Transaction<'_>, worktree: &str) -> Result<Vec<(TestFileRef, Known)>> {
    let mut stmt = tx.prepare(FILES)?;
    let mut files = stmt.query([worktree])?;
    let mut known = vec![];
    let mut evidence = Evidence::new(tx)?;
    while let Some(row) = files.next()? {
        let file = TestFileRef {
            project: row.get(0)?,
            path: row.get(1)?,
        };
        if let Some(k) = read(&mut evidence, worktree, &file)? {
            known.push((file, k));
        }
    }
    Ok(known)
}

/// One witness per requested file in request order. No partial answer or full history scan.
pub(crate) fn load_selected(
    tx: &Transaction<'_>,
    wt: &str,
    files: &[TestFileRef],
) -> Result<Option<Vec<Known>>> {
    if files.len() > 2048 {
        return Err(Error::InvalidQuery);
    }
    let mut evidence = Evidence::new(tx)?;
    evidence.budget = SqlBudget::history(1 << 20);
    let mut known = Vec::new();
    for file in files {
        let Some(k) = read(&mut evidence, wt, file)? else {
            return Ok(None);
        };
        known.push(k);
    }
    Ok(Some(known))
}
