//! 032-1120. The clone's writer owns its transactions. Give it the same
//! placements as the CLI, a few whole files at a time. Prove keys outside
//! the writer and publish the completion record only after the last result.
use super::*;
use rusqlite::Transaction;

/// Only for re-proving part of an already imported export in the same
/// worktree and environments. A relisting cannot add startup observations.
pub fn relisted(bundle: &Value, due: &HashSet<TestFileRef>) -> Value {
    let files = items(&bundle["testFiles"])
        .iter()
        .filter(|f| due.contains(&id(f)));
    let rows = items(&bundle["results"])
        .iter()
        .filter(|r| due.contains(&TestFileRef::new(text(&r["project"]), text(&r["testPath"]))));
    object! {
        "header" => bundle["header"].clone(),
        "environments" => bundle["environments"].clone(),
        "testFiles" => Value::Array(files.cloned().collect()),
        "results" => Value::Array(rows.cloned().collect()),
        "observedStartup" => Value::Array(vec![]),
    }
}

#[derive(Default)]
pub struct Proofs(lists::Shared);

pub struct Upload {
    bundle: Value,
    hash: String,
    id: String,
    at: i64,
}
impl Upload {
    pub fn new(bundle: Value, hash: String, id: String, at: i64) -> Result<Self> {
        validate_import(&bundle)?;
        Ok(Self {
            bundle,
            hash,
            id,
            at,
        })
    }
    fn options(&self) -> ImportOptions<'_> {
        ImportOptions {
            import_id: &self.id,
            file_hash: &self.hash,
            now: self.at,
            dry_run: false,
        }
    }
    fn marker(&self) -> String {
        format!("importing:{}", self.id)
    }
    pub fn protected(&self, db: &Connection) -> rusqlite::Result<lists::Protected> {
        current_files(db, &self.bundle)
    }
    pub fn prepare(&self, db: &Connection, protected: &lists::Protected) -> Result<lists::Maps> {
        lists::prepare(db, &self.bundle, protected)
    }
    /// Whether `begin` can write a name that a run observed, or a startup file.
    pub fn grows(&self, maps: &lists::Maps) -> bool {
        !maps.is_empty() || !items(&self.bundle["observedStartup"]).is_empty()
    }
    /// False means the reader must prepare a new plan. Check before the
    /// first write: a run can finish without changing a single map entry.
    pub fn begin(
        &self,
        tx: &Transaction<'_>,
        protected: &lists::Protected,
        maps: &lists::Maps,
    ) -> Result<bool> {
        if !maps.fresh(tx, protected, &self.bundle)? {
            return Ok(false);
        }
        repository::ensure_tables(tx)?;
        tx.execute(
            "INSERT OR REPLACE INTO meta(key,value) VALUES (?,?)",
            params![self.marker(), self.at.to_string()],
        )?;
        maps.apply(tx)?;
        lists::add_startup(tx, &self.bundle, &mut ImportCounts::default())?;
        Ok(true)
    }
    pub fn finish(&self, tx: &Transaction<'_>) -> Result<()> {
        complete(tx, &self.bundle, self.options(), &self.marker())
    }
    pub fn batches(&self) -> impl Iterator<Item = Value> + '_ {
        batches(&self.bundle, 64)
    }
    // Building the input tree once per four files wastes time. But keeping
    // the writer through 64 files with large closures held it for over 1 s
    // on a four-CPU host. Yield between writes, never within one file's set.
    pub fn writes(
        batch: &Value,
        mut proofs: HashMap<TestFileRef, RekeyOutcome>,
    ) -> impl Iterator<Item = (Value, HashMap<TestFileRef, RekeyOutcome>)> + '_ {
        batches(batch, 4).map(move |part| {
            let outcomes = items(&part["testFiles"])
                .iter()
                .filter_map(|f| proofs.remove_entry(&id(f)))
                .collect();
            (part, outcomes)
        })
    }
    pub fn prove(
        cache: &mut Proofs,
        db: &Connection,
        batch: &Value,
        here: &Rekeying<'_>,
    ) -> Result<HashMap<TestFileRef, RekeyOutcome>> {
        keys::prove(db, batch, here, &mut cache.0)
    }
    pub fn write(
        &self,
        tx: &Transaction<'_>,
        batch: &Value,
        here: &Rekeying<'_>,
        mut outcomes: HashMap<TestFileRef, RekeyOutcome>,
    ) -> Result<()> {
        lists::closures(
            tx,
            items(&batch["testFiles"]),
            self.options(),
            &mut ImportCounts::default(),
        )?;
        let ids = rows::record_files(
            tx,
            batch,
            items(&batch["testFiles"]),
            &self.id,
            Some(here),
            &mut outcomes,
        )?;
        rows::add_results(
            tx,
            batch,
            self.options(),
            &ids,
            &outcomes,
            &mut ImportCounts::default(),
            &crate::parts::now,
        )
    }
}

fn batches(bundle: &Value, size: usize) -> impl Iterator<Item = Value> + '_ {
    let mut results = HashMap::<TestFileRef, Vec<&Value>>::new();
    for r in items(&bundle["results"]) {
        results
            .entry(TestFileRef::new(text(&r["project"]), text(&r["testPath"])))
            .or_default()
            .push(r);
    }
    items(&bundle["testFiles"]).chunks(size).map(move |files| {
        let rows = files
            .iter()
            .flat_map(|f| results.remove(&id(f)).unwrap_or_default())
            .cloned()
            .collect();
        object! {
            "header" => bundle["header"].clone(),
            "environments" => bundle["environments"].clone(),
            "testFiles" => files.to_vec(),
            "results" => Value::Array(rows),
        }
    })
}
