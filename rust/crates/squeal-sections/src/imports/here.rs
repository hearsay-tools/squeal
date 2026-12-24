//! What one exported file's comparison reads of this worktree (`Here` and `hereOf` in
//! `src/core/status/imports.ts`): its key rows, current states by import, environments, re-keys,
//! closure lists and observed entries, and the runtime files that keep a file from a key.
//!
//! A store holds up to hundreds of imports of the same files. What this worktree holds for a file,
//! a key or an environment is the same for each of them, so it is read and hashed once per read
//! (rows 018-83 and 011-411; 032-557).

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::rc::Rc;

use squeal_store::{Snapshot, StoreError};

use super::descriptor::{Descriptor, rekeyed_hash};
use squeal_json::JsString;

use super::js::{string_of, text_of};
use super::reads::{
    MissingInput, STATIC_LIST, StoredEnvironment, import_counts, imports_waiting, list_hash,
    missing_inputs, parse_entries, read_environment, static_list_hash, worktree_environments,
};
use super::tables::{ImportFile, Rekey};
use crate::keys::{TestFileKey, test_file_id};

/// The observed maps an import's hash covers, in `OBSERVED_MAPS` order, with each one's `meta` key
/// prefix (`observedMetaKey`, `observedDirectMetaKey`, `observedModulesMetaKey`).
const OBSERVED_MAPS: [(&str, &str); 3] = [
    ("observed", "observed."),
    ("observedDirect", "observedDirect."),
    ("observedModules", "observedModules."),
];

pub struct Here<'s, 'c> {
    s: &'s Snapshot<'c>,
    pub keys: HashMap<String, &'s TestFileKey>,
    /// Current test and file states by `testFileId`, and of those by import (further identities
    /// folded into their import).
    current: HashMap<String, i64>,
    from_import: HashMap<String, HashMap<String, i64>>,
    identities: &'s HashMap<String, String>,
    pub environments: Vec<StoredEnvironment>,
    rekeys: HashMap<String, Rekey>,
    pub waiting: HashSet<JsString>,
    missing: HashMap<JsString, Vec<MissingInput>>,
    entries: RefCell<HashMap<String, HashMap<JsString, Vec<JsString>>>>,
    /// Closure hashes by `testFileId`, of the static list or the whole one.
    closures: Memo<(bool, String), Option<String>>,
    observed: Memo<String, String>,
    descriptors: Memo<String, Option<Rc<Descriptor>>>,
    rekeyed: Memo<(String, String), bool>,
    /// The imports with a result at a key.
    stored: Memo<String, Rc<HashSet<String>>>,
}

/// Values made at most once per read, by what they are made from.
type Memo<K, V> = RefCell<HashMap<K, V>>;

fn once<K: Eq + Hash, V: Clone>(
    made: &Memo<K, V>,
    key: K,
    make: impl FnOnce() -> Result<V, StoreError>,
) -> Result<V, StoreError> {
    if let Some(value) = made.borrow().get(&key) {
        return Ok(value.clone());
    }
    let value = make()?;
    made.borrow_mut().insert(key, value.clone());
    Ok(value)
}

/// The import an identity belongs to (`importOfIdentity`).
pub fn import_of(identities: &HashMap<String, String>, id: &str) -> String {
    identities.get(id).cloned().unwrap_or_else(|| id.to_owned())
}

impl<'s, 'c> Here<'s, 'c> {
    pub fn read(
        s: &'s Snapshot<'c>,
        worktree_id: &str,
        keys: &'s [TestFileKey],
        identities: &'s HashMap<String, String>,
    ) -> Result<Self, StoreError> {
        let (current, from_import) = import_counts(s, worktree_id, identities)?;
        let rekeys = super::tables::import_rekeys(s, worktree_id)?
            .into_iter()
            .map(|r| {
                (
                    format!("{}\0{}", r.import_id, test_file_id(&r.project, &r.path)),
                    r,
                )
            })
            .collect();
        Ok(Here {
            s,
            keys: keys.iter().map(|k| (k.id(), k)).collect(),
            current,
            from_import,
            identities,
            environments: worktree_environments(s, worktree_id)?,
            rekeys,
            waiting: imports_waiting(s, worktree_id)?,
            missing: missing_inputs(s, worktree_id)?,
            entries: Memo::default(),
            closures: Memo::default(),
            observed: Memo::default(),
            descriptors: Memo::default(),
            rekeyed: Memo::default(),
            stored: Memo::default(),
        })
    }

    pub fn current(&self, id: &str) -> i64 {
        self.current.get(id).copied().unwrap_or(0)
    }

    pub fn imported_from(&self, id: &str, import_id: &str) -> i64 {
        self.from_import
            .get(id)
            .and_then(|counts| counts.get(import_id))
            .copied()
            .unwrap_or(0)
    }

    pub fn rekey(&self, file: &ImportFile) -> Option<&Rekey> {
        self.rekeys
            .get(&format!("{}\0{}", file.import_id, file.id()))
    }

    pub fn environment_of(&self, project: &str) -> Option<&StoredEnvironment> {
        self.environments.iter().find(|e| e.project == project)
    }

    /// `readEnvironment`: the descriptor stored under `hash`.
    pub fn environment(&self, hash: &str) -> Result<Option<Rc<Descriptor>>, StoreError> {
        once(&self.descriptors, hash.to_owned(), || {
            Ok(read_environment(self.s, hash)?.map(Rc::new))
        })
    }

    /// Whether D10 lets an imported pass at `environment` re-key to this worktree's for `project`.
    pub fn rekeys(&self, project: &str, environment: &str) -> Result<bool, StoreError> {
        let key = (project.to_owned(), environment.to_owned());
        once(&self.rekeyed, key, || {
            let ours = self
                .environment_of(project)
                .map(|e| (e.hash.as_str(), e.descriptor.as_ref()));
            let theirs = self.environment(environment)?;
            Ok(rekeyed_hash(environment, theirs.as_deref(), ours).is_some())
        })
    }

    /// Whether the store holds a result import `import_id` stored at `key`.
    pub fn stored(&self, import_id: &str, key: &str) -> Result<bool, StoreError> {
        let imports = once(&self.stored, key.to_owned(), || {
            self.imports_at(key).map(Rc::new)
        })?;
        Ok(imports.contains(import_id))
    }

    fn imports_at(&self, key: &str) -> Result<HashSet<String>, StoreError> {
        let mut statement = self
            .s
            .connection()
            .prepare(
                "SELECT r.worktree_id FROM results r JOIN checks c ON c.id = r.check_id
                 WHERE r.key = ?1",
            )
            .map_err(|e| self.s.error(e))?;
        let marks = statement
            .query_map([key], |row| Ok(text_of(row.get_ref(0)?)))
            .map_err(|e| self.s.error(e))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| self.s.error(e))?;
        Ok(marks
            .iter()
            .filter_map(|mark| mark.strip_prefix("import:"))
            .map(|id| import_of(self.identities, id))
            .collect())
    }

    /// The hash of the closure list this worktree holds for `file`, as `file.closure` was made.
    pub fn closure(&self, file: &ImportFile) -> Result<Option<String>, StoreError> {
        let whole = !file.closure.starts_with(STATIC_LIST);
        once(&self.closures, (whole, file.id()), || {
            self.closure_hash(file, whole)
        })
    }

    fn closure_hash(&self, file: &ImportFile, whole: bool) -> Result<Option<String>, StoreError> {
        let rows = self.s.select(
            "test_files",
            &["closure_paths"],
            "WHERE project = ?1 AND path = ?2",
            (&file.project, &file.path),
        )?;
        let Some(row) = rows.first() else {
            return Ok(None);
        };
        let bad = |reason: &str| StoreError::Decode {
            store: self.s.store().to_owned(),
            column: "test_files.closure_paths".to_owned(),
            reason: reason.to_owned(),
        };
        let text = row
            .get("closure_paths")
            .and_then(|v| v.as_text())
            .ok_or_else(|| bad("not text"))?;
        let parsed = self.s.json("closure_paths", text)?;
        let paths: Vec<JsString> = parsed
            .as_array()
            .ok_or_else(|| bad("not an array"))?
            .iter()
            .map(string_of)
            .collect();
        if whole {
            return Ok(Some(list_hash(&paths)));
        }
        let observed = self
            .entries("observed", &file.project)?
            .get(&JsString::from(file.path.as_str()))
            .cloned()
            .unwrap_or_default();
        Ok(Some(static_list_hash(&paths, &observed)))
    }

    /// `observedHash` of this store's observed entries of `file`.
    pub fn observed(&self, file: &ImportFile) -> Result<String, StoreError> {
        once(&self.observed, file.id(), || self.observed_hash(file))
    }

    fn observed_hash(&self, file: &ImportFile) -> Result<String, StoreError> {
        let mut taken = Vec::new();
        for (map, _) in OBSERVED_MAPS {
            let path = JsString::from(file.path.as_str());
            if let Some(paths) = self.entries(map, &file.project)?.get(&path) {
                taken.extend(paths.iter().map(|p| {
                    let mut entry = JsString::from(format!("{map}:"));
                    entry.push_js(p);
                    entry
                }));
            }
        }
        Ok(list_hash(&taken))
    }

    /// The runtime files the applied record names missing for `file` (`missingInputs`).
    pub fn missing(&self, file: &ImportFile) -> &[MissingInput] {
        self.missing
            .get(&JsString::from(file.id()))
            .map_or(&[], Vec::as_slice)
    }

    /// `readSharedEntries(store, <map's key>(project))`, read once per key.
    fn entries(
        &self,
        map: &str,
        project: &str,
    ) -> Result<std::cell::Ref<'_, HashMap<JsString, Vec<JsString>>>, StoreError> {
        let prefix = OBSERVED_MAPS
            .iter()
            .find(|(m, _)| *m == map)
            .map_or("", |(_, p)| p);
        let key = format!("{prefix}{project}");
        if !self.entries.borrow().contains_key(&key) {
            let parsed = parse_entries(self.s.meta(&key)?.as_deref());
            self.entries.borrow_mut().insert(key.clone(), parsed);
        }
        Ok(std::cell::Ref::map(self.entries.borrow(), |all| &all[&key]))
    }
}
