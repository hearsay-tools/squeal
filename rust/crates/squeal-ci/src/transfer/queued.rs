//! 032-1120. The clone's writer owns its transactions. Give it the same
//! placements as the CLI, a few whole files at a time. Prove keys outside
//! the writer and publish the completion record only after the last result.
use super::*;
use rusqlite::Transaction;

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
    pub fn prepare(&self, db: &Connection, protected: &lists::Protected) -> Result<lists::Maps> {
        lists::prepare(db, &self.bundle, protected)
    }
    pub fn begin(
        &self,
        tx: &Transaction<'_>,
        protected: &lists::Protected,
        maps: &lists::Maps,
    ) -> Result<()> {
        repository::ensure_tables(tx)?;
        tx.execute(
            "INSERT OR REPLACE INTO meta(key,value) VALUES (?,?)",
            params![self.marker(), self.at.to_string()],
        )?;
        maps.apply(tx)?;
        lists::add_startup(tx, &self.bundle, protected, &mut ImportCounts::default())
    }
    pub fn finish(&self, tx: &Transaction<'_>) -> Result<()> {
        complete(tx, &self.bundle, self.options(), &self.marker())
    }
    pub fn batches(&self) -> impl Iterator<Item = Value> + '_ {
        let mut results = HashMap::<TestFileRef, Vec<&Value>>::new();
        for r in items(&self.bundle["results"]) {
            results
                .entry(TestFileRef::new(text(&r["project"]), text(&r["testPath"])))
                .or_default()
                .push(r);
        }
        items(&self.bundle["testFiles"])
            .chunks(64)
            .map(move |files| {
                let rows = files
                    .iter()
                    .flat_map(|f| results.remove(&id(f)).unwrap_or_default())
                    .cloned()
                    .collect();
                object! {
                    "header" => self.bundle["header"].clone(),
                    "environments" => self.bundle["environments"].clone(),
                    "testFiles" => files.to_vec(),
                    "results" => Value::Array(rows),
                }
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
