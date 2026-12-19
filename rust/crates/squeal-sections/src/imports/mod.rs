//! The imports fields of the snapshot (`importsOf` in `src/core/status/snapshot.ts`, `"newest"`
//! detail, as pathless `status --json` reads them) and `squealMismatchOf`
//! (`src/core/status/squeal-mismatch.ts`). Spec 018 D5: per import with a test file this
//! worktree lists, how many of those files are current here from it and the rest by reason
//! (`readImportsOf` in `src/core/status/imports.ts`). The `shared` part (`sharedOf` and its
//! pinned-Node probe) is row 032-08's: [`imports_of`] hands it the list it reads.

mod descriptor;
mod here;
pub(crate) mod js;
mod mismatch;
mod reads;
mod status;
mod tables;

use squeal_json::{Object, Value};
use squeal_store::{Snapshot, StoreError};

use crate::keys::TestFileKey;
use here::Here;
use tables::{ImportRecord, export_imports, identity_imports, listed_import_files};

pub use descriptor::{describe_differences, import_differences, parse_descriptor};
pub use mismatch::{KEY_FORMAT_VERSION, squeal_mismatch_of};
pub use status::source_label;

/// `blockingDifferences` over two descriptors as the `environments` table stores them (`null`,
/// or text `parseDescriptor` does not accept, is no descriptor): what keeps an imported pass of
/// `exported` from keying as `local`, each text a JavaScript string.
pub fn blocking_differences_of(
    exported: Option<&str>,
    local: Option<&str>,
) -> Vec<squeal_json::JsString> {
    let parse = |text: Option<&str>| text.and_then(descriptor::parse_descriptor);
    descriptor::blocking_differences(parse(exported).as_ref(), parse(local).as_ref())
}

/// What `importsOf` reads with `"newest"` detail.
#[derive(Debug, Clone, PartialEq)]
pub struct ImportsOf {
    /// The snapshot's fields: `newestImport` when an import has a test file here; `shared` is
    /// row 032-08's.
    pub fragment: Object,
    /// The `ImportStatus` list `sharedOf` takes: the newest import with a file here, or every
    /// import with one when `shared.ref` is set and the newest names a Node (spec 018 D19).
    pub imports: Vec<Value>,
}

/// `importsOf(store, worktreeId, keys, root, "newest")` less `shared`; `shared_ref_set`: the
/// policy's `shared.ref` is not `null`.
pub fn imports_of(
    s: &Snapshot<'_>,
    worktree_id: &str,
    keys: &[TestFileKey],
    shared_ref_set: bool,
) -> Result<ImportsOf, StoreError> {
    let newest = read_imports(s, worktree_id, keys, true)?;
    let node_of_newest = shared_ref_set && newest.first().is_some_and(|i| i.get("node").is_some());
    let imports = if node_of_newest {
        read_imports(s, worktree_id, keys, false)?
    } else {
        newest
    };
    let mut fragment = Object::new();
    if let Some(first) = imports.first() {
        fragment.insert("newestImport", first.clone());
    }
    Ok(ImportsOf { fragment, imports })
}

/// `readImportsOf(store, worktreeId, keys, () => importCountsByFile(store, worktreeId), newest)`:
/// each import with a file `keys` lists, newest first, as `ImportStatus` JSON; with `newest`, only
/// the newest such import.
pub fn read_imports(
    s: &Snapshot<'_>,
    worktree_id: &str,
    keys: &[TestFileKey],
    newest: bool,
) -> Result<Vec<Value>, StoreError> {
    let identities = identity_imports(s)?;
    let imports = export_imports(s, &identities)?;
    if imports.is_empty() {
        return Ok(Vec::new());
    }
    let here = Here::read(s, worktree_id, keys, &identities)?;
    let files: Vec<Value> = keys
        .iter()
        .map(|k| squeal_json::array![k.test_file.project.as_str(), k.test_file.path.as_str()])
        .collect();
    let listed_files = squeal_json::to_string(&Value::Array(files));
    let listed = |records: &[&ImportRecord]| -> Result<Vec<Value>, StoreError> {
        let ids: Vec<&str> = records.iter().map(|r| r.id.as_str()).collect();
        let rows = listed_import_files(s, &ids, &listed_files)?;
        let mut out = Vec::new();
        for record in records {
            let of = rows.get(&record.id).cloned().unwrap_or_default();
            out.extend(status::status_of(record, &of, &here)?);
        }
        Ok(out)
    };
    if !newest {
        return listed(&imports.iter().collect::<Vec<_>>());
    }
    let (first, older) = imports.split_first().expect("an import");
    let found = listed(&[first])?;
    if !found.is_empty() || older.is_empty() {
        return Ok(found);
    }
    let ids: Vec<&str> = older.iter().map(|i| i.id.as_str()).collect();
    let matched =
        tables::newest_import_with_listed_files(s, &ids, &listed_files, !keys.is_empty())?;
    match matched.and_then(|id| older.iter().find(|i| i.id == id)) {
        Some(record) => listed(&[record]),
        None => Ok(Vec::new()),
    }
}
