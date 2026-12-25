//! `unknown-files:<worktree>`: why each file without a result has none, by the
//! key it was selected at (`src/core/scheduler/unknown-files.ts`). Status reads
//! it first, so an entry must not outlive its key or a later result.
use super::*;
use rusqlite::OptionalExtension;
use squeal_json::{array, object};
use std::collections::HashSet;

/// Per worktree, the newest.
const KEPT: usize = 256;

fn rows(tx: &Transaction<'_>, name: &str) -> Result<Vec<Value>> {
    Ok(match remote::read(tx, name)? {
        Some(Value::Array(rows)) => rows,
        _ => vec![],
    })
}

fn drop_files(rows: &mut Vec<Value>, files: &HashSet<&TestFileRef>) {
    rows.retain(|v| TestFileRef::from_json(&v["testFile"]).is_some_and(|f| !files.contains(&f)));
}

/// These files took over a result that was stored before (032-649).
pub(super) fn answered(
    tx: &Transaction<'_>,
    wt: &str,
    files: &HashSet<&TestFileRef>,
) -> Result<()> {
    let name = format!("unknown-files:{wt}");
    let mut rows = rows(tx, &name)?;
    let before = rows.len();
    drop_files(&mut rows, files);
    if rows.len() == before {
        return Ok(());
    }
    remote::put(tx, &name, Value::Array(rows))
}

pub(super) fn record(tx: &Transaction<'_>, b: &Captured) -> Result<()> {
    let wt = &b.run.worktree;
    let name = format!("unknown-files:{wt}");
    let mut rows = rows(tx, &name)?;
    // Lost contact with a machine has a record of its own (`remote::record`).
    let marked: &[_] = if b.not_run.is_none() {
        &b.unresolved
    } else {
        &[]
    };
    let changed = b.changes.iter().map(|c| &c.file);
    let replaced: HashSet<_> = changed.chain(marked.iter().map(|u| &u.file)).collect();
    let before = rows.len();
    drop_files(&mut rows, &replaced);
    if marked.is_empty() && rows.len() == before {
        return Ok(());
    }
    for u in marked {
        let mut row = object! {
            "testFile"=>u.file.json(),"key"=>&u.key,"reason"=>&u.reason,"ran"=>u.ran,
            "samples"=>array![],"notRun"=>Value::Null,"revision"=>b.revision,"at"=>b.at
        };
        if u.timed_out
            && let Value::Object(row) = &mut row
        {
            row.insert("cause", "timeout");
        }
        rows.push(row);
    }
    let mut key =
        tx.prepare("SELECT key FROM test_file_keys WHERE worktree_id=? AND project=? AND path=?")?;
    let mut kept = vec![];
    for row in rows {
        let file = TestFileRef::from_json(&row["testFile"]).ok_or(rusqlite::Error::InvalidQuery)?;
        let now: Option<Option<String>> = key
            .query_row((wt, &file.project, &file.path), |r| r.get(0))
            .optional()?;
        if now.flatten().is_some_and(|now| row["key"] == now.as_str()) {
            kept.push(row);
        }
    }
    let old = kept.len().saturating_sub(KEPT);
    remote::put(tx, &name, Value::Array(kept.split_off(old)))
}
