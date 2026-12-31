//! Keep the v1 trim order and fact backfill of retry/records.rs. The CLI's
//! retry writer is private; the wait must guard a whole batch under one lock.
use rusqlite::{Connection, OptionalExtension, Result};
use squeal_json::{Value, array};
use squeal_store::repos::TestFileRef;
use std::collections::HashSet;

pub(super) fn read(db: &Connection, name: &str) -> Result<Vec<Value>> {
    let raw: Option<String> = db
        .query_row("SELECT value FROM meta WHERE key=?", [name], |r| r.get(0))
        .optional()?;
    match raw.as_deref().map(squeal_json::parse) {
        None => Ok(Vec::new()),
        Some(Ok(Value::Array(rows))) => Ok(rows),
        _ => Err(rusqlite::Error::InvalidQuery),
    }
}
/// How the last request for the file at this key ended: `lost` without the machine that
/// has the last word on it, `refused` if that machine did not take it (032-1278).
pub(super) fn ended(rows: &[Value], file: &TestFileRef, key: &str, how: &str) -> bool {
    let at = rows.iter().filter(|r| {
        r["key"] == key
            && r["testFile"]["project"] == file.project.as_str()
            && r["testFile"]["path"] == file.path.as_str()
    });
    let last = at.max_by_key(|r| r["askedAt"].as_i64());
    last.is_some_and(|r| r["end"][how].as_bool() == Some(true))
}
fn save(db: &Connection, name: &str, rows: Vec<Value>) -> Result<()> {
    db.execute(
        "INSERT OR REPLACE INTO meta(key,value) VALUES(?,?)",
        (name, squeal_json::to_string(&Value::Array(rows))),
    )?;
    Ok(())
}
fn trim<T>(items: &mut Vec<T>, cap: usize, discard: impl Fn(&T) -> bool) {
    let mut extra = items.len().saturating_sub(cap);
    items.retain(|v| {
        if extra > 0 && discard(v) {
            extra -= 1;
            false
        } else {
            true
        }
    });
}
pub(super) fn write(
    db: &Connection,
    mut rows: Vec<Value>,
    mut facts: Vec<Value>,
    now: i64,
) -> Result<()> {
    facts.extend(rows.iter().map(|r| {
        array![
            r["testFile"]["project"].clone(),
            r["testFile"]["path"].clone(),
            r["key"].clone(),
            r["askedAt"].clone()
        ]
    }));
    facts.sort_by_key(|r| std::cmp::Reverse(r[3].as_i64()));
    let mut seen = HashSet::new();
    facts.retain(|r| {
        seen.insert((
            r[0].as_str().unwrap_or_default().to_owned(),
            r[1].as_str().unwrap_or_default().to_owned(),
            r[2].as_str().unwrap_or_default().to_owned(),
        ))
    });
    facts.reverse();
    trim(&mut rows, 1024, |r| !r["end"].is_null());
    if facts.len() > 4096
        || rows.len() > 1024
        || facts
            .first()
            .is_some_and(|r| r[3].as_i64().unwrap_or(0) < now - 604_800_000)
    {
        let mut q =
            db.prepare("SELECT project,path,key FROM test_file_keys WHERE key IS NOT NULL")?;
        let held = q
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })?
            .collect::<Result<HashSet<_>>>()?;
        let keeps = |p: &Value, f: &Value, k: &Value| {
            held.contains(&(
                p.as_str().unwrap_or_default().to_owned(),
                f.as_str().unwrap_or_default().to_owned(),
                k.as_str().unwrap_or_default().to_owned(),
            ))
        };
        let live = |r: &Value| keeps(&r[0], &r[1], &r[2]);
        facts.retain(|r| r[3].as_i64().unwrap_or(0) >= now - 604_800_000 || live(r));
        trim(&mut facts, 4096, |r| !live(r));
        trim(&mut facts, 4096, |_| true);
        trim(&mut rows, 1024, |r| {
            !keeps(&r["testFile"]["project"], &r["testFile"]["path"], &r["key"])
        });
    }
    save(db, "retries-asked", facts)?;
    save(db, "retries", rows)
}
