//! `unknown-files:<worktree>`: why each file without a result has none, by the
//! key it was selected at (`src/core/scheduler/unknown-files.ts`). Status reads
//! it first, so an entry must not outlive its key or a later result. A file
//! whose key is never saved has an entry with no key, from its listing on.
use super::*;
use rusqlite::OptionalExtension;
use squeal_json::{array, object};
use std::collections::{HashMap, HashSet};

/// Per worktree, the newest.
const KEPT: usize = 256;
/// As many without a key: each stands until its file is listed otherwise.
const NEVER: usize = 2048;
/// `Saving::refusal` begins with it.
const NOT_SAVED: &str = "no result of it is saved: ";

/// For a published inventory: of each file, whether a key of it is saved, and
/// why no result ever is. Of a file that it does not list, it says nothing.
pub(crate) fn listed<'a>(
    tx: &Transaction<'_>,
    wt: &str,
    (revision, at): (i64, i64),
    cause: Option<&str>,
    files: impl Iterator<Item = (&'a TestFileRef, bool, Option<&'a str>)>,
) -> Result<()> {
    let name = format!("unknown-files:{wt}");
    let mut rows = match remote::read(tx, &name)? {
        Some(Value::Array(rows)) => rows,
        _ => vec![],
    };
    let before = rows.clone();
    let mut keyless = HashMap::new();
    for (i, row) in rows.iter().enumerate().filter(|(_, v)| v["key"].is_null()) {
        if let Some(file) = TestFileRef::from_json(&row["testFile"]) {
            keyless.insert(file, i);
        }
    }
    let mut gone = HashSet::new();
    let mut new = vec![];
    for (file, keyed, never) in files {
        let entry = keyless.get(file).copied();
        let same = entry.is_some_and(|i| match never {
            Some(why) => rows[i]["reason"] == why,
            None => !keyed && rows[i]["cause"] != "install",
        });
        if same {
            continue;
        }
        gone.extend(entry);
        if let Some(why) = never {
            let mut row = object! {
                "testFile"=>file.json(),"key"=>Value::Null,"reason"=>why,"ran"=>false,
                "samples"=>array![],"notRun"=>Value::Null,"revision"=>revision,"at"=>at
            };
            if let (Some(cause), Value::Object(o)) = (cause, &mut row) {
                o.insert("cause", cause);
            }
            new.push(row);
        }
    }
    let room = NEVER.saturating_sub(keyless.len() - gone.len());
    let mut i = 0..;
    rows.retain(|_| !gone.contains(&i.next().unwrap()));
    rows.extend(new.into_iter().take(room));
    if rows == before {
        return Ok(());
    }
    remote::put(tx, &name, Value::Array(rows))
}

fn rows(tx: &Transaction<'_>, name: &str) -> Result<Vec<Value>> {
    Ok(match remote::read(tx, name)? {
        Some(Value::Array(rows)) => rows,
        _ => vec![],
    })
}

/// Why no result of a file is ever saved, for each file of the worktree.
pub(crate) fn never(tx: &Transaction<'_>, wt: &str) -> Result<HashMap<TestFileRef, String>> {
    let rows = rows(tx, &format!("unknown-files:{wt}"))?.into_iter();
    let rows = rows.filter(|v| v["key"].is_null());
    let why = |v: Value| {
        let why = v["reason"].as_str()?;
        let why = why.strip_prefix(NOT_SAVED).unwrap_or(why).to_owned();
        Some((TestFileRef::from_json(&v["testFile"])?, why))
    };
    Ok(rows.filter_map(why).collect())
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
            "testFile"=>u.file.json(),"key"=>u.key.as_deref(),"reason"=>&u.reason,"ran"=>u.ran,
            "samples"=>u.samples.clone(),"notRun"=>Value::Null,"revision"=>b.revision,"at"=>b.at
        };
        if let Value::Object(row) = &mut row {
            if u.timed_out {
                row.insert("cause", "timeout");
            } else if b
                .setups
                .failed
                .iter()
                .any(|(f, _)| f.project == u.file.project)
            {
                row.insert("cause", "setup");
            }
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
        let stands = match now {
            Some(Some(now)) => row["key"] == now.as_str(),
            Some(None) => row["key"].is_null(),
            None => false,
        };
        if stands {
            kept.push(row);
        }
    }
    let keyless = kept.iter().filter(|v| v["key"].is_null()).count();
    let mut old = [
        keyless.saturating_sub(NEVER),
        (kept.len() - keyless).saturating_sub(KEPT),
    ];
    kept.retain(|v| {
        let left = &mut old[usize::from(!v["key"].is_null())];
        let keep = *left == 0;
        *left = left.saturating_sub(1);
        keep
    });
    remote::put(tx, &name, Value::Array(kept))
}

#[cfg(test)]
#[path = "../../tests/results/never.rs"]
mod tests;
