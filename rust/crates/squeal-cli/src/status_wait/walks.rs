//! The frozen store's import walks and fallbacks are valid only at the selected keys.
use super::list;
use rusqlite::{OptionalExtension, params};
use squeal_json::Value;
use squeal_states::model::KeyRow;
use squeal_store::{Snapshot, StoreError};
use std::collections::{HashMap, HashSet};

/// Which files name a source, by index.
#[derive(Default)]
pub(super) struct Readers {
    of: HashMap<String, HashSet<usize>>,
    /// The files whose own list is there. Of any other file it says nothing
    /// that it does not name the source.
    listed: HashSet<usize>,
}
impl Readers {
    pub fn names(&self, source: &str, file: usize) -> bool {
        self.of.get(source).is_some_and(|hits| hits.contains(&file))
    }
    /// The engine names a path, which can be a file of several projects. This
    /// one is not meant if its own list lacks the source and another's has it.
    /// Another worktree can have written the list of one of them (032-1221).
    pub fn another_reads(&self, source: &str, file: usize, keys: &[KeyRow]) -> bool {
        let path = &keys[file].test_file.path;
        let same = |&hit: &usize| keys[hit].test_file.path == *path;
        self.listed.contains(&file)
            && (self.of.get(source)).is_some_and(|hits| hits.iter().any(same))
    }
}

pub(super) fn readers(
    db: &Snapshot<'_>,
    wt: &str,
    keys: &[KeyRow],
    sources: &HashSet<&str>,
) -> Result<Readers, StoreError> {
    let mut found = Readers::default();
    if sources.is_empty() {
        return Ok(found);
    }
    let has_walk = db.has_table("test_file_imports")?;
    let has_paths = db.has_table("test_file_closure_paths")?;
    let mut closures = db
        .connection()
        .prepare(
            "SELECT t.closure_paths FROM test_files t WHERE t.project=?1 AND t.path=?2
         AND (t.updated_by=?3 OR EXISTS (SELECT 1 FROM main.test_file_keys k
         WHERE k.worktree_id=t.updated_by AND k.project=t.project AND k.path=t.path AND k.key=?4))",
        )
        .map_err(|e| db.error(e))?;
    for (i, key) in keys.iter().enumerate() {
        let f = &key.test_file;
        let mut add = |v: &Value| {
            if let Some(path) = v.as_str()
                && sources.contains(path)
            {
                found.of.entry(path.to_owned()).or_default().insert(i);
            }
        };
        let closure = closures
            .query_row(params![f.project, f.path, wt, key.key], |r| {
                r.get::<_, String>(0)
            })
            .optional()
            .map_err(|e| db.error(e))?;
        if let Some(raw) = closure {
            for path in list(&db.json("closure_paths", &raw)?) {
                add(path);
            }
            if key.key.is_some() {
                found.listed.insert(i);
            }
        }
        let Some(k) = &key.key else { continue };
        let walk = if has_walk {
            db.connection()
                .query_row(
                    "SELECT imports FROM test_file_imports WHERE project=? AND path=? AND key=?",
                    params![f.project, f.path, k],
                    |r| r.get::<_, Vec<u8>>(0),
                )
                .optional()
                .map_err(|e| db.error(e))?
        } else {
            None
        };
        if let Some(bytes) = walk {
            for edge in list(&inflate(db, &bytes)?) {
                add(&edge[0]);
                for path in list(&edge[1]).iter().chain(list(&edge[2])) {
                    add(path);
                }
            }
        } else if has_paths {
            let paths = db
                .connection()
                .query_row(
                    "SELECT paths FROM test_file_closure_paths
                 WHERE worktree_id=? AND project=? AND path=? AND key=?",
                    params![wt, f.project, f.path, k],
                    |r| r.get::<_, Vec<u8>>(0),
                )
                .optional()
                .map_err(|e| db.error(e))?;
            if let Some(bytes) = paths {
                for path in list(&inflate(db, &bytes)?) {
                    add(path);
                }
            }
        }
    }
    Ok(found)
}
fn inflate(db: &Snapshot<'_>, bytes: &[u8]) -> Result<Value, StoreError> {
    let data = squeal_store::decode::inflate_raw(bytes).map_err(|reason| StoreError::Decode {
        store: db.store().into(),
        column: "stored walk".into(),
        reason,
    })?;
    db.json("stored walk", &String::from_utf8_lossy(&data))
}

/// Row 011-446: which of `sources` this file's own walk entry imports at its
/// key, statically or dynamically. No walk at the key means none.
pub(super) fn direct(
    db: &Snapshot<'_>,
    key: &KeyRow,
    sources: &[&str],
) -> Result<Vec<String>, StoreError> {
    let f = &key.test_file;
    let Some(k) = &key.key else {
        return Ok(vec![]);
    };
    if !db.has_table("test_file_imports")? {
        return Ok(vec![]);
    }
    let walk = db
        .connection()
        .query_row(
            "SELECT imports FROM test_file_imports WHERE project=? AND path=? AND key=?",
            params![f.project, f.path, k],
            |r| r.get::<_, Vec<u8>>(0),
        )
        .optional()
        .map_err(|e| db.error(e))?;
    let Some(bytes) = walk else {
        return Ok(vec![]);
    };
    let edges = inflate(db, &bytes)?;
    let Some(own) = list(&edges).iter().find(|e| e[0] == f.path.as_str()) else {
        return Ok(vec![]);
    };
    let imports = list(&own[1])
        .iter()
        .chain(list(&own[2]))
        .collect::<Vec<_>>();
    Ok(sources
        .iter()
        .filter(|s| imports.iter().any(|v| v.as_str() == Some(**s)))
        .map(|s| (*s).to_owned())
        .collect())
}
