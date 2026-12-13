//! One compact witness per file. Neither shared results nor the inventory
//! identifies the run which produced this worktree's known_states.
use super::*;
use rusqlite::{Error, OptionalExtension, Row, Statement, types::ValueRef};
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

fn hash_row(hash: &mut Sha256, row: &Row<'_>) -> Result<()> {
    for i in 0..row.as_ref().column_count() {
        match row.get_ref(i)? {
            ValueRef::Null => hash.update(b"N"),
            ValueRef::Integer(n) => {
                hash.update(b"I");
                hash.update(n.to_le_bytes());
            }
            ValueRef::Real(n) => {
                hash.update(b"R");
                hash.update(n.to_le_bytes());
            }
            ValueRef::Text(s) => {
                hash.update(b"T");
                hash.update((s.len() as u64).to_le_bytes());
                hash.update(s);
            }
            ValueRef::Blob(_) => return Err(Error::InvalidQuery),
        }
    }
    Ok(())
}

/// One transaction only. Digest each run's ordered selection once, not
/// once for every selected file, even when recovering a large tier.
pub(super) struct Evidence<'a> {
    meta: Statement<'a>,
    states: Statement<'a>,
    run: Statement<'a>,
    runs: HashMap<String, [u8; 32]>,
    budget: Option<usize>,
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
            budget: None,
        })
    }

    fn digest(
        &mut self,
        wt: &str,
        f: &TestFileRef,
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
            charge(&mut self.budget, row)?;
            hash_row(&mut hash, row)?;
            self.runs.insert(id.into(), hash.finalize().into());
        }
        let mut hash = Sha256::new();
        hash.update(self.runs[id]);
        hash.update(name(wt, f));
        hash.update(body);
        let mut rows = self.states.query(params![wt, f.project, f.path])?;
        while let Some(row) = rows.next()? {
            charge(&mut self.budget, row)?;
            hash_row(&mut hash, row)?;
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
        let value: Option<String> = self
            .meta
            .query_row([name(wt, f)], |r| {
                charge(&mut self.budget, r)?;
                r.get(0)
            })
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
        Ok((self.digest(wt, f, id, body, visit)?.as_deref() == Some(sum)).then_some(record))
    }
}

// Preserve JS code units the frozen UTF-8 TEXT projection cannot represent.
// Normally each entry is just a check id, in report (not SQL) order.
fn entry(id: i64, s: &State) -> Value {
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
    tx: &Transaction<'_>,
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
    let mut count = 0;
    let sum = evidence
        .digest(&p.worktree, &c.file, &p.run_id, &body, |_| {
            count += 1;
            Ok(())
        })?
        .ok_or(Error::QueryReturnedNoRows)?;
    if count != ids.len() {
        return Err(Error::InvalidQuery);
    }
    tx.prepare("INSERT OR REPLACE INTO meta(key,value) VALUES (?,?)")?
        .execute(params![name(&p.worktree, &c.file), format!("{sum}:{body}")])?;
    Ok(())
}

fn decode(r: &Row<'_>) -> Result<State> {
    let check = match r.get::<_, String>(1)?.as_str() {
        "test" => Check::Test(r.get::<_, String>(2)?.into()),
        "file" => Check::File,
        _ => return Err(Error::InvalidQuery),
    };
    let outcome = match r.get::<_, String>(3)?.as_str() {
        "pass" => Outcome::Pass,
        "fail" => Outcome::Fail,
        "skip" => Outcome::Skip,
        "unknown" => Outcome::Unknown,
        _ => return Err(Error::InvalidQuery),
    };
    let location = match r.get::<_, Option<String>>(5)? {
        Some(path) => Some(SourceLocation {
            path: path.into(),
            line: r.get(6)?,
            column: r.get(7)?,
        }),
        None => None,
    };
    let js = |i| r.get::<_, Option<String>>(i).map(|v| v.map(JsString::from));
    Ok(State {
        check,
        outcome,
        duration_ms: r.get(4)?,
        location,
        summary: js(8)?,
        fingerprint: js(9)?,
    })
}

fn ordered(record: &Value, mut rows: HashMap<i64, State>) -> Option<Vec<State>> {
    let order = record["order"].as_array()?;
    if order.is_empty() || order.len() != rows.len() {
        return None;
    }
    order
        .iter()
        .map(|item| {
            let mut s = rows.remove(&item.as_i64().or_else(|| item[0].as_i64())?)?;
            if let Some(n) = item[1].as_js_str() {
                s.check = Check::Test(n.clone());
            }
            if let Some(path) = item[2].as_js_str() {
                s.location.as_mut()?.path = path.clone();
            }
            if let Some(summary) = item[3].as_js_str() {
                s.summary = Some(summary.clone());
            }
            if let Some(fp) = item[4].as_js_str() {
                s.fingerprint = Some(fp.clone());
            }
            Some(s)
        })
        .collect()
}

fn read(evidence: &mut Evidence<'_>, wt: &str, f: &TestFileRef) -> Result<Option<Known>> {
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
        worktree: wt.into(),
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

// Charge borrowed cells before copying, hashing or decoding. The fixed cost bounds row counts.
fn charge(budget: &mut Option<usize>, row: &Row<'_>) -> Result<()> {
    if let Some(left) = budget {
        let mut bytes = 64;
        for i in 0..row.as_ref().column_count() {
            if let ValueRef::Text(s) | ValueRef::Blob(s) = row.get_ref(i)? {
                bytes += s.len();
            }
        }
        *left = left.checked_sub(bytes).ok_or(Error::InvalidQuery)?;
    }
    Ok(())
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
    evidence.budget = Some(1024 * 1024);
    let mut known = Vec::new();
    for file in files {
        let Some(k) = read(&mut evidence, wt, file)? else {
            return Ok(None);
        };
        known.push(k);
    }
    Ok(Some(known))
}
