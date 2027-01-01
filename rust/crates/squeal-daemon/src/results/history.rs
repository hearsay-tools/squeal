//! One compact witness per file. Neither shared results nor the inventory
//! identifies the run which produced this worktree's known_states.
use super::*;
use crate::inventory::witness::{Batch, Image};
use crate::sql_budget::SqlBudget;
use rusqlite::{Error, OptionalExtension, Row, Statement};
use sha2::{Digest, Sha256};
use squeal_engine::outcomes::Known;
use squeal_json::{JsString, object, parse};
use squeal_keys::failure::SourceLocation;
use squeal_states::{LAST_RUN_ROWS, last_run_sum};
use squeal_store::repos::KEY_REVISION;

pub(super) fn name(wt: &str, file: &TestFileRef) -> String {
    squeal_states::last_run_key(wt, file)
}

/// One transaction only. Digest each run's ordered selection once, not
/// once for every selected file, even when recovering a large tier.
pub(super) struct Evidence<'a> {
    meta: Statement<'a>,
    states: Statement<'a>,
    run: Statement<'a>,
    import: Option<Statement<'a>>,
    runs: HashMap<String, [u8; 32]>,
    budget: SqlBudget,
}

impl<'a> Evidence<'a> {
    pub fn new(tx: &'a Transaction<'_>) -> Result<Self> {
        Ok(Self {
            meta: tx.prepare("SELECT value FROM meta WHERE key=?")?,
            states: tx.prepare(LAST_RUN_ROWS)?,
            run: tx.prepare(
                "SELECT id,worktree_id,revision,test_files,checkpoint_id,log_dir,started_at,
                    ended_at,end_state FROM runs WHERE id=?",
            )?,
            import: imported::record(tx)?,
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
        let Some(sum) = self.run_sum(id)? else {
            return Ok(None);
        };
        let mut hash = Sha256::new();
        #[cfg(test)]
        crate::inventory::witness::REHASHES.set(crate::inventory::witness::REHASHES.get() + 1);
        hash.update(sum);
        hash.update(key);
        hash.update(body);
        let mut rows = self.states.query(params![wt, f.project, f.path])?;
        while let Some(row) = rows.next()? {
            self.budget.row(&mut hash, row)?;
            visit(row)?;
        }
        Ok(Some(squeal_keys::digest::hex(&hash.finalize())))
    }

    /// None if the run, or the import that stands for one, is not on record.
    pub fn run_sum(&mut self, id: &str) -> Result<Option<[u8; 32]>> {
        if !self.runs.contains_key(id) {
            let mut rows = match (imported::id(id), &mut self.import) {
                (Some(id), Some(import)) => import.query([id])?,
                _ => self.run.query([id])?,
            };
            let Some(row) = rows.next()? else {
                return Ok(None);
            };
            let mut hash = Sha256::new();
            self.budget.row(&mut hash, row)?;
            self.runs.insert(id.into(), hash.finalize().into());
        }
        Ok(Some(self.runs[id]))
    }

    pub fn verified(
        &mut self,
        wt: &str,
        f: &TestFileRef,
        cache: &mut Batch,
        mut visit: impl FnMut(i64),
    ) -> Result<Option<String>> {
        let key = name(wt, f);
        let Some(value) = self.lookup(&key)? else {
            return Ok(None);
        };
        if let Some(image) = cache.take(&key, &value)
            && self.run_sum(&image.run)? == Some(image.sum)
            && image.matches(self.states.query(params![wt, f.project, f.path])?)?
        {
            image.ids.iter().copied().for_each(visit);
            let result = image.key.clone();
            cache.save(key, image);
            return Ok(result);
        }
        let mut image = Image::default();
        let mut keep = true;
        let record = self.verify_value(wt, f, &key, Some(&value), |row| {
            visit(row.get(0)?);
            keep = keep && image.capture(row)?;
            Ok(())
        })?;
        let Some(record) = record else {
            return Ok(None);
        };
        let result = record["key"].as_str().map(str::to_owned);
        if keep {
            image.run = record["run"].as_str().ok_or(Error::InvalidQuery)?.into();
            image.sum = self.runs[&image.run];
            image.witness = value;
            image.key = result.clone();
            cache.save(key, image);
        }
        Ok(result)
    }

    fn lookup(&mut self, key: &str) -> Result<Option<String>> {
        self.meta
            .query_row([key], |r| self.budget.history_meta(r))
            .optional()
    }

    pub(super) fn verify_value(
        &mut self,
        wt: &str,
        f: &TestFileRef,
        key: &str,
        value: Option<&str>,
        visit: impl FnMut(&Row<'_>) -> Result<()>,
    ) -> Result<Option<Value>> {
        let Some((sum, body)) = value.and_then(|v| v.split_once(':')) else {
            return Ok(None);
        };
        let Ok(record) = parse(body) else {
            return Ok(None);
        };
        let Some(id) = record["run"].as_str() else {
            return Ok(None);
        };
        Ok((self.digest(wt, f, key, id, body, visit)?.as_deref() == Some(sum)).then_some(record))
    }
}

// Preserve JS code units the frozen UTF-8 TEXT projection cannot represent.
// Normally each entry is just a check id, in report (not SQL) order.
pub(super) fn entry(id: i64, s: &State) -> Value {
    let fields = [
        match &s.check {
            Check::Test(n) => Some(n),
            Check::File | Check::Setup => None,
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
    let mut body = object! {
        "run" => &p.run_id, "revision" => p.revision, "commit" => p.commit.as_ref(),
        "dirty" => p.dirty, "at" => b.at, "key" => c.key.as_ref(),
        "remote" => c.remote.as_ref(), "order" => order,
    };
    if let (Value::Object(body), Some(key)) = (&mut body, &c.seen_at) {
        body.insert("seenAt", key);
        // For a reader that knows nothing of the witness.
        let rows = (evidence.states).query(params![p.worktree, c.file.project, c.file.path])?;
        body.insert("rows", last_run_sum(rows)?);
    }
    let body = to_string(&body);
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
    witness_of(evidence, put, (wt, file), run, body, len, |_| Ok(())).map(|_| ())
}

/// Its name and value. `visit` sees each row that it is the proof of.
pub(super) fn witness_of(
    evidence: &mut Evidence<'_>,
    put: &mut Statement<'_>,
    (wt, file): (&str, &TestFileRef),
    run: &str,
    body: &str,
    len: usize,
    mut visit: impl FnMut(&Row<'_>) -> Result<()>,
) -> Result<(String, String)> {
    let key = name(wt, file);
    let mut count = 0;
    let sum = evidence
        .digest(wt, file, &key, run, body, |row| {
            count += 1;
            visit(row)
        })?
        .ok_or(Error::QueryReturnedNoRows)?;
    if count != len {
        return Err(Error::InvalidQuery);
    }
    let value = format!("{sum}:{body}");
    put.execute(params![key, value])?;
    Ok((key, value))
}

mod decode;
pub(super) use decode::outcome;
use decode::{decode, ordered};

pub(super) fn read(
    evidence: &mut Evidence<'_>,
    wt: &str,
    f: &TestFileRef,
) -> Result<Option<Known>> {
    let key = name(wt, f);
    let value = evidence.lookup(&key)?;
    read_value(evidence, wt, f, &key, value.as_deref())
}

fn read_value(
    evidence: &mut Evidence<'_>,
    wt: &str,
    f: &TestFileRef,
    key: &str,
    value: Option<&str>,
) -> Result<Option<Known>> {
    let mut rows = HashMap::new();
    let Some(record) = evidence.verify_value(wt, f, key, value, |r| {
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
        seen_at: string("seenAt"),
        key: string("key"),
        remote: string("remote"),
        states,
    }))
}

/// The stable release writes newer rows and leaves this witness alone, so a
/// mismatch is normal after a rollback. It proves nothing about this file and
/// says nothing about the others. Neither does a row that cannot be decoded.
fn proven(
    evidence: &mut Evidence<'_>,
    wt: &str,
    f: &TestFileRef,
    key: &str,
    value: Option<&str>,
) -> Result<Option<Known>> {
    match read_value(evidence, wt, f, key, value) {
        Err(
            Error::InvalidQuery
            | Error::FromSqlConversionFailure(..)
            | Error::InvalidColumnType(..)
            | Error::Utf8Error(..),
        ) => Ok(None),
        known => known,
    }
}

pub(super) const FILES: &str =
    "SELECT project,path,key,pending FROM test_file_keys WHERE worktree_id=? ORDER BY project,path";

// The comma following the quoted worktree is part of every canonical key.
// Its byte successor '-' closes the range, even for escaped or non-ASCII ids.
pub(super) fn witness_range(wt: &str) -> [String; 2] {
    let prefix = format!("dev.results.[{}", squeal_json::quote(wt));
    [format!("{prefix},"), format!("{prefix}-")]
}

fn witnesses(
    tx: &Transaction<'_>,
    wt: &str,
    mut visit: impl FnMut(&Row<'_>) -> Result<()>,
) -> Result<()> {
    let mut meta = tx.prepare("SELECT key,value FROM meta WHERE key>=? AND key<? ORDER BY key")?;
    let mut rows = meta.query(witness_range(wt))?;
    while let Some(row) = rows.next()? {
        visit(row)?;
    }
    Ok(())
}

/// The saved key is historical. Only the engine's independently validated
/// complete key can promote it to a hit. Unproved sets are not seeded.
pub fn load(tx: &Transaction<'_>, wt: &str) -> Result<Vec<(TestFileRef, Known)>> {
    Ok(load_with(tx, wt)?.0)
}

type Proven = Vec<(TestFileRef, Known)>;

/// Also the files whose stored witness does not prove their rows.
pub(crate) fn load_with(tx: &Transaction<'_>, wt: &str) -> Result<(Proven, Vec<TestFileRef>)> {
    // Recovery can exceed hook limits. Index only admitted names and never
    // buffer the raw witness bodies (including unrelated orphans).
    let mut stmt = tx.prepare(FILES)?;
    let mut files = stmt.query([wt])?;
    let mut names = HashMap::new();
    while let Some(row) = files.next()? {
        let file = TestFileRef::new(row.get_ref(0)?.as_str()?, row.get_ref(1)?.as_str()?);
        names.insert(name(wt, &file), file);
    }
    let mut evidence = Evidence::new(tx)?;
    let mut known = vec![];
    let mut unproved = vec![];
    witnesses(tx, wt, |row| {
        let key = row.get_ref(0)?.as_str()?;
        if let Some(file) = names.remove(key) {
            let value = row.get_ref(1)?.as_str()?;
            match proven(&mut evidence, wt, &file, key, Some(value))? {
                Some(k) => known.push((file, k)),
                None => unproved.push(file),
            }
        }
        Ok(())
    })?;
    known.sort_unstable_by(|(a, _), (b, _)| (&a.project, &a.path).cmp(&(&b.project, &b.path)));
    Ok((known, unproved))
}

impl crate::test_news::Budget {
    pub(crate) fn inventory(
        &mut self,
        tx: &Transaction<'_>,
        wt: &str,
        mut visit: impl FnMut(&Row<'_>, TestFileRef, Option<Known>) -> Result<()>,
    ) -> Result<()> {
        self.inventory_witnesses(tx, wt, None, |r, f, k, _| visit(r, f, k))
    }

    /// Only a writer-fenced patch may omit the range scan. A prior full
    /// admission excluded orphan witnesses; repeat that check at each edit.
    pub(crate) fn inventory_witnesses(
        &mut self,
        tx: &Transaction<'_>,
        wt: &str,
        dirty: Option<&std::collections::HashSet<TestFileRef>>,
        mut visit: impl FnMut(
            &Row<'_>,
            TestFileRef,
            Option<Known>,
            Option<(String, String)>,
        ) -> Result<()>,
    ) -> Result<()> {
        let mut evidence = Evidence::new(tx)?;
        if let Some(files) = dirty {
            let mut inventory = tx.prepare(&format!(
                "SELECT project,path,key,pending,{KEY_REVISION} FROM test_file_keys k
                 WHERE worktree_id=?1 AND project=?2 AND path=?3"
            ))?;
            let mut meta = tx.prepare("SELECT key,value FROM meta WHERE key=?")?;
            for f in files {
                let key = name(wt, f);
                let value = meta
                    .query_row([&key], |r| {
                        self.defer(r)?;
                        r.get::<_, String>(1)
                    })
                    .optional()?;
                let mut rows = inventory.query([wt, &f.project, &f.path])?;
                if let Some(row) = rows.next()? {
                    self.row(row)?;
                    let known = if let Some(value) = &value {
                        proven(&mut evidence, wt, f, &key, Some(value))?
                    } else {
                        None
                    };
                    visit(row, f.clone(), known, value.map(|v| (key, v)))?;
                }
            }
            return Ok(());
        }
        let mut pending = HashMap::<String, String>::new();
        witnesses(tx, wt, |row| {
            if pending.len() == crate::test_news::FILES {
                return Err(Error::InvalidQuery);
            }
            self.defer(row)?;
            pending.insert(row.get(0)?, row.get(1)?);
            Ok(())
        })?;
        let mut stmt = tx.prepare(&format!(
            "SELECT project,path,key,pending,{KEY_REVISION} FROM test_file_keys k
             WHERE worktree_id=?1 ORDER BY project,path"
        ))?;
        let mut files = stmt.query([wt])?;
        for _ in 0..crate::test_news::FILES {
            let Some(row) = files.next()? else { break };
            self.row(row)?;
            let file = TestFileRef::new(row.get_ref(0)?.as_str()?, row.get_ref(1)?.as_str()?);
            let key = name(wt, &file);
            let value = pending.remove(&key);
            let known = if let Some(value) = &value {
                self.witness(&key, value);
                proven(&mut evidence, wt, &file, &key, Some(value))?
            } else {
                None
            };
            visit(row, file, known, value.map(|v| (key, v)))?;
        }
        // Another version can forget a file and leave its witness behind.
        if files.next()?.is_some() {
            return Err(Error::InvalidQuery);
        }
        Ok(())
    }
}

/// One witness per requested file in request order. No partial answer or full history scan.
pub(crate) fn load_selected(
    tx: &Transaction<'_>,
    wt: &str,
    files: &[TestFileRef],
) -> Result<Option<Vec<Known>>> {
    if files.len() > crate::test_news::FILES {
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
