//! Spec 018 D2, D3 and D11. Shared transfer logic for scratch fixtures and the CLI.
mod repository;
pub use repository::{environments_at, export_at, export_header, import_at};
mod environment;
mod export;
mod git_looks;
mod kept;
mod keys;
mod lists;
pub use kept::keep;
mod queued;
pub(crate) use git_looks::say_git_kind;
use lists::current_files;
pub use lists::moved;
pub use queued::*;
mod rows;

use crate::{
    codec::parse_bundle,
    withheld::{entries, items, number, strings},
};
pub use export::{ExportedResults, export_results};
pub use keys::{GIT_ENTRY, RekeyOutcome, Rekeying, at_keys_ci, git_entry_hash, rekey_files};
use rusqlite::{Connection, OptionalExtension, params};
use squeal_json::{Object, Value, object, parse, to_string};
use squeal_keys::{digest::sha256_text, environment::KEY_FORMAT_VERSION, js::sorted_unique};
use squeal_store::{repos::TestFileRef, result_set::WHOLE_SETS};
use std::{
    collections::{HashMap, HashSet},
    path::Path,
    time::{Duration, Instant},
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const MAPS: [&str; 3] = ["observed", "observedDirect", "observedModules"];
const METHOD: &str = "static imports plus declared inputs";
fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}
fn id(f: &Value) -> TestFileRef {
    TestFileRef::new(text(&f["project"]), text(&f["path"]))
}

/// The frozen main schema, including the lazy tables. No caller-supplied database.
pub struct ScratchStore(Connection);
impl ScratchStore {
    pub fn new() -> Result<Self> {
        let db = Connection::open_in_memory()?;
        db.execute_batch(repository::schema())?;
        let version: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version != squeal_store::SCHEMA_VERSION {
            return Err("unsupported store.sqlite schema".into());
        }
        Ok(Self(db))
    }
    /// Fixture setup and inspection.
    pub fn connection(&self) -> &Connection {
        &self.0
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ImportOptions<'a> {
    pub import_id: &'a str,
    pub file_hash: &'a str,
    pub now: i64,
    pub dry_run: bool,
}
#[derive(Debug, Default, PartialEq, Eq)]
pub struct ImportCounts {
    pub results: usize,
    pub already_stored: usize,
    pub closures: usize,
    pub observed: usize,
    pub startup: usize,
    pub rekeyed: usize,
}

/// Check before opening or creating a store, including the CI-only carry marker.
pub fn validate_import(bundle: &Value) -> Result<()> {
    if bundle["header"]
        .get("carry")
        .is_some_and(|v| v.as_bool() != Some(false))
    {
        return Err("it is a carry export (ci export --carry or --select), a pull request's partial results; squeal import takes no carry export, and has no option to".into());
    }
    let format = &bundle["header"]["keyFormat"];
    if number(format) != Some(KEY_FORMAT_VERSION as f64) {
        return Err(format!(
            "the export's key format is {}; this Squeal's is {KEY_FORMAT_VERSION}",
            to_string(format)
        )
        .into());
    }
    Ok(())
}

pub fn import_results(
    store: &ScratchStore,
    bundle: &Value,
    options: ImportOptions<'_>,
    here: Option<&Rekeying<'_>>,
) -> Result<ImportCounts> {
    parse_bundle(bundle.clone())?;
    validate_import(bundle)?;
    import_slices(store.connection(), bundle, options, here, &|| options.now)
}

// A dry run owns one outer transaction. A real import releases the writer between slices.
struct Slice<'a> {
    tx: rusqlite::Transaction<'a>,
    acquired: Instant,
}
fn slice(db: &Connection) -> Result<Option<Slice<'_>>> {
    if !db.is_autocommit() {
        return Ok(None);
    }
    Ok(Some(Slice {
        tx: repository::begin(db)?,
        acquired: Instant::now(),
    }))
}
fn finish(slice: Option<Slice<'_>>) -> Result<()> {
    if let Some(Slice { tx, acquired }) = slice {
        let shared = tx.path().is_some_and(|p| !p.is_empty());
        tx.commit()?;
        // Spec 021 D3: let another writer take its turn, with the lock free for at
        // least as long as we held it. A scratch store has no competing writers.
        if shared {
            std::thread::sleep(acquired.elapsed().max(Duration::from_millis(10)));
        }
    }
    Ok(())
}
const FILES: usize = 500;
fn import_slices(
    db: &Connection,
    bundle: &Value,
    options: ImportOptions<'_>,
    here: Option<&Rekeying<'_>>,
    clock: &dyn Fn() -> i64,
) -> Result<ImportCounts> {
    let said = git_looks::without_unsaid(bundle);
    let bundle = said.as_ref().unwrap_or(bundle);
    let dry = options.dry_run.then(|| repository::begin(db)).transpose()?;
    let mut counts = ImportCounts::default();
    lists::add_missing(
        db,
        bundle,
        options,
        &mut counts,
        &current_files(db, bundle)?,
    )?;
    let mut outcomes = match here {
        Some(local) => {
            let read = db
                .is_autocommit()
                .then(|| db.unchecked_transaction())
                .transpose()?;
            let outcomes = keys::rekey_in(db, bundle, local)?;
            if let Some(read) = read {
                read.commit()?;
            }
            outcomes
        }
        None => HashMap::new(),
    };
    let mut ids = HashMap::new();
    let marker = format!("importing:{}", options.import_id);
    for (i, files) in items(&bundle["testFiles"]).chunks(FILES).enumerate() {
        let tx = slice(db)?;
        if i == 0 {
            repository::ensure_tables(db)?;
            db.execute(
                "INSERT OR REPLACE INTO meta(key,value) VALUES (?,?)",
                params![marker, options.now.to_string()],
            )?;
        }
        ids.extend(rows::record_files(
            db,
            bundle,
            files,
            options.import_id,
            here,
            &mut outcomes,
        )?);
        finish(tx)?;
    }
    counts.rekeyed = outcomes
        .values()
        .filter(|o| matches!(o, RekeyOutcome::Rekeyed { .. }))
        .count();
    rows::add_results(db, bundle, options, &ids, &outcomes, &mut counts, clock)?;
    let tx = slice(db)?;
    if ids.is_empty() {
        repository::ensure_tables(db)?;
    }
    complete(db, bundle, options, &marker)?;
    finish(tx)?;
    if let Some(tx) = dry {
        tx.rollback()?;
    }
    Ok(counts)
}

fn complete(
    db: &Connection,
    bundle: &Value,
    options: ImportOptions<'_>,
    marker: &str,
) -> Result<()> {
    environment::put(db, bundle, options.now)?;
    let mut header = bundle["header"].clone();
    if let Value::Object(header) = &mut header {
        header.insert(git_looks::GIT_SAID, true);
    }
    let header = to_string(&header);
    db.execute(
        "INSERT OR IGNORE INTO imports(id,header,file_hash,imported_at) VALUES (?,?,?,?)",
        params![options.import_id, header, options.file_hash, options.now],
    )?;
    db.execute(
        "INSERT OR IGNORE INTO imports(id,header,file_hash,imported_at)
        SELECT id,?,?,? FROM import_identities WHERE import_id=?",
        params![header, options.file_hash, options.now, options.import_id],
    )?;
    db.execute("DELETE FROM meta WHERE key=?", [marker])?;
    Ok(())
}
