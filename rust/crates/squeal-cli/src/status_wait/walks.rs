//! The frozen store's import walks and fallbacks are valid only at the selected keys.
use super::list;
use rusqlite::{OptionalExtension, params};
use squeal_json::Value;
use squeal_policy::InputMatcher;
use squeal_states::model::KeyRow;
use squeal_store::{Snapshot, StoreError};
use std::collections::{HashMap, HashSet};

/// A sibling can own the shared closure, and an import walk need not
/// include declared inputs. Match only the missing source, not the tree.
/// Each rule's negations apply only inside that rule. A list applies to all.
pub(super) fn declared(inputs: &Value, path: &str) -> impl Fn(&str) -> bool {
    let includes = |globs: &Value| {
        InputMatcher::new(list(globs).iter().filter_map(Value::as_js_str))
            .is_ok_and(|m| m.matches(path))
    };
    let all = inputs.as_object().is_none() && includes(inputs);
    let tests = inputs.as_object().and_then(|map| {
        let mut names = map
            .iter()
            .filter_map(|(test, globs)| includes(globs).then_some(test))
            .peekable();
        names.peek()?;
        InputMatcher::new(names).ok()
    });
    move |test| all || tests.as_ref().is_some_and(|m| m.matches(test))
}

pub(super) fn readers(
    db: &Snapshot<'_>,
    wt: &str,
    keys: &[KeyRow],
    sources: &HashSet<&str>,
) -> Result<HashMap<String, HashSet<usize>>, StoreError> {
    let mut found: HashMap<String, HashSet<usize>> = HashMap::new();
    if sources.is_empty() {
        return Ok(found);
    }
    let has_walk = db.has_table("test_file_imports")?;
    let has_paths = db.has_table("test_file_closure_paths")?;
    let mut closures = db
        .connection()
        .prepare(
            "SELECT t.closure_paths FROM test_files t WHERE t.project=?1 AND t.path=?2
         AND (t.updated_by=?3 OR EXISTS (SELECT 1 FROM test_file_keys k
         WHERE k.worktree_id=t.updated_by AND k.project=t.project AND k.path=t.path AND k.key=?4))",
        )
        .map_err(|e| db.error(e))?;
    for (i, key) in keys.iter().enumerate() {
        let f = &key.test_file;
        let mut add = |v: &Value| {
            if let Some(path) = v.as_str()
                && sources.contains(path)
            {
                found.entry(path.to_owned()).or_default().insert(i);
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
