//! Only UTF-8 paths can inhabit the frozen TEXT column. Keep other rows
//! separately, with lossless float bits and integers in scratch metadata.
use super::{Record, evidence::unhex, invalid, key, put};
use rusqlite::{Result, Transaction, params};
use squeal_engine::{paths::validate, revision::FileStat};
use squeal_keys::digest::hex;

pub(super) type Update = (Vec<u8>, Option<Record>);

pub(super) fn write(tx: &Transaction<'_>, id: &str, updates: &[Update]) -> Result<()> {
    let mut store = tx.prepare(
        "INSERT OR REPLACE INTO file_hashes
        (worktree_id,path,mtime_ms,ctime_ms,size,inode,hash) VALUES (?,?,?,?,?,?,?)",
    )?;
    let mut delete = tx.prepare("DELETE FROM file_hashes WHERE worktree_id=? AND path=?")?;
    for (name, record) in updates {
        if let Ok(path) = str::from_utf8(name) {
            if let Some(record) = record {
                let s = record.stat;
                store.execute(params![
                    id,
                    path,
                    s.mtime_ms,
                    s.ctime_ms,
                    i64::try_from(s.size).map_err(|_| invalid(format!("size overflow: {path}")))?,
                    i64::try_from(s.inode)
                        .map_err(|_| invalid(format!("inode overflow: {path}")))?,
                    &*record.hash
                ])?;
            } else {
                delete.execute([id, path])?;
            }
        } else {
            let raw = key(id, &format!("raw.{}", hex(name)));
            if let Some(record) = record {
                let s = record.stat;
                let value = format!(
                    "{}:{}:{}:{}:{}",
                    s.mtime_ms.to_bits(),
                    s.ctime_ms.to_bits(),
                    s.size,
                    s.inode,
                    record.hash
                );
                put(tx, &raw, &value)?;
            } else {
                tx.execute("DELETE FROM meta WHERE key=?", [raw])?;
            }
        }
    }
    Ok(())
}

/// Without the names that no worktree has. 0.1.812 kept a preload from outside
/// as `../boot.cjs` (032-1253): its row stays for a way back to that release,
/// and what was keyed with it runs once more.
pub(super) fn load(tx: &Transaction<'_>, id: &str) -> Result<Vec<(Vec<u8>, Record)>> {
    let mut files = tx.prepare(
        "SELECT path,mtime_ms,ctime_ms,size,inode,hash
         FROM file_hashes WHERE worktree_id=? ORDER BY path",
    )?;
    let mut rows = files
        .query_map([id], |r| {
            let stat = FileStat {
                mtime_ms: r.get(1)?,
                ctime_ms: r.get(2)?,
                size: u64::try_from(r.get::<_, i64>(3)?)
                    .map_err(|_| invalid(format!("negative size: {id}")))?,
                inode: u64::try_from(r.get::<_, i64>(4)?)
                    .map_err(|_| invalid(format!("negative inode: {id}")))?,
            };
            let record = Record {
                stat,
                hash: r.get::<_, String>(5)?.into(),
            };
            Ok((r.get::<_, String>(0)?.into_bytes(), record))
        })?
        .collect::<Result<Vec<_>>>()?;
    let prefix = key(id, "raw.");
    let mut raw = tx.prepare("SELECT key,value FROM meta WHERE key GLOB ? ORDER BY key")?;
    let mut found = raw.query([format!("{prefix}*")])?;
    while let Some(row) = found.next()? {
        let key: String = row.get(0)?;
        let value: String = row.get(1)?;
        let decoded = key
            .strip_prefix(&prefix)
            .and_then(unhex)
            .filter(|name| str::from_utf8(name).is_err())
            .zip(raw_record(&value))
            .ok_or_else(|| invalid(format!("bad raw ledger row {key}")))?;
        rows.push(decoded);
    }
    rows.retain(|(name, _)| validate(name).is_ok());
    Ok(rows)
}

fn raw_record(value: &str) -> Option<Record> {
    let mut fields = value.splitn(5, ':');
    let stat = FileStat {
        mtime_ms: f64::from_bits(fields.next()?.parse().ok()?),
        ctime_ms: f64::from_bits(fields.next()?.parse().ok()?),
        size: fields.next()?.parse().ok()?,
        inode: fields.next()?.parse().ok()?,
    };
    Some(Record {
        stat,
        hash: fields.next()?.into(),
    })
}
