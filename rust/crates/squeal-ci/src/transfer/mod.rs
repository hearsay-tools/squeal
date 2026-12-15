//! Spec 018 D2, D3 and D11. No path-based writer before cutover: even the
//! store used to exercise transfer is a private in-memory SQLite database.
mod environment;
mod export;
mod keys;
mod lists;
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
use squeal_store::repos::TestFileRef;
use std::collections::{HashMap, HashSet};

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
        let schema = include_str!("../../../../../test/contracts/store/schema.sql")
            .split("\n-- database: ")
            .nth(1)
            .and_then(|s| s.strip_prefix("store.sqlite\n"))
            .ok_or("missing store.sqlite contract")?;
        db.execute_batch(schema)?;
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

/// As in `importSlices`, publish the record last. A private scratch store has
/// no competing writer, so all stages can share the dry run's transaction.
pub fn import_results(
    store: &ScratchStore,
    bundle: &Value,
    options: ImportOptions<'_>,
    here: Option<&Rekeying<'_>>,
) -> Result<ImportCounts> {
    parse_bundle(bundle.clone())?;
    let format = &bundle["header"]["keyFormat"];
    if number(format) != Some(KEY_FORMAT_VERSION as f64) {
        return Err(format!(
            "the export's key format is {}; this Squeal's is {KEY_FORMAT_VERSION}",
            to_string(format)
        )
        .into());
    }
    let tx = store.0.unchecked_transaction()?;
    let mut counts = ImportCounts::default();
    lists::add_missing(&tx, bundle, options, &mut counts)?;
    let mut outcomes = match here {
        Some(local) => rekey_files(store, bundle, local)?,
        None => HashMap::new(),
    };
    let ids = rows::record_files(&tx, bundle, options.import_id, here, &mut outcomes)?;
    counts.rekeyed = outcomes
        .values()
        .filter(|o| matches!(o, RekeyOutcome::Rekeyed { .. }))
        .count();
    rows::add_results(&tx, bundle, options, &ids, &outcomes, &mut counts)?;
    environment::put(&tx, bundle, options.now)?;
    let header = to_string(&bundle["header"]);
    tx.execute(
        "INSERT OR IGNORE INTO imports(id,header,file_hash,imported_at) VALUES (?,?,?,?)",
        params![options.import_id, header, options.file_hash, options.now],
    )?;
    tx.execute(
        "INSERT OR IGNORE INTO imports(id,header,file_hash,imported_at)
        SELECT id,?,?,? FROM import_identities WHERE import_id=?",
        params![header, options.file_hash, options.now, options.import_id],
    )?;
    if options.dry_run {
        tx.rollback()?;
    } else {
        tx.commit()?;
    }
    Ok(counts)
}
